use super::{db_error, quote_ident, validate_host, DatabaseState, Session};
use serde::Serialize;
use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};
use tempfile::{Builder, NamedTempFile};
use tokio_postgres::{Client, NoTls};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum BackupKind {
    Backup,
    Restore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum BackupPhase {
    Preparing,
    Dumping,
    Validating,
    Creating,
    Restoring,
    Finalizing,
    Cancelling,
    Completed,
    Cancelled,
    Failed,
}

impl BackupPhase {
    fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed)
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupJob {
    pub id: String,
    kind: BackupKind,
    phase: BackupPhase,
    bytes: Option<u64>,
    database: String,
    error: Option<String>,
}

#[derive(Debug)]
enum Failure {
    Cancelled,
    Failed(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

struct Operation(Mutex<BackupJob>);

impl Operation {
    fn new(id: String, kind: BackupKind, database: String) -> Self {
        Self(Mutex::new(BackupJob {
            id,
            kind,
            phase: BackupPhase::Preparing,
            bytes: None,
            database,
            error: None,
        }))
    }

    fn snapshot(&self) -> BackupJob {
        self.0.lock().unwrap().clone()
    }

    fn cancel(&self) -> BackupJob {
        let mut job = self.0.lock().unwrap();
        if !job.phase.terminal() && job.phase != BackupPhase::Finalizing {
            job.phase = BackupPhase::Cancelling;
        }
        job.clone()
    }

    fn checkpoint(&self) -> Result<(), Failure> {
        if self.0.lock().unwrap().phase == BackupPhase::Cancelling {
            return Err(Failure::Cancelled);
        }
        Ok(())
    }

    fn enter(&self, phase: BackupPhase) -> Result<(), Failure> {
        let mut job = self.0.lock().unwrap();
        if job.phase == BackupPhase::Cancelling {
            return Err(Failure::Cancelled);
        }
        job.phase = phase;
        Ok(())
    }

    fn set_bytes(&self, bytes: u64) {
        self.0.lock().unwrap().bytes = Some(bytes);
    }

    fn finish(&self, outcome: Result<Option<u64>, Failure>) {
        let mut job = self.0.lock().unwrap();
        job.phase = match outcome {
            Ok(bytes) => {
                job.bytes = bytes;
                BackupPhase::Completed
            }
            Err(Failure::Cancelled) => BackupPhase::Cancelled,
            Err(Failure::Failed(message)) => {
                job.error = Some(message);
                BackupPhase::Failed
            }
        };
    }
}

#[derive(Default)]
struct Work {
    next: u64,
    closing: bool,
    jobs: VecDeque<Arc<Operation>>,
    worker: Option<JoinHandle<()>>,
}

#[derive(Default)]
pub struct BackupManager(Mutex<Work>);

impl BackupManager {
    pub async fn start_backup(
        &self,
        state: &DatabaseState,
        connection_id: &str,
        path: PathBuf,
    ) -> Result<BackupJob, String> {
        let session = state.session(connection_id).await?;
        validate_session(&session)?;
        let path = new_backup_destination(&path)?;
        self.start(
            BackupKind::Backup,
            session.info.database.clone(),
            move |job| dump(job, &session, &path).map(Some),
        )
    }

    pub async fn start_restore(
        &self,
        state: &DatabaseState,
        connection_id: &str,
        target: &str,
        confirmation: &str,
        path: PathBuf,
    ) -> Result<BackupJob, String> {
        validate_target(target, confirmation)?;
        let session = state.session(connection_id).await?;
        validate_session(&session)?;
        if !path.is_absolute() || path.file_name().is_none() {
            return Err("Selecciona un archivo de respaldo local.".into());
        }
        let target = target.to_owned();
        self.start(BackupKind::Restore, target.clone(), move |job| {
            restore(job, &session, &target, &path).map(|()| None)
        })
    }

    fn start(
        &self,
        kind: BackupKind,
        database: String,
        operation: impl FnOnce(&Operation) -> Result<Option<u64>, Failure> + Send + 'static,
    ) -> Result<BackupJob, String> {
        let mut work = self.0.lock().unwrap();
        if work.closing {
            return Err("Kubo está cerrando las operaciones de respaldo.".into());
        }
        if work
            .jobs
            .back()
            .is_some_and(|job| !job.snapshot().phase.terminal())
        {
            return Err("Ya hay un respaldo o una restauración en curso.".into());
        }
        if let Some(worker) = work.worker.take() {
            let _ = worker.join();
        }
        work.next += 1;
        let job = Arc::new(Operation::new(work.next.to_string(), kind, database));
        let initial = job.snapshot();
        let worker_job = Arc::clone(&job);
        work.worker = Some(
            thread::Builder::new()
                .name("kubo-postgresql-backup".into())
                .spawn(move || worker_job.finish(operation(&worker_job)))
                .map_err(|_| "No se pudo iniciar la operación de respaldo.")?,
        );
        work.jobs.push_back(job);
        if work.jobs.len() > 16 {
            work.jobs.pop_front();
        }
        Ok(initial)
    }

    fn operation(&self, job_id: &str) -> Result<Arc<Operation>, String> {
        self.0
            .lock()
            .unwrap()
            .jobs
            .iter()
            .find(|job| job.0.lock().unwrap().id == job_id)
            .cloned()
            .ok_or_else(|| "La operación de respaldo ya no está disponible.".into())
    }

    pub fn status(&self, job_id: &str) -> Result<BackupJob, String> {
        Ok(self.operation(job_id)?.snapshot())
    }

    pub fn cancel(&self, job_id: &str) -> Result<BackupJob, String> {
        Ok(self.operation(job_id)?.cancel())
    }

    pub fn shutdown(&self) {
        let mut work = self.0.lock().unwrap();
        work.closing = true;
        if let Some(job) = work.jobs.back() {
            job.cancel();
        }
        if let Some(worker) = work.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for BackupManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn validate_session(session: &Session) -> Result<(), String> {
    validate_host(&session.info.host)?;
    if session.client.is_closed() {
        return Err("La conexión ya está cerrada. Vuelve a conectar.".into());
    }
    Ok(())
}

fn validate_target(target: &str, confirmation: &str) -> Result<(), String> {
    if target != confirmation {
        return Err("Repite el nombre exacto de la base nueva para confirmar.".into());
    }
    if target.is_empty()
        || target.len() > 63
        || target.trim() != target
        || target.chars().any(char::is_control)
    {
        return Err("Introduce un nombre de hasta 63 bytes, sin espacios al inicio o al final ni caracteres de control.".into());
    }
    if matches!(target, "postgres" | "template0" | "template1") {
        return Err("El nombre está reservado para una base del sistema.".into());
    }
    Ok(())
}

fn new_backup_destination(path: &Path) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .filter(|_| path.is_absolute())
        .ok_or("Selecciona una ruta de archivo local.")?;
    let parent = path
        .parent()
        .ok_or("Selecciona una carpeta para guardar el respaldo.")?;
    let parent = parent
        .canonicalize()
        .map_err(|_| "La carpeta de destino no está disponible.")?;
    if !parent.is_dir() {
        return Err("Selecciona una carpeta para guardar el respaldo.".into());
    }
    let path = parent.join(name);
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            Err("Ya existe un archivo en ese destino. Selecciona un nombre disponible.".into())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path),
        Err(_) => Err("No se pudo comprobar el archivo de destino.".into()),
    }
}

fn postgres_release(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    Some((
        major,
        if major < 10 {
            parts.next()?.parse().ok()?
        } else {
            0
        },
    ))
}

fn find_tool(job: &Operation, name: &str, server_version: &str) -> Result<PathBuf, Failure> {
    let expected = postgres_release(server_version)
        .ok_or("No se pudo verificar la versión del servidor PostgreSQL.")?;
    for directory in crate::discovery::environment_directories() {
        job.checkpoint()?;
        let binary = directory.path.join(if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.into()
        });
        if !binary.is_file() {
            continue;
        }
        let Ok(result) = crate::probe::run(&binary, &["--version"], Duration::from_secs(2)) else {
            continue;
        };
        if result.code == Some(0)
            && crate::probe::version("postgresql", &result.stdout)
                .and_then(|version| postgres_release(&version))
                == Some(expected)
        {
            return Ok(binary);
        }
    }
    job.checkpoint()?;
    Err(format!("No se encontró {name} de la misma versión principal que el servidor PostgreSQL. Comprueba las herramientas de la instalación.").into())
}

fn libpq_database(database: &str) -> String {
    format!(
        "dbname='{}'",
        database.replace('\\', "\\\\").replace('\'', "\\'")
    )
}

fn tool_command(path: &Path) -> Command {
    let mut command = Command::new(path);
    command
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        command
            .current_dir(&root)
            .env("SystemRoot", &root)
            .env_remove("PATH")
            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    command
}

fn connection_args(
    command: &mut Command,
    session: &Session,
    database: &str,
) -> Result<(), Failure> {
    let host = validate_host(&session.info.host)?;
    let password = std::str::from_utf8(session.config.get_password().unwrap_or_default())
        .map_err(|_| "No está disponible la credencial de la sesión.")?;
    command
        .args(["--no-password", "--host", host, "--port"])
        .arg(session.info.port.to_string())
        .arg(format!("--username={}", session.info.user))
        .arg(format!("--dbname={}", libpq_database(database)))
        .env("PGPASSWORD", password)
        .env(
            "PGPASSFILE",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("PGCONNECT_TIMEOUT", "5")
        .env("PGSSLMODE", "disable")
        .env("PGGSSENCMODE", "disable")
        .env("PGAPPNAME", "Kubo respaldos");
    // Let PostgreSQL interrupt statements when Kubo closes its tool's connection.
    if postgres_release(&session.info.version).is_some_and(|(major, _)| major >= 14) {
        command.env("PGOPTIONS", "-c client_connection_check_interval=500");
    }
    Ok(())
}

// The process group belongs to this worker until try_wait has reaped its leader.
struct OwnedChild(Option<Child>);

impl Drop for OwnedChild {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            #[cfg(unix)]
            // SAFETY: Command::process_group made this unreaped child the group leader.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn run_tool(
    job: &Operation,
    mut command: Command,
    progress: impl Fn(),
    failure: &str,
) -> Result<(), Failure> {
    job.checkpoint()?;
    let mut process = OwnedChild(Some(command.spawn().map_err(|_| {
        "No se pudo ejecutar la herramienta PostgreSQL. Comprueba permisos y credenciales."
    })?));
    // Keep PGPASSWORD only in the child once it starts.
    drop(command);
    loop {
        job.checkpoint()?;
        progress();
        match process.0.as_mut().unwrap().try_wait() {
            Ok(Some(status)) => {
                process.0 = None;
                return if status.success() {
                    Ok(())
                } else {
                    Err(failure.into())
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(75)),
            Err(_) => {
                return Err(
                    "No se pudo verificar el resultado de la herramienta PostgreSQL.".into(),
                )
            }
        }
    }
}

fn dump(job: &Operation, session: &Session, path: &Path) -> Result<u64, Failure> {
    let tool = find_tool(job, "pg_dump", &session.info.version)?;
    let parent = path
        .parent()
        .ok_or("La carpeta de respaldo no está disponible.")?;
    let mut temporary = Builder::new()
        .prefix(".kubo-backup-")
        .tempfile_in(parent)
        .map_err(|_| {
            "No se pudo crear el archivo temporal. Comprueba los permisos de la carpeta."
        })?;
    let mut command = tool_command(&tool);
    connection_args(&mut command, session, &session.info.database)?;
    command
        .args(["--format=custom", "--lock-wait-timeout=5000"])
        .stdout(
            temporary
                .as_file()
                .try_clone()
                .map_err(|_| "No se pudo abrir el archivo temporal.")?,
        );
    job.enter(BackupPhase::Dumping)?;
    run_tool(job, command, || update_bytes(job, &temporary),
        "pg_dump no pudo respaldar la base. Comprueba permisos de lectura, bloqueos y espacio disponible.")?;
    let bytes = temporary
        .as_file()
        .metadata()
        .map_err(|_| "No se pudo verificar el respaldo escrito.")?
        .len();
    if !has_archive_signature(temporary.as_file_mut()) {
        return Err("pg_dump no produjo un respaldo PostgreSQL válido.".into());
    }
    job.set_bytes(bytes);
    temporary
        .as_file()
        .sync_all()
        .map_err(|_| "No se pudo guardar el respaldo completo. Comprueba el espacio disponible.")?;
    job.enter(BackupPhase::Finalizing)?;
    temporary.persist_noclobber(path).map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            "Otro archivo ocupa el destino. Elige un nombre disponible."
        } else {
            "No se pudo publicar el respaldo. Comprueba permisos y espacio en disco."
        }
    })?;
    Ok(bytes)
}

fn update_bytes(job: &Operation, temporary: &NamedTempFile) {
    if let Ok(metadata) = temporary.as_file().metadata() {
        job.set_bytes(metadata.len());
    }
}

fn open_archive(path: &Path) -> Result<File, Failure> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let mut file = options
        .open(path)
        .map_err(|_| "No se pudo abrir el archivo de respaldo.")?;
    if !file.metadata().is_ok_and(|metadata| metadata.is_file()) {
        return Err("Selecciona un archivo de respaldo regular.".into());
    }
    if !has_archive_signature(&mut file) {
        return Err(
            "El archivo seleccionado no es un respaldo PostgreSQL en formato custom.".into(),
        );
    }
    file.rewind()
        .map_err(|_| "No se pudo leer el archivo de respaldo.")?;
    Ok(file)
}

fn has_archive_signature(file: &mut File) -> bool {
    let mut signature = [0; 5];
    file.rewind().is_ok() && file.read_exact(&mut signature).is_ok() && &signature == b"PGDMP"
}

fn archive_input(archive: &File) -> Result<File, Failure> {
    archive
        .try_clone()
        .map_err(|_| "No se pudo leer el archivo de respaldo.".into())
}

fn restore(job: &Operation, session: &Session, target: &str, path: &Path) -> Result<(), Failure> {
    let tool = find_tool(job, "pg_restore", &session.info.version)?;
    job.enter(BackupPhase::Validating)?;
    let mut archive = open_archive(path)?;
    let mut list = tool_command(&tool);
    list.args(["--format=custom", "--list"])
        .stdin(archive_input(&archive)?);
    run_tool(job, list, || {},
        "pg_restore no reconoce el archivo. Comprueba su formato, integridad y versión de PostgreSQL.")?;
    archive
        .rewind()
        .map_err(|_| "No se pudo volver a leer el respaldo.")?;
    job.enter(BackupPhase::Creating)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "No se pudo preparar la conexión de administración.")?;
    runtime.block_on(restore_in_new_database(
        job, session, target, &tool, &archive,
    ))
}

async fn database_oid(maintenance: &Client, database: &str) -> Result<Option<u32>, String> {
    maintenance
        .query_opt(
            "SELECT oid FROM pg_database WHERE datname = $1",
            &[&database],
        )
        .await
        .map(|row| row.map(|row| row.get(0)))
        .map_err(db_error)
}

async fn restore_in_new_database(
    job: &Operation,
    session: &Session,
    target: &str,
    tool: &Path,
    archive: &File,
) -> Result<(), Failure> {
    let mut config = session.config.clone();
    config.dbname("postgres");
    let (maintenance, connection) =
        tokio::time::timeout(Duration::from_secs(8), config.connect(NoTls))
            .await
            .map_err(|_| "La conexión de administración a postgres tardó demasiado.")?
            .map_err(db_error)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });

    let max_identifier_length: String = maintenance
        .query_one("SHOW max_identifier_length", &[])
        .await
        .map_err(db_error)?
        .get(0);
    let max_identifier_length = max_identifier_length
        .parse::<usize>()
        .map_err(|_| "No se pudo verificar el límite de identificadores de PostgreSQL.")?;
    if target.len() > max_identifier_length {
        return Err(
            "El nombre supera el límite de identificadores de este servidor PostgreSQL.".into(),
        );
    }
    if database_oid(&maintenance, target).await?.is_some() {
        return Err(
            "Ya existe una base de datos con ese nombre. Elige un nombre disponible.".into(),
        );
    }

    // This local random name prevents concurrent restore attempts from claiming the same DB.
    // Publish the confirmed name only after pg_restore commits successfully.
    let prefix = "kubo_restore_";
    let suffix_len = max_identifier_length.saturating_sub(prefix.len()).min(24);
    if suffix_len < 16 {
        return Err(
            "El límite de identificadores de PostgreSQL impide crear una base temporal segura."
                .into(),
        );
    }
    let name_token = Builder::new()
        .prefix(prefix)
        .rand_bytes(suffix_len)
        .tempfile()
        .map_err(|_| "No se pudo preparar un nombre temporal seguro.")?;
    let staging = name_token
        .path()
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or("No se pudo preparar un nombre temporal seguro.")?;
    let identifier = quote_ident(staging);
    job.checkpoint()?;
    maintenance
        .batch_execute(&format!(
            "CREATE DATABASE {identifier} WITH TEMPLATE template0"
        ))
        .await
        .map_err(db_error)?;
    let Ok(Some(created_oid)) = database_oid(&maintenance, staging).await else {
        return Err(format!(
            "No se pudo verificar la base temporal {staging}. Revisa su estado desde PostgreSQL."
        )
        .into());
    };

    let result = async {
        job.enter(BackupPhase::Restoring)?;
        let mut command = tool_command(tool);
        connection_args(&mut command, session, staging)?;
        command.args(["--format=custom", "--single-transaction", "--exit-on-error"])
            .stdin(archive_input(archive)?);
        run_tool(job, command, || {},
            "pg_restore no pudo restaurar el respaldo. Comprueba su integridad, los permisos, las extensiones y los roles requeridos.")?;
        job.enter(BackupPhase::Finalizing)?;
        if database_oid(&maintenance, staging).await? != Some(created_oid) {
            return Err("La base temporal cambió durante la restauración.".into());
        }
        maintenance.batch_execute(&format!("ALTER DATABASE {identifier} RENAME TO {}", quote_ident(target)))
            .await.map_err(db_error)?;
        Ok(())
    }.await;

    if result.is_err() {
        let still_owned = database_oid(&maintenance, staging)
            .await
            .is_ok_and(|oid| oid == Some(created_oid));
        if !still_owned
            || maintenance
                .batch_execute(&format!("DROP DATABASE {identifier}"))
                .await
                .is_err()
        {
            let cause = match result {
                Err(Failure::Failed(message)) => message,
                _ => "La operación se canceló.".into(),
            };
            return Err(format!("{cause} No se pudo limpiar con seguridad la base temporal {staging}. Revisa su estado y sus conexiones.").into());
        }
    }
    result
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
