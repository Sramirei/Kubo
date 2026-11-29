//! Local connection metadata only. Passwords are not representable in this format.
use super::{validate_host, ConnectionProfile};
use std::{io::Write, path::Path, sync::Mutex};
static LOCK: Mutex<()> = Mutex::new(());
fn read(path: &Path) -> Result<Vec<ConnectionProfile>, String> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let file = std::fs::File::open(path)
        .map_err(|_| "No se pudieron leer las conexiones guardadas.".to_owned())?;
    use std::io::Read;
    serde_json::from_reader(file.take(262145))
        .map_err(|_| "El archivo de conexiones guardadas no es válido.".into())
}
pub fn list(path: &Path) -> Result<Vec<ConnectionProfile>, String> {
    let _guard = LOCK
        .lock()
        .map_err(|_| "No se pudo acceder a las conexiones.".to_owned())?;
    read(path)
}
pub fn change(
    path: &Path,
    profile: Option<ConnectionProfile>,
    remove: Option<&str>,
) -> Result<Vec<ConnectionProfile>, String> {
    let _guard = LOCK
        .lock()
        .map_err(|_| "No se pudo acceder a las conexiones.".to_owned())?;
    let mut profiles = read(path)?;
    if let Some(profile) = profile {
        validate_host(&profile.host)?;
        if profile.id.is_empty()
            || profile.id.len() > 2048
            || profile.name.trim().is_empty()
            || profile.name.len() > 100
            || profile.database.is_empty()
            || profile.database.len() > 256
            || profile.user.is_empty()
            || profile.user.len() > 256
            || profile.port == 0
        {
            return Err("Revisa los datos de la conexión guardada.".into());
        }
        profiles.retain(|p| p.id != profile.id);
        profiles.push(profile);
    }
    if let Some(id) = remove {
        profiles.retain(|p| p.id != id);
    }
    if profiles.len() > 100 {
        return Err("Máximo 100 conexiones guardadas.".into());
    }
    let directory = path.parent().ok_or("Ruta de configuración inválida.")?;
    std::fs::create_dir_all(directory)
        .map_err(|_| "No se pudo crear la configuración local.".to_owned())?;
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .map_err(|_| "No se pudo guardar la conexión.".to_owned())?;
    let bytes = serde_json::to_vec_pretty(&profiles)
        .map_err(|_| "No se pudo guardar la conexión.".to_owned())?;
    if bytes.len() > 262144 {
        return Err("Las conexiones guardadas superan 256 KiB.".into());
    }
    file.write_all(&bytes)
        .map_err(|_| "No se pudo guardar la conexión.".to_owned())?;
    file.flush()
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "No se pudo guardar la conexión.".to_owned())?;
    file.persist(path)
        .map_err(|_| "No se pudo guardar la conexión.".to_owned())?;
    Ok(profiles)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_metadata_and_rejects_password_fields() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("connections.json");
        let json =
            r#"{"id":"qa","name":"QA","host":"localhost","port":5432,"database":"qa","user":"qa"}"#;
        let profile = serde_json::from_str(json).unwrap();
        change(&path, Some(profile), None).unwrap();
        assert_eq!(list(&path).unwrap()[0].database, "qa");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("password"));
        assert!(serde_json::from_str::<ConnectionProfile>(
            &json.replace("\"id\":", "\"password\":\"secret\",\"id\":")
        )
        .is_err());
        change(&path, None, Some("qa")).unwrap();
        assert!(list(&path).unwrap().is_empty());
    }
}
