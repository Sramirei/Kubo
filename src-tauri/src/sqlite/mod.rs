use rusqlite::{Connection, InterruptHandle};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, MutexGuard, TryLockError,
    },
    time::Duration,
};

mod files;
mod query;
mod schema;
mod transfer;
mod values;

pub use files::Profile;
pub use query::{QueryInput, QueryOutcome};
pub use schema::{DataPage, MutationInput, ObjectInfo, ReadInput, Structure};
pub use transfer::{TransferInfo, TransferJob};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Default)]
pub struct State {
    inner: Arc<Registry>,
}

#[derive(Default)]
struct Registry {
    next_session: AtomicU64,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    transfers: Mutex<HashMap<String, Arc<transfer::TransferControl>>>,
    profile_access: Mutex<()>,
}

struct Session {
    info: ConnectionInfo,
    file: files::SelectedFile,
    connection: Mutex<Connection>,
    interrupt: InterruptHandle,
    active: Mutex<Option<ActiveQuery>>,
    closed: AtomicBool,
}

struct ActiveQuery {
    id: String,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    id: String,
    path: String,
    name: String,
    read_only: bool,
}

impl State {
    pub fn open(&self, path: &Path, read_only: bool) -> Result<ConnectionInfo> {
        let file = files::SelectedFile::existing(path)?;
        let connection = file.open_database(read_only)?;
        let actual_read_only = connection.is_readonly("main").map_err(sqlite_error)?;
        if !read_only && actual_read_only {
            return Err(
                "SQLite solo permite leer este archivo. Ábrelo en modo de solo lectura.".into(),
            );
        }
        let mut sessions = lock(&self.inner.sessions)?;
        let path = file.path().to_str().ok_or("La ruta debe usar UTF-8.")?;
        if let Some(session) = sessions.values().find(|session| {
            session.info.path == path
                && session.info.read_only == read_only
                && session.file.same_file(&file)
        }) {
            return Ok(session.info.clone());
        }
        let id = self.inner.next_session.fetch_add(1, Ordering::Relaxed);
        let info = ConnectionInfo {
            id: format!("sqlite-{id}"),
            path: path.to_owned(),
            name: file
                .path()
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("El nombre del archivo debe usar UTF-8.")?
                .to_owned(),
            read_only,
        };
        sessions.insert(
            info.id.clone(),
            Arc::new(Session {
                info: info.clone(),
                file,
                interrupt: connection.get_interrupt_handle(),
                connection: Mutex::new(connection),
                active: Mutex::new(None),
                closed: AtomicBool::new(false),
            }),
        );
        Ok(info)
    }

    pub fn create(&self, path: &Path) -> Result<ConnectionInfo> {
        let file = files::NewFile::new(path)?;
        let staging = file.stage()?;
        {
            let connection = files::open_connection(staging.path(), false)?;
            connection
                .execute_batch("PRAGMA main.user_version = 0;")
                .map_err(sqlite_error)?;
        }
        file.publish(staging, || Ok(()))?;
        self.open(file.path(), false)
    }

    pub fn disconnect(&self, id: &str) -> Result<()> {
        let session = self.session(id)?;
        // Avoid invalidating an in-flight write or file transfer.
        let _connection = session.connection()?;
        session.closed.store(true, Ordering::Release);
        lock(&self.inner.sessions)?.remove(id);
        Ok(())
    }

    pub fn catalog(&self, id: &str) -> Result<Vec<ObjectInfo>> {
        let session = self.session(id)?;
        let mut connection = session.checked_connection()?;
        query::bounded(&mut connection, Duration::from_secs(10), |connection| {
            schema::catalog(connection)
        })
    }

    pub fn describe(&self, id: &str, object: &str) -> Result<Structure> {
        let session = self.session(id)?;
        let mut connection = session.checked_connection()?;
        query::bounded(&mut connection, Duration::from_secs(10), |connection| {
            let transaction = connection.unchecked_transaction().map_err(sqlite_error)?;
            schema::describe(&transaction, object)
        })
    }

    pub fn read(&self, input: ReadInput) -> Result<DataPage> {
        let session = self.session(&input.id)?;
        let mut connection = session.checked_connection()?;
        query::bounded(&mut connection, Duration::from_secs(10), |connection| {
            schema::read(connection, input)
        })
    }

    pub fn mutate(&self, input: MutationInput) -> Result<u64> {
        let session = self.session(&input.id)?;
        session.require_write()?;
        let mut connection = session.checked_connection()?;
        query::bounded(&mut connection, Duration::from_secs(15), |connection| {
            schema::mutate(connection, input)
        })
    }

    pub fn execute(&self, input: QueryInput) -> Result<QueryOutcome> {
        let session = self.session(&input.id)?;
        let mut connection = session.checked_connection()?;
        query::execute(&session, &mut connection, input)
    }

    pub fn cancel(&self, id: &str, operation_id: &str) -> Result<()> {
        let session = self.session(id)?;
        let active = lock(&session.active)?;
        let active = active
            .as_ref()
            .filter(|active| active.id == operation_id)
            .ok_or("Esta consulta ya terminó o todavía no ha empezado.")?;
        active.cancel.store(true, Ordering::Release);
        session.interrupt.interrupt();
        Ok(())
    }

    pub fn start_transfer(&self, operation_id: &str) -> Result<TransferJob> {
        TransferJob::register(&self.inner, operation_id)
    }

    pub fn cancel_transfer(&self, operation_id: &str) -> Result<()> {
        let signal = lock(&self.inner.transfers)?
            .get(operation_id)
            .cloned()
            .ok_or("La transferencia SQLite ya terminó.")?;
        signal.cancel()
    }

    pub fn export_csv(
        &self,
        id: &str,
        object: &str,
        path: &Path,
        job: &TransferJob,
    ) -> Result<TransferInfo> {
        job.validate(&self.inner)?;
        let session = self.session(id)?;
        let mut connection = session.checked_connection()?;
        job.timed(&mut connection, Duration::from_secs(300), |connection| {
            transfer::export_csv(connection, object, path, job)
        })
    }

    pub fn import_csv(
        &self,
        id: &str,
        object: &str,
        path: &Path,
        typed: bool,
        job: &TransferJob,
    ) -> Result<TransferInfo> {
        job.validate(&self.inner)?;
        let session = self.session(id)?;
        session.require_write()?;
        let mut connection = session.checked_connection()?;
        let source = files::SelectedFile::existing(path)?;
        if lock(&self.inner.sessions)?
            .values()
            .any(|session| session.file.same_file(&source))
        {
            return Err("El CSV seleccionado es un archivo abierto como base SQLite.".into());
        }
        job.timed(&mut connection, Duration::from_secs(300), |connection| {
            transfer::import_csv(connection, &source, object, typed, job)
        })
    }

    pub fn backup(&self, id: &str, path: &Path, job: &TransferJob) -> Result<TransferInfo> {
        job.validate(&self.inner)?;
        let session = self.session(id)?;
        let connection = session.checked_connection()?;
        transfer::backup(&connection, path, job)
    }

    pub fn restore(
        &self,
        source: &Path,
        destination: &Path,
        job: &TransferJob,
    ) -> Result<ConnectionInfo> {
        job.validate(&self.inner)?;
        let source = files::SelectedFile::existing(source)?;
        let connection = source.open_database(true)?;
        transfer::backup(&connection, destination, job)?;
        self.open(destination, false)
    }

    pub fn profiles(&self, directory: &Path) -> Result<Vec<Profile>> {
        let _guard = lock(&self.inner.profile_access)?;
        files::profiles(directory)
    }

    pub fn save_profile(&self, directory: &Path, id: &str) -> Result<Profile> {
        let session = self.session(id)?;
        session.file.validate()?;
        let _guard = lock(&self.inner.profile_access)?;
        files::save_profile(directory, &session.info)
    }

    pub fn remove_profile(&self, directory: &Path, profile_id: &str) -> Result<()> {
        let _guard = lock(&self.inner.profile_access)?;
        files::remove_profile(directory, profile_id)
    }

    pub fn open_profile(&self, directory: &Path, profile_id: &str) -> Result<ConnectionInfo> {
        let profile = self
            .profiles(directory)?
            .into_iter()
            .find(|profile| profile.id == profile_id)
            .ok_or("No se encontró este perfil SQLite.")?;
        self.open(&PathBuf::from(profile.path), profile.read_only)
    }

    fn session(&self, id: &str) -> Result<Arc<Session>> {
        lock(&self.inner.sessions)?
            .get(id)
            .cloned()
            .ok_or_else(|| "El archivo SQLite ya no está abierto.".into())
    }
}

impl Session {
    fn connection(&self) -> Result<MutexGuard<'_, Connection>> {
        let connection = self.connection.try_lock().map_err(|err| match err {
            TryLockError::WouldBlock => "Hay otra operación en curso en este archivo.",
            TryLockError::Poisoned(_) => "La sesión SQLite no está disponible.",
        })?;
        if self.closed.load(Ordering::Acquire) {
            return Err("El archivo SQLite ya no está abierto.".into());
        }
        Ok(connection)
    }

    fn checked_connection(&self) -> Result<MutexGuard<'_, Connection>> {
        let connection = self.connection()?;
        self.file.validate()?;
        Ok(connection)
    }

    fn require_write(&self) -> Result<()> {
        if self.info.read_only {
            return Err("El archivo SQLite se abrió en modo de solo lectura.".into());
        }
        Ok(())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| "El estado SQLite no está disponible.".into())
}

fn sqlite_error(error: rusqlite::Error) -> String {
    use rusqlite::ErrorCode;
    // SQLite messages may embed SQL, values or paths.
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) =>
            "El archivo SQLite está ocupado por otra operación. Intenta de nuevo.",
        Some(ErrorCode::ReadOnly | ErrorCode::PermissionDenied) =>
            "SQLite no tiene permisos para completar esta operación.",
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) =>
            "El archivo no es una base SQLite válida o está dañado.",
        Some(ErrorCode::ConstraintViolation) =>
            "El cambio infringe una restricción de SQLite. Revisa claves, campos obligatorios y relaciones.",
        Some(ErrorCode::TooBig) => "SQLite excedió el límite de tamaño de un valor o una fila.",
        Some(ErrorCode::AuthorizationForStatementDenied) =>
            "SQLite bloqueó una operación que requiere acceso fuera del archivo o modifica la configuración de conexión.",
        Some(ErrorCode::OperationInterrupted) => "SQLite interrumpió la operación.",
        Some(ErrorCode::DiskFull) => "No hay suficiente espacio para completar la operación SQLite.",
        _ => "SQLite no pudo completar la operación. Revisa el SQL, el archivo y su estructura.",
    }.into()
}

#[cfg(test)]
mod tests;
