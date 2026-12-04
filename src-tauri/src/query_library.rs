use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
    sync::Mutex,
};
static LOCK: Mutex<()> = Mutex::new(());
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Favorite {
    pub id: String,
    pub title: String,
    pub engine: Engine,
    pub query: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Postgres,
    Sqlite,
    Mysql,
    Mongodb,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Execution {
    pub at: u64,
    pub engine: Engine,
    pub elapsed_ms: u64,
    pub succeeded: bool,
    pub result_count: u32,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Library {
    pub favorites: Vec<Favorite>,
    pub history_enabled: bool,
    pub history: Vec<Execution>,
}
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    Save { favorite: Favorite },
    Remove { id: String },
    HistoryEnabled { enabled: bool },
    ClearHistory,
    Record { execution: Execution },
}
fn read(path: &Path) -> Result<Library, String> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Library::default()),
        Err(_) => return Err("No se pudo leer la biblioteca local.".into()),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 524288 {
        return Err("La biblioteca local es inválida o supera 512 KiB.".into());
    }
    let file =
        std::fs::File::open(path).map_err(|_| "No se pudo leer la biblioteca local.".to_owned())?;
    let library: Library = serde_json::from_reader(file.take(524289))
        .map_err(|_| "La biblioteca local contiene datos inválidos.".to_owned())?;
    if library.favorites.len() > 100 || library.history.len() > 500 {
        return Err("La biblioteca supera los límites de objetos.".into());
    }
    Ok(library)
}
pub fn list(path: &Path) -> Result<Library, String> {
    let _guard = LOCK
        .lock()
        .map_err(|_| "No se pudo acceder a la biblioteca.".to_owned())?;
    read(path)
}
pub fn change(path: &Path, action: Action) -> Result<Library, String> {
    let _guard = LOCK
        .lock()
        .map_err(|_| "No se pudo acceder a la biblioteca.".to_owned())?;
    let mut library = read(path)?;
    match action {
        Action::Save { favorite } => {
            if favorite.id.is_empty()
                || favorite.id.len() > 100
                || favorite.title.trim().is_empty()
                || favorite.title.len() > 200
                || favorite.query.trim().is_empty()
                || favorite.query.len() > 65536
                || favorite.query.contains('\0')
            {
                return Err("Revisa título y consulta; máximo 64 KiB por favorito.".into());
            }
            library.favorites.retain(|f| f.id != favorite.id);
            library.favorites.push(favorite);
            if library.favorites.len() > 100 {
                return Err("Máximo 100 favoritos guardados.".into());
            }
        }
        Action::Remove { id } => library.favorites.retain(|f| f.id != id),
        Action::HistoryEnabled { enabled } => library.history_enabled = enabled,
        Action::ClearHistory => library.history.clear(),
        Action::Record { execution } => {
            if !library.history_enabled {
                return Ok(library);
            };
            library.history.push(execution);
            if library.history.len() > 500 {
                library.history.drain(..library.history.len() - 500);
            }
        }
    }
    let bytes = serde_json::to_vec_pretty(&library)
        .map_err(|_| "No se pudo guardar la biblioteca.".to_owned())?;
    if bytes.len() > 524288 {
        return Err("La biblioteca supera 512 KiB; elimina favoritos o historial.".into());
    }
    let directory = path.parent().ok_or("Ruta de biblioteca inválida.")?;
    if std::fs::symlink_metadata(directory).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("La biblioteca no admite directorios enlazados.".into());
    }
    std::fs::create_dir_all(directory)
        .map_err(|_| "No se pudo crear la biblioteca local.".to_owned())?;
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .map_err(|_| "No se pudo preparar la biblioteca.".to_owned())?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "No se pudo escribir la biblioteca.".to_owned())?;
    file.persist(path)
        .map_err(|_| "No se pudo publicar la biblioteca local.".to_owned())?;
    Ok(library)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_is_opt_in_and_has_no_query_or_results() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.json");
        let record = || Action::Record {
            execution: Execution {
                at: 1,
                engine: Engine::Postgres,
                elapsed_ms: 3,
                succeeded: true,
                result_count: 1,
            },
        };
        assert!(change(&path, record()).unwrap().history.is_empty());
        assert!(!path.exists());
        change(&path, Action::HistoryEnabled { enabled: true }).unwrap();
        assert_eq!(change(&path, record()).unwrap().history.len(), 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("SELECT"));
        change(&path, Action::ClearHistory).unwrap();
        assert!(list(&path).unwrap().history.is_empty());
    }
}
