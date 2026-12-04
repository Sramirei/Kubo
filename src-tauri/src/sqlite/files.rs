use rusqlite::{config::DbConfig, limits::Limit, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::{self, File, Metadata, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};
use tempfile::NamedTempFile;

use super::{sqlite_error, ConnectionInfo, Result};

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];
const MAX_PROFILES: usize = 200;
const MAX_PROFILE_BYTES: u64 = 1024 * 1024;

struct Location {
    path: PathBuf,
    parent: PathBuf,
    parent_identity: Metadata,
}

impl Location {
    fn new(path: &Path) -> Result<Self> {
        if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
            return Err("Selecciona una ruta absoluta de un archivo local.".into());
        }
        let name = path.file_name().ok_or("Selecciona un archivo local.")?;
        if name.to_str().is_none() {
            return Err("El nombre del archivo debe usar UTF-8.".into());
        }
        let parent = fs::canonicalize(path.parent().ok_or("Selecciona una carpeta local.")?)
            .map_err(|_| "No se pudo acceder a la carpeta seleccionada.")?;
        let parent_identity = fs::symlink_metadata(&parent)
            .map_err(|_| "No se pudo acceder a la carpeta seleccionada.")?;
        if !parent_identity.is_dir() {
            return Err("La carpeta seleccionada no es un directorio.".into());
        }
        let path = parent.join(name);
        if path.to_str().is_none() {
            return Err("La ruta debe usar UTF-8.".into());
        }
        Ok(Self {
            path,
            parent,
            parent_identity,
        })
    }

    fn validate_parent(&self) -> Result<()> {
        let meta = fs::symlink_metadata(&self.parent)
            .map_err(|_| "La carpeta del archivo ya no está disponible.")?;
        let actual = fs::canonicalize(&self.parent)
            .map_err(|_| "La carpeta del archivo ya no está disponible.")?;
        if !meta.is_dir() || actual != self.parent || !same_identity(&self.parent_identity, &meta) {
            return Err("La carpeta del archivo cambió. Selecciona el archivo de nuevo.".into());
        }
        Ok(())
    }
}

pub(super) struct SelectedFile {
    location: Location,
    identity: Metadata,
}

impl SelectedFile {
    pub(super) fn existing(path: &Path) -> Result<Self> {
        let location = Location::new(path)?;
        let identity = regular_file(&location.path)?;
        Ok(Self { location, identity })
    }

    pub(super) fn path(&self) -> &Path {
        &self.location.path
    }

    pub(super) fn same_file(&self, other: &Self) -> bool {
        same_identity(&self.identity, &other.identity)
    }

    pub(super) fn open_read(&self) -> Result<File> {
        self.validate_file()?;
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let file = options
            .open(self.path())
            .map_err(|_| "No se pudo leer el archivo seleccionado.")?;
        let meta = file
            .metadata()
            .map_err(|_| "No se pudo leer el archivo seleccionado.")?;
        if !regular_metadata(&meta) || !same_identity(&self.identity, &meta) {
            return Err("El archivo cambió durante la selección. Vuelve a seleccionarlo.".into());
        }
        Ok(file)
    }

    pub(super) fn validate(&self) -> Result<()> {
        self.validate_file()?;
        for suffix in SIDECARS {
            if let Some(meta) = optional_metadata(&sidecar(self.path(), suffix))? {
                if !regular_metadata(&meta) || !same_owner(&self.identity, &meta) {
                    return Err("Un archivo auxiliar de SQLite no es regular o pertenece a otro propietario.".into());
                }
            }
        }
        Ok(())
    }

    pub(super) fn open_database(&self, read_only: bool) -> Result<Connection> {
        self.validate()?;
        if fs::metadata(self.path())
            .map_err(|_| "No se pudo leer el archivo seleccionado.")?
            .len()
            == 0
        {
            return Err("El archivo seleccionado está vacío. Para inicializar una base, crea un archivo nuevo.".into());
        }
        // Let SQLite validate the file itself. Opening and closing an unrelated
        // descriptor for an already open inode can release SQLite's POSIX locks.
        let connection = open_connection(self.path(), read_only)?;
        self.validate()?;
        connection
            .pragma_query_value(Some("main"), "schema_version", |row| row.get::<_, i64>(0))
            .map_err(sqlite_error)?;
        Ok(connection)
    }

    pub(super) fn validate_file(&self) -> Result<()> {
        self.location.validate_parent()?;
        let meta = regular_file(self.path())?;
        if !same_identity(&self.identity, &meta) {
            return Err(
                "El archivo fue sustituido. Ciérralo y selecciona el nuevo archivo.".into(),
            );
        }
        Ok(())
    }
}

pub(super) struct NewFile(Location);

impl NewFile {
    pub(super) fn new(path: &Path) -> Result<Self> {
        let destination = Self(Location::new(path)?);
        destination.validate_missing()?;
        Ok(destination)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0.path
    }

    pub(super) fn stage(&self) -> Result<NamedTempFile> {
        self.0.validate_parent()?;
        tempfile::Builder::new()
            .prefix(".kubo-sqlite-")
            .tempfile_in(&self.0.parent)
            .map_err(|_| "No se pudo preparar un archivo temporal en la carpeta elegida.".into())
    }

    pub(super) fn publish(
        &self,
        staging: NamedTempFile,
        before_publish: impl FnOnce() -> Result<()>,
    ) -> Result<u64> {
        staging
            .as_file()
            .sync_all()
            .map_err(|_| "No se pudo guardar el archivo temporal.")?;
        let identity = staging
            .as_file()
            .metadata()
            .map_err(|_| "No se pudo inspeccionar el archivo temporal.")?;
        if !same_identity(&identity, &regular_file(staging.path())?) {
            return Err("El archivo temporal fue sustituido. El destino no se publicó.".into());
        }
        let bytes = identity.len();
        self.validate_missing()?;
        before_publish()?;
        staging.persist_noclobber(self.path()).map_err(|_| {
            "No se pudo publicar el archivo nuevo. Comprueba permisos y que el destino no exista."
        })?;
        Ok(bytes)
    }

    fn validate_missing(&self) -> Result<()> {
        self.0.validate_parent()?;
        if optional_metadata(self.path())?.is_some() {
            return Err("El destino ya existe. Elige un nombre de archivo nuevo.".into());
        }
        for suffix in SIDECARS {
            if optional_metadata(&sidecar(self.path(), suffix))?.is_some() {
                return Err(
                    "El nombre elegido tiene archivos auxiliares de SQLite. Elige otro destino."
                        .into(),
                );
            }
        }
        Ok(())
    }
}

pub(super) fn open_connection(path: &Path, read_only: bool) -> Result<Connection> {
    let access = if read_only {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    let connection = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NOFOLLOW)
        .map_err(sqlite_error)?;
    connection
        .busy_timeout(Duration::from_millis(650))
        .map_err(sqlite_error)?;
    for (config, enabled) in [
        (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, true),
        (DbConfig::SQLITE_DBCONFIG_DQS_DML, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DDL, false),
    ] {
        connection
            .set_db_config(config, enabled)
            .map_err(sqlite_error)?;
    }
    connection
        .set_limit(Limit::SQLITE_LIMIT_LENGTH, 8 * 1024 * 1024)
        .map_err(sqlite_error)?;
    connection
        .set_limit(Limit::SQLITE_LIMIT_SQL_LENGTH, 256 * 1024)
        .map_err(sqlite_error)?;
    Ok(connection)
}

fn regular_file(path: &Path) -> Result<Metadata> {
    let meta = optional_metadata(path)?.ok_or("No se encontró el archivo seleccionado.")?;
    if !regular_metadata(&meta) {
        return Err(
            "Selecciona un archivo regular sin enlaces simbólicos ni alias físicos.".into(),
        );
    }
    Ok(meta)
}

fn optional_metadata(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("No se pudo inspeccionar el archivo seleccionado.".into()),
    }
}

fn regular_metadata(meta: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.is_file() && meta.nlink() == 1
    }
    #[cfg(not(unix))]
    meta.is_file()
}

fn same_identity(first: &Metadata, second: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        first.dev() == second.dev() && first.ino() == second.ino()
    }
    #[cfg(not(unix))]
    {
        first.created().ok() == second.created().ok()
    }
}

fn same_owner(first: &Metadata, second: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        first.uid() == second.uid()
    }
    #[cfg(not(unix))]
    {
        let _ = (first, second);
        true
    }
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().into();
    name.push(suffix);
    PathBuf::from(name)
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub(super) id: String,
    pub(super) path: String,
    name: String,
    pub(super) read_only: bool,
}

const PROFILE_FILENAME: &str = "sqlite-profiles.json";

pub(super) fn profiles(directory: &Path) -> Result<Vec<Profile>> {
    let path = directory.join(PROFILE_FILENAME);
    if optional_metadata(&path)?.is_none() {
        return Ok(Vec::new());
    }
    let file = SelectedFile::existing(&path)?.open_read()?;
    let mut contents = Vec::new();
    file.take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut contents)
        .map_err(|_| "No se pudieron leer los perfiles SQLite.")?;
    if contents.len() as u64 > MAX_PROFILE_BYTES {
        return Err("El archivo de perfiles SQLite supera el tamaño permitido.".into());
    }
    let profiles: Vec<Profile> = serde_json::from_slice(&contents)
        .map_err(|_| "El archivo de perfiles SQLite no es válido.")?;
    if profiles.len() > MAX_PROFILES {
        return Err("El archivo de perfiles SQLite supera el máximo de perfiles.".into());
    }
    Ok(profiles)
}

pub(super) fn save_profile(directory: &Path, info: &ConnectionInfo) -> Result<Profile> {
    let mut profiles = profiles(directory)?;
    if let Some(profile) = profiles
        .iter()
        .find(|profile| profile.path == info.path && profile.read_only == info.read_only)
    {
        return Ok(profile.clone());
    }
    let id = (1..=MAX_PROFILES)
        .map(|number| format!("sqlite-profile-{number}"))
        .find(|id| profiles.iter().all(|profile| &profile.id != id))
        .ok_or("Ya alcanzaste el máximo de perfiles guardados.")?;
    let profile = Profile {
        id,
        path: info.path.clone(),
        name: info.name.clone(),
        read_only: info.read_only,
    };
    profiles.push(profile.clone());
    write_profiles(directory, &profiles)?;
    Ok(profile)
}

pub(super) fn remove_profile(directory: &Path, id: &str) -> Result<()> {
    let mut profiles = profiles(directory)?;
    let index = profiles
        .iter()
        .position(|profile| profile.id == id)
        .ok_or("No se encontró este perfil SQLite.")?;
    profiles.remove(index);
    write_profiles(directory, &profiles)
}

fn write_profiles(directory: &Path, profiles: &[Profile]) -> Result<()> {
    fs::create_dir_all(directory)
        .map_err(|_| "No se pudo preparar la carpeta de perfiles SQLite.")?;
    let location = Location::new(&directory.join(PROFILE_FILENAME))?;
    let mut staging = NamedTempFile::new_in(&location.parent)
        .map_err(|_| "No se pudo guardar el archivo de perfiles SQLite.")?;
    serde_json::to_writer_pretty(staging.as_file_mut(), profiles)
        .map_err(|_| "No se pudieron guardar los perfiles SQLite.")?;
    staging
        .as_file_mut()
        .flush()
        .and_then(|()| staging.as_file().sync_all())
        .map_err(|_| "No se pudieron guardar los perfiles SQLite.")?;
    location.validate_parent()?;
    if optional_metadata(&location.path)?.is_some() {
        regular_file(&location.path)?;
    }
    staging
        .persist(&location.path)
        .map_err(|_| "No se pudo actualizar el archivo de perfiles SQLite.")?;
    Ok(())
}
