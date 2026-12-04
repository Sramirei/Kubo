use super::*;
use mongodb::bson::oid::ObjectId;
use std::{
    io::{Read, Write},
    path::Path,
    sync::Mutex as FileMutex,
};

const SERVICE: &str = "kubo.mongo";
const MAX_PROFILES_BYTES: u64 = 128 * 1024;
static FILE_LOCK: FileMutex<()> = FileMutex::new(());

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub auth_database: String,
}

impl Profile {
    fn matches(&self, info: &ConnectionInfo) -> bool {
        self.host == info.host
            && self.port == info.port
            && self.username == info.username
            && self.auth_database == info.auth_database
    }

    fn validate(&self) -> Result<(), String> {
        profile_id(&self.id)?;
        local_endpoint(&self.host)?;
        database_name(&self.auth_database)?;
        if self.port == 0
            || self
                .username
                .as_ref()
                .is_some_and(|name| name.is_empty() || name.len() > 256 || name.contains('\0'))
        {
            return Err("Perfil MongoDB inválido.".into());
        }
        Ok(())
    }
}

fn profile_id(id: &str) -> Result<(), String> {
    if id
        .strip_prefix("mongo-")
        .and_then(|value| ObjectId::parse_str(value).ok())
        .is_none()
    {
        return Err("Perfil MongoDB inválido.".into());
    }
    Ok(())
}

fn metadata_error(_: impl std::fmt::Display) -> String {
    "No se pudo leer o guardar la configuración local de MongoDB.".into()
}

fn keyring_error(_: keyring::Error) -> String {
    "No se pudo acceder al almacén seguro del sistema. Desbloquea Keychain o Secret Service y vuelve a intentar.".into()
}

fn read(path: &Path) -> Result<Vec<Profile>, String> {
    let mut content = Vec::new();
    match std::fs::File::open(path) {
        Ok(file) => file
            .take(MAX_PROFILES_BYTES + 1)
            .read_to_end(&mut content)
            .map_err(metadata_error)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(metadata_error(error)),
    };
    if content.len() as u64 > MAX_PROFILES_BYTES {
        return Err("El archivo de perfiles MongoDB supera 128 KiB.".into());
    }
    let result: Vec<Profile> = serde_json::from_slice(&content).map_err(metadata_error)?;
    let mut seen = std::collections::HashSet::new();
    for profile in &result {
        profile.validate()?;
        if !seen.insert(&profile.id) {
            return Err("El archivo contiene perfiles MongoDB duplicados.".into());
        }
    }
    Ok(result)
}

fn persist(path: &Path, profiles: &[Profile]) -> Result<(), String> {
    let directory = path.parent().ok_or("Ruta de configuración inválida.")?;
    let bytes = serde_json::to_vec_pretty(profiles).map_err(metadata_error)?;
    if bytes.len() as u64 > MAX_PROFILES_BYTES {
        return Err("El archivo de perfiles MongoDB supera 128 KiB.".into());
    }
    std::fs::create_dir_all(directory).map_err(metadata_error)?;
    let mut output = tempfile::NamedTempFile::new_in(directory).map_err(metadata_error)?;
    output.write_all(&bytes).map_err(metadata_error)?;
    output.as_file().sync_all().map_err(metadata_error)?;
    output.persist(path).map_err(metadata_error)?;
    Ok(())
}

fn entry(id: &str) -> Result<keyring::Entry, String> {
    profile_id(id)?;
    keyring::Entry::new(SERVICE, id).map_err(keyring_error)
}

fn secret(key: &keyring::Entry) -> Result<Option<String>, String> {
    match key.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(keyring_error(error)),
    }
}

fn delete(key: &keyring::Entry) -> Result<(), String> {
    match key.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(keyring_error(error)),
    }
}

pub fn profiles(path: &Path) -> Result<Vec<Profile>, String> {
    let _guard = FILE_LOCK.lock().map_err(metadata_error)?;
    read(path)
}

fn remember(path: &Path, session: &Session) -> Result<Vec<Profile>, String> {
    let _guard = FILE_LOCK.lock().map_err(metadata_error)?;
    let mut all = read(path)?;
    if let Some(profile) = all.iter().find(|profile| profile.matches(&session.info)) {
        if let Some(password) = &session.password {
            entry(&profile.id)?
                .set_password(password)
                .map_err(keyring_error)?;
        }
        return Ok(all);
    }
    if all.len() >= 100 {
        return Err("Puedes guardar hasta 100 perfiles MongoDB.".into());
    }
    let info = &session.info;
    let profile = Profile {
        id: format!("mongo-{}", ObjectId::new().to_hex()),
        host: info.host.clone(),
        port: info.port,
        username: info.username.clone(),
        auth_database: info.auth_database.clone(),
    };
    let key = session
        .password
        .as_ref()
        .map(|password| {
            let key = entry(&profile.id)?;
            key.set_password(password).map_err(keyring_error)?;
            Ok::<_, String>(key)
        })
        .transpose()?;
    all.push(profile);
    if let Err(error) = persist(path, &all) {
        if let Some(key) = key {
            delete(&key).map_err(|cleanup| format!("{error} {cleanup}"))?;
        }
        return Err(error);
    }
    Ok(all)
}

pub fn forget_profile(path: &Path, id: &str) -> Result<Vec<Profile>, String> {
    let _guard = FILE_LOCK.lock().map_err(metadata_error)?;
    profile_id(id)?;
    let mut all = read(path)?;
    let Some(index) = all.iter().position(|profile| profile.id == id) else {
        return Ok(all);
    };
    let credential = if all[index].username.is_some() {
        let key = entry(id)?;
        let previous = secret(&key)?;
        delete(&key)?;
        Some((key, previous))
    } else {
        None
    };
    all.remove(index);
    if let Err(error) = persist(path, &all) {
        if let Some((key, Some(password))) = credential {
            key.set_password(&password)
                .map_err(keyring_error)
                .map_err(|cleanup| format!("{error} {cleanup}"))?;
        }
        return Err(error);
    }
    Ok(all)
}

impl State {
    pub async fn remember_profile(&self, id: &str, path: &Path) -> Result<Vec<Profile>, String> {
        let session = self.session(id).await?;
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || remember(&path, &session))
            .await
            .map_err(metadata_error)?
    }

    pub async fn reconnect_profile(&self, id: &str, path: &Path) -> Result<ConnectionInfo, String> {
        let _gate = self.profile_gate.lock().await;
        let path = path.to_owned();
        let id = id.to_owned();
        let (profile, password) = tokio::task::spawn_blocking(move || {
            let _guard = FILE_LOCK.lock().map_err(metadata_error)?;
            profile_id(&id)?;
            let profile = read(&path)?
                .into_iter()
                .find(|profile| profile.id == id)
                .ok_or("El perfil MongoDB guardado ya no existe.")?;
            let password = if profile.username.is_some() {
                Some(
                    secret(&entry(&profile.id)?)?
                        .ok_or("El perfil no tiene contraseña en el almacén seguro.")?,
                )
            } else {
                None
            };
            Ok::<_, String>((profile, password))
        })
        .await
        .map_err(metadata_error)??;
        if let Some(session) = self
            .sessions
            .lock()
            .await
            .values()
            .find(|session| profile.matches(&session.info))
        {
            return Ok(session.info.clone());
        }
        self.connect(ConnectionInput {
            host: profile.host,
            port: profile.port,
            username: profile.username,
            password,
            auth_database: profile.auth_database,
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_password_in_a_profile_and_rejects_remote_addresses() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mongo-connections.json");
        let profile = Profile {
            id: format!("mongo-{}", ObjectId::new().to_hex()),
            host: "127.0.0.1".into(),
            port: 27017,
            username: Some("qa".into()),
            auth_database: "admin".into(),
        };
        persist(&path, &[profile]).unwrap();
        assert_eq!(profiles(&path).unwrap().len(), 1);
        let metadata = std::fs::read_to_string(&path).unwrap();
        assert!(!metadata.contains("password"));
        std::fs::write(
            &path,
            metadata.replace("\"port\":", "\"password\": \"fake\", \"port\":"),
        )
        .unwrap();
        assert!(profiles(&path).is_err());
        std::fs::write(&path, metadata.replace("127.0.0.1", "example.org")).unwrap();
        assert!(profiles(&path).is_err());
    }
}
