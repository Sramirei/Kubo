//! Secrets stay inside Rust and the OS credential store. Never returned over IPC.
use super::{profiles, ConnectionProfile};
use std::{path::Path, sync::Mutex};
static LOCK: Mutex<()> = Mutex::new(());
pub trait SecretStore {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, password: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}
pub struct NativeStore;
const SERVICE: &str = "dev.kubo.desktop.database";
fn unavailable() -> String {
    "No se pudo acceder al almacén seguro del sistema. Revisa Keychain (macOS), Secret Service (Linux) o el Administrador de credenciales (Windows) y vuelve a intentar. No se guardó la contraseña en texto plano.".into()
}
impl SecretStore for NativeStore {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        match keyring::Entry::new(SERVICE, id)
            .map_err(|_| unavailable())?
            .get_password()
        {
            Ok(value) => serde_json::from_str(&value).map(Some).map_err(|_| {
                "La credencial guardada no es válida. Edita la conexión para actualizarla.".into()
            }),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(unavailable()),
        }
    }
    fn set(&self, id: &str, password: &str) -> Result<(), String> {
        let value = serde_json::to_string(password).map_err(|_| unavailable())?;
        keyring::Entry::new(SERVICE, id)
            .map_err(|_| unavailable())?
            .set_password(&value)
            .map_err(|_| unavailable())
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        match keyring::Entry::new(SERVICE, id)
            .map_err(|_| unavailable())?
            .delete_credential()
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(unavailable()),
        }
    }
}
pub fn remember(
    store: &dyn SecretStore,
    path: &Path,
    profile: ConnectionProfile,
    password: &str,
) -> Result<Vec<ConnectionProfile>, String> {
    let _guard = LOCK.lock().map_err(|_| unavailable())?;
    let previous = store.get(&profile.id)?;
    store.set(&profile.id, password)?;
    let id = profile.id.clone();
    match profiles::change(path, Some(profile), None) {
        Ok(profiles) => Ok(profiles),
        Err(error) => {
            let restored = match previous {
                Some(previous) => store.set(&id, &previous),
                None => store.delete(&id),
            };
            if restored.is_err() {
                return Err(format!("{error} No se pudo restaurar la entrada del llavero; edita o elimina esta conexión para reconciliarla."));
            }
            Err(error)
        }
    }
}
pub fn load(
    store: &dyn SecretStore,
    path: &Path,
    id: &str,
) -> Result<(ConnectionProfile, String), String> {
    let _guard = LOCK.lock().map_err(|_| unavailable())?;
    let profile = profiles::list(path)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("La conexión guardada ya no existe.")?;
    let password=store.get(id)?.ok_or("Esta conexión todavía no tiene una contraseña guardada. Edita sus credenciales una vez para activar la reconexión.")?;
    Ok((profile, password))
}
pub fn remove(
    store: &dyn SecretStore,
    path: &Path,
    id: &str,
) -> Result<Vec<ConnectionProfile>, String> {
    let _guard = LOCK.lock().map_err(|_| unavailable())?;
    let all = profiles::list(path)?;
    let previous = if all.iter().any(|p| p.id == id && p.auto_connect) {
        let previous = store.get(id)?;
        store.delete(id)?;
        previous
    } else {
        None
    };
    match profiles::change(path, None, Some(id)) {
        Ok(profiles) => Ok(profiles),
        Err(error) => {
            if let Some(password) = previous {
                if store.set(id, &password).is_err() {
                    return Err(format!("{error} No se pudo restaurar la credencial; edita la conexión para guardarla otra vez."));
                }
            }
            Err(error)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Memory(RefCell<std::collections::HashMap<String, String>>);
    impl SecretStore for Memory {
        fn get(&self, id: &str) -> Result<Option<String>, String> {
            Ok(self.0.borrow().get(id).cloned())
        }
        fn set(&self, id: &str, p: &str) -> Result<(), String> {
            self.0.borrow_mut().insert(id.into(), p.into());
            Ok(())
        }
        fn delete(&self, id: &str) -> Result<(), String> {
            self.0.borrow_mut().remove(id);
            Ok(())
        }
    }
    fn profile() -> ConnectionProfile {
        serde_json::from_str(r#"{"id":"test","name":"QA","host":"localhost","port":5432,"database":"qa","user":"qa","autoConnect":true}"#).unwrap()
    }
    #[test]
    fn saves_secret_separately_and_removes_both() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("connections.json");
        let store = Memory::default();
        remember(&store, &path, profile(), "qa-password").unwrap();
        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .contains("qa-password"));
        let (saved, secret) = load(&store, &path, "test").unwrap();
        assert!(saved.auto_connect);
        assert_eq!(secret, "qa-password");
        remove(&store, &path, "test").unwrap();
        assert!(store.get("test").unwrap().is_none());
        assert!(profiles::list(&path).unwrap().is_empty());
    }
    #[test]
    fn failed_metadata_save_restores_previous_secret() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("directory");
        std::fs::create_dir(&path).unwrap();
        let store = Memory::default();
        store.set("test", "before").unwrap();
        assert!(remember(&store, &path, profile(), "after").is_err());
        assert_eq!(store.get("test").unwrap().as_deref(), Some("before"));
    }
    #[test]
    fn locked_store_does_not_create_a_plaintext_profile_fallback() {
        struct Locked;
        impl SecretStore for Locked {
            fn get(&self, _: &str) -> Result<Option<String>, String> {
                Err("locked".into())
            }
            fn set(&self, _: &str, _: &str) -> Result<(), String> {
                panic!("must not write")
            }
            fn delete(&self, _: &str) -> Result<(), String> {
                panic!("must not delete")
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("connections.json");
        assert!(remember(&Locked, &path, profile(), "secret").is_err());
        assert!(!path.exists());
    }
    #[test]
    fn old_profiles_need_one_explicit_credential_save() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("connections.json");
        let mut old = profile();
        old.auto_connect = false;
        profiles::change(&path, Some(old), None).unwrap();
        assert!(load(&Memory::default(), &path, "test").is_err());
    }
    #[test]
    #[ignore = "explicit native keychain check; creates and removes only its own temporary credential"]
    fn native_keychain_roundtrip() {
        assert_eq!(std::env::var("KUBO_TEST_KEYCHAIN").as_deref(), Ok("1"));
        let id = format!(
            "kubo-qa-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let store = NativeStore;
        store.set(&id, "isolated-test-value").unwrap();
        let value = store.get(&id);
        let cleanup = store.delete(&id);
        cleanup.unwrap();
        assert_eq!(value.unwrap().as_deref(), Some("isolated-test-value"));
        assert!(store.get(&id).unwrap().is_none());
    }
}
