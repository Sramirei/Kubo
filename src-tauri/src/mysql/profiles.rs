use super::{ConnectionInfo, ConnectionInput, State};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

static PROFILES: Mutex<()> = Mutex::new(());
const SERVICE: &str = "dev.kubo.desktop.mysql";
const MAX_METADATA: u64 = 256 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
}

fn valid_id(id: &str) -> bool {
    id.starts_with("mysql-")
        && id.len() <= 80
        && id
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
}

fn read(path: &Path) -> Result<Vec<Profile>, String> {
    let mut content = Vec::new();
    match std::fs::File::open(path) {
        Ok(file) => file
            .take(MAX_METADATA + 1)
            .read_to_end(&mut content)
            .map_err(metadata_error)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(metadata_error(error)),
    };
    if content.len() as u64 > MAX_METADATA {
        return Err("El archivo de perfiles supera 256 KiB.".into());
    }
    let profiles: Vec<Profile> = serde_json::from_slice(&content).map_err(metadata_error)?;
    if profiles.iter().any(|profile| !valid_id(&profile.id)) {
        return Err("El archivo contiene un identificador de perfil inválido.".into());
    }
    Ok(profiles)
}

fn metadata_error(_: impl std::fmt::Display) -> String {
    "No se pudo leer o guardar la configuración local de MySQL / MariaDB.".into()
}

fn keyring_error(_: keyring::Error) -> String {
    "No se pudo acceder al almacén seguro del sistema. Desbloquea Keychain o Secret Service y vuelve a intentar.".into()
}

fn entry(id: &str) -> Result<keyring::Entry, String> {
    if !valid_id(id) {
        return Err("Identificador de perfil inválido.".into());
    }
    keyring::Entry::new(SERVICE, id).map_err(keyring_error)
}

fn read_secret(key: &keyring::Entry) -> Result<Option<String>, String> {
    match key.get_password() {
        Ok(value) => serde_json::from_str(&value)
            .map(Some)
            .map_err(metadata_error),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(keyring_error(error)),
    }
}

fn set_secret(key: &keyring::Entry, secret: &str) -> Result<(), String> {
    key.set_password(&serde_json::to_string(secret).map_err(metadata_error)?)
        .map_err(keyring_error)
}

fn delete_secret(key: &keyring::Entry) -> Result<(), String> {
    match key.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(keyring_error(error)),
    }
}

fn persist(path: &Path, profiles: &[Profile]) -> Result<(), String> {
    let directory = path.parent().ok_or("Ruta de configuración inválida.")?;
    let bytes = serde_json::to_vec_pretty(profiles).map_err(metadata_error)?;
    if bytes.len() as u64 > MAX_METADATA {
        return Err("El archivo de perfiles supera 256 KiB.".into());
    }
    std::fs::create_dir_all(directory).map_err(metadata_error)?;
    let mut output = tempfile::NamedTempFile::new_in(directory).map_err(metadata_error)?;
    output.write_all(&bytes).map_err(metadata_error)?;
    output.as_file().sync_all().map_err(metadata_error)?;
    output.persist(path).map_err(metadata_error)?;
    Ok(())
}

pub fn profiles(path: &Path) -> Result<Vec<Profile>, String> {
    let _guard = PROFILES.lock().map_err(metadata_error)?;
    read(path)
}

fn same_profile(profile: &Profile, info: &ConnectionInfo) -> bool {
    profile.name == info.name
        && profile.host == info.host
        && profile.port == info.port
        && profile.database == info.database
        && profile.user == info.user
}

fn remember(path: &Path, info: &ConnectionInfo, secret: &str) -> Result<Vec<Profile>, String> {
    let _guard = PROFILES.lock().map_err(metadata_error)?;
    let mut all = read(path)?;
    if let Some(profile) = all.iter().find(|profile| same_profile(profile, info)) {
        set_secret(&entry(&profile.id)?, secret)?;
        return Ok(all);
    }
    if all.len() >= 100 {
        return Err("Puedes guardar hasta 100 perfiles MySQL / MariaDB.".into());
    }
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(metadata_error)?
        .as_nanos();
    let profile = Profile {
        id: format!("mysql-{time}-{}", std::process::id()),
        name: info.name.clone(),
        host: info.host.clone(),
        port: info.port,
        database: info.database.clone(),
        user: info.user.clone(),
    };
    let key = entry(&profile.id)?;
    set_secret(&key, secret)?;
    all.push(profile);
    if let Err(error) = persist(path, &all) {
        return match delete_secret(&key) {
            Ok(()) => Err(error),
            Err(cleanup) => Err(format!("{error} {cleanup}")),
        };
    }
    Ok(all)
}

pub fn forget_profile(path: &Path, id: &str) -> Result<Vec<Profile>, String> {
    let _guard = PROFILES.lock().map_err(metadata_error)?;
    let mut all = read(path)?;
    if !all.iter().any(|profile| profile.id == id) {
        return Ok(all);
    }
    let key = entry(id)?;
    let secret = read_secret(&key)?;
    delete_secret(&key)?;
    all.retain(|profile| profile.id != id);
    if let Err(error) = persist(path, &all) {
        if let Some(secret) = secret {
            set_secret(&key, &secret).map_err(|cleanup| format!("{error} {cleanup}"))?;
        }
        return Err(error);
    }
    Ok(all)
}

impl State {
    pub async fn remember_profile(&self, id: &str, path: &Path) -> Result<Vec<Profile>, String> {
        let session = self.session(id).await?;
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            remember(
                &path,
                &session.info,
                session.opts.pass().unwrap_or_default(),
            )
        })
        .await
        .map_err(metadata_error)?
    }

    pub async fn reconnect_profile(
        &self,
        profile_id: &str,
        path: &Path,
    ) -> Result<ConnectionInfo, String> {
        let _guard = self.profile_gate.lock().await;
        let profile_id = profile_id.to_owned();
        let path = path.to_owned();
        let (profile, password) = tokio::task::spawn_blocking(move || {
            let _guard = PROFILES.lock().map_err(metadata_error)?;
            let profile = read(&path)?
                .into_iter()
                .find(|profile| profile.id == profile_id)
                .ok_or("El perfil guardado ya no existe.")?;
            let password = read_secret(&entry(&profile.id)?)?
                .ok_or("El perfil no tiene contraseña en el almacén seguro.")?;
            Ok::<_, String>((profile, password))
        })
        .await
        .map_err(metadata_error)??;
        {
            let sessions = self.sessions.lock().await;
            if let Some(session) = sessions
                .values()
                .find(|session| same_profile(&profile, &session.info))
            {
                return Ok(session.info.clone());
            }
        }
        self.connect(ConnectionInput {
            name: profile.name,
            host: profile.host,
            port: profile.port,
            database: profile.database,
            user: profile.user,
            password,
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_separate_metadata_and_refuse_password_fields() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mysql-connections.json");
        assert!(profiles(&path).unwrap().is_empty());
        let profile = Profile {
            id: "mysql-test".into(),
            name: "QA".into(),
            host: "127.0.0.1".into(),
            port: 3306,
            database: String::new(),
            user: "qa".into(),
        };
        persist(&path, &[profile]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("password"));
        assert_eq!(profiles(&path).unwrap().len(), 1);
        std::fs::write(
            &path,
            text.replace("\"name\":", "\"password\":\"secret\",\"name\":"),
        )
        .unwrap();
        assert!(profiles(&path).is_err());
    }
}
