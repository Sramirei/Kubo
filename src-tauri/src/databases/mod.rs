#[cfg(test)]
mod acceptance_tests;
mod actions;
pub mod administration;
mod agent;
pub mod backups;
pub mod credentials;
mod explorer;
mod postgres;
pub mod profiles;
mod query;
pub mod structure;
#[cfg(test)]
mod tests;
mod types;

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::Mutex;
use tokio_postgres::{Client, NoTls};
pub use types::*;

#[derive(Default)]
pub struct DatabaseState {
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    next: AtomicU64,
    connecting: Mutex<()>,
    restoring: Mutex<()>,
    saved_sessions: Mutex<HashMap<String, String>>,
}

struct Session {
    closing: AtomicBool,
    info: ConnectionInfo,
    client: Client,
    sql: Client,
    sql_pid: i32,
    browse_gate: Mutex<()>,
    sql_gate: Mutex<()>,
    cancel_gate: Mutex<()>,
    active_operation: Mutex<Option<String>>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
    config: tokio_postgres::Config,
}
impl Drop for Session {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

fn validate_host(host: &str) -> Result<&str, String> {
    match host.trim() { "localhost" | "local host" | "LOCALHOST" | "127.0.0.1" => Ok("127.0.0.1"), "::1" => Ok("::1"),
        _ => Err("Introduce localhost, 127.0.0.1 o ::1. Las conexiones remotas todavía no están disponibles.".into()) }
}
fn quote_ident(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}
fn qualified(table: &TableRef) -> String {
    format!(
        "{}.{}",
        quote_ident(&table.schema),
        quote_ident(&table.name)
    )
}
fn db_error(error: tokio_postgres::Error) -> String {
    let Some(db) = error.as_db_error() else {
        return "No se pudo completar la conexión. Comprueba el servidor y vuelve a conectar."
            .into();
    };
    let message = match db.code().code() {
        "57P01" | "57P02" | "57P03" => {
            "El servidor se detuvo o reinició. Comprueba su estado y vuelve a conectar"
        }
        "28P01" | "28000" => "Usuario o contraseña incorrectos",
        "55006" => {
            "La base de datos tiene otras sesiones activas. Ciérralas antes de renombrar o eliminar"
        }
        "42P04" => "Ya existe una base de datos con ese nombre",
        "3D000" => "La base de datos no existe",
        "42501" => "El usuario no tiene permisos para esta operación",
        "23505" => "Ya existe un registro con esa clave única",
        "23503" => "Una relación entre tablas impide esta operación",
        "23502" => "Falta un valor obligatorio",
        "22P02" | "22007" | "22003" => "Un valor no corresponde al tipo de la columna",
        "22P04" => "CSV inválido: revisa campos, comillas y representación de NULL",
        "2BP01" => {
            "Hay objetos dependientes. Revisa las dependencias antes de eliminar; no se usa CASCADE"
        }
        "42P07" => "Ya existe un objeto con ese nombre",
        "23514" => "Un valor incumple una restricción CHECK de la tabla",
        "42601" => "Revisa la sintaxis de la consulta",
        "57014" => "La consulta fue cancelada o alcanzó su tiempo máximo",
        "55P03" => "El objeto está bloqueado por otra operación",
        "25P02" => "La transacción tiene un error. Ejecuta ROLLBACK antes de continuar",
        _ => "PostgreSQL no pudo completar la operación",
    };
    format!("{message} ({}).", db.code().code())
}
impl DatabaseState {
    async fn session(&self, id: &str) -> Result<Arc<Session>, String> {
        let session = self
            .sessions
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| "La conexión ya está cerrada. Vuelve a conectar.".to_owned())?;
        if session.closing.load(Ordering::Acquire) {
            return Err("La conexión se está cerrando.".into());
        }
        Ok(session)
    }
    pub async fn connect(&self, input: ConnectionInput) -> Result<ConnectionInfo, String> {
        let host = validate_host(&input.host)?;
        if input.port == 0
            || input.user.trim().is_empty()
            || input.database.trim().is_empty()
            || input.name.trim().is_empty()
            || input.name.len() > 100
            || input.user.len() > 256
            || input.database.len() > 256
            || input.password.len() > 4096
        {
            return Err("Revisa nombre, base de datos, usuario y puerto.".into());
        }
        let _connecting = self.connecting.lock().await;
        if self.sessions.lock().await.len() >= 5 {
            return Err("Desconecta una sesión antes de abrir otra (máximo cinco).".into());
        }
        let mut config = tokio_postgres::Config::new();
        config
            .host(host)
            .port(input.port)
            .user(&input.user)
            .password(&input.password)
            .dbname(&input.database)
            .application_name("Kubo")
            .connect_timeout(Duration::from_secs(5))
            .options("-c statement_timeout=10000 -c lock_timeout=3000");
        let (client, connection) =
            tokio::time::timeout(Duration::from_secs(8), config.connect(NoTls))
                .await
                .map_err(|_| {
                    "La conexión tardó demasiado. Comprueba el puerto y el servidor.".to_owned()
                })?
                .map_err(db_error)?;
        let driver = tokio::spawn(async move {
            let _ = connection.await;
        });
        let second = tokio::time::timeout(Duration::from_secs(8), config.connect(NoTls)).await;
        let (sql, connection) = match second {
            Ok(Ok(pair)) => pair,
            other => {
                driver.abort();
                return Err(match other {
                    Ok(Err(e)) => db_error(e),
                    _ => "La conexión tardó demasiado.".into(),
                });
            }
        };
        let sql_driver = tokio::spawn(async move {
            let _ = connection.await;
        });
        let setup = async {
            let version: String = client.query_one("SHOW server_version", &[]).await?.get(0);
            let pid: i32 = sql.query_one("SELECT pg_backend_pid()", &[]).await?.get(0);
            Ok::<_, tokio_postgres::Error>((version, pid))
        }
        .await;
        let (version, sql_pid) = match setup {
            Ok(value) => value,
            Err(e) => {
                driver.abort();
                sql_driver.abort();
                return Err(db_error(e));
            }
        };
        let id = self.next.fetch_add(1, Ordering::Relaxed).to_string();
        let info = ConnectionInfo {
            id: id.clone(),
            name: input.name.trim().to_owned(),
            host: host.into(),
            port: input.port,
            database: input.database,
            user: input.user,
            version,
        };
        let session = Session {
            closing: AtomicBool::new(false),
            info: info.clone(),
            config,
            client,
            sql,
            sql_pid,
            browse_gate: Mutex::new(()),
            sql_gate: Mutex::new(()),
            cancel_gate: Mutex::new(()),
            active_operation: Mutex::new(None),
            tasks: vec![driver, sql_driver],
        };
        self.sessions.lock().await.insert(id, Arc::new(session));
        Ok(info)
    }
    pub async fn disconnect(&self, id: &str) -> Result<(), String> {
        let session = self.sessions.lock().await.get(id).cloned();
        let Some(session) = session else {
            return Ok(());
        };
        if session.closing.swap(true, Ordering::AcqRel) {
            return Err("La conexión se está cerrando.".into());
        }
        let stop = async {
            {
                let _cancel = session.cancel_gate.lock().await;
                if session.active_operation.lock().await.is_some() {
                    tokio::time::timeout(
                        Duration::from_secs(3),
                        session.sql.cancel_token().cancel_query(NoTls),
                    )
                    .await
                    .map_err(|_| "No se confirmó la cancelación al cerrar.".to_owned())?
                    .map_err(db_error)?;
                }
            }
            if session.browse_gate.try_lock().is_err() {
                tokio::time::timeout(
                    Duration::from_secs(3),
                    session.client.cancel_token().cancel_query(NoTls),
                )
                .await
                .map_err(|_| "No se confirmó la cancelación de la operación visual.".to_owned())?
                .map_err(db_error)?;
            }
            let _browse = tokio::time::timeout(Duration::from_secs(5), session.browse_gate.lock())
                .await
                .map_err(|_| {
                    "La operación visual sigue activa; espera antes de cerrar.".to_owned()
                })?;
            let _sql = tokio::time::timeout(Duration::from_secs(5), session.sql_gate.lock())
                .await
                .map_err(|_| "La consulta sigue activa; espera antes de cerrar.".to_owned())?;
            Ok::<(), String>(())
        }
        .await;
        if let Err(error) = stop {
            session.closing.store(false, Ordering::Release);
            return Err(error);
        }
        self.finish_disconnect(&session).await;
        Ok(())
    }
    // Caller owns both operation gates and has marked the session as closing.
    async fn finish_disconnect(&self, session: &Session) {
        self.sessions.lock().await.remove(&session.info.id);
        self.saved_sessions
            .lock()
            .await
            .retain(|_, value| value != &session.info.id);
        for task in &session.tasks {
            task.abort();
        }
    }
    pub async fn catalog(&self, id: &str) -> Result<Vec<TableInfo>, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        postgres::catalog(&session.client).await
    }
    pub async fn describe(&self, id: &str, table: TableRef) -> Result<Vec<ColumnInfo>, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        postgres::describe(&session.client, &table).await
    }
    pub async fn read(&self, input: ReadInput) -> Result<DataPage, String> {
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        postgres::read(&session.client, input).await
    }
    pub async fn mutate(&self, input: MutationInput) -> Result<u64, String> {
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        postgres::mutate(&session.client, input).await
    }
    pub async fn export_csv(
        &self,
        id: &str,
        table: TableRef,
        path: &std::path::Path,
    ) -> Result<CsvExport, String> {
        let session = self.session(id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        actions::export_csv(&session.client, &table, path).await
    }
    pub async fn preview_import(&self, input: CsvImportInput) -> Result<CsvPreview, String> {
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        actions::preview_import(&session.client, &input).await
    }
    pub async fn import_csv(&self, input: CsvImportInput) -> Result<u64, String> {
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        actions::import_csv(&session.client, &input).await
    }
    pub async fn table_operation(&self, input: TableOperationInput) -> Result<(), String> {
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .browse_gate
            .try_lock()
            .map_err(|_| "Espera a que termine la operación actual.".to_owned())?;
        actions::table_operation(&session.client, &input).await
    }
    pub async fn execute(&self, input: QueryInput) -> Result<QueryOutcome, String> {
        let session = self.session(&input.connection_id).await?;
        let _guard = session
            .sql_gate
            .try_lock()
            .map_err(|_| "Ya hay una consulta ejecutándose en esta conexión.".to_owned())?;
        if input.operation_id.is_empty() || input.operation_id.len() > 100 {
            return Err("Identificador de consulta inválido.".into());
        }
        {
            let _cancel_guard = session.cancel_gate.lock().await;
            if session.closing.load(Ordering::Acquire) {
                return Err("La conexión se está cerrando.".into());
            }
            *session.active_operation.lock().await = Some(input.operation_id.clone());
        }
        let result = query::execute(&session, input).await;
        let _cancel_guard = session.cancel_gate.lock().await;
        *session.active_operation.lock().await = None;
        drop(_cancel_guard);
        drop(_guard);
        let outcome = result?;
        if outcome.session_closed && !session.closing.load(Ordering::Acquire) {
            self.disconnect(&session.info.id).await?;
        }
        Ok(outcome)
    }
    pub async fn cancel(&self, id: &str, operation_id: &str) -> Result<(), String> {
        let session = self.session(id).await?;
        let _cancel_guard = session.cancel_gate.lock().await;
        if session.active_operation.lock().await.as_deref() != Some(operation_id)
            || session.sql_gate.try_lock().is_ok()
        {
            return Ok(());
        }
        tokio::time::timeout(
            Duration::from_secs(3),
            session.sql.cancel_token().cancel_query(NoTls),
        )
        .await
        .map_err(|_| "No se confirmó la cancelación. La consulta puede seguir activa.".to_owned())?
        .map_err(db_error)?;
        match tokio::time::timeout(Duration::from_secs(3), session.sql.simple_query("SELECT 1")).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(error)) if error.as_db_error().is_some_and(|e|e.code().code()=="25P02" || e.code().code()=="57014") => Ok(()),
            _ => Err("Se solicitó la cancelación, pero no se confirmó la disponibilidad de la sesión. Desconecta antes de volver a ejecutar.".into()),
        }
    }
}

impl DatabaseState {
    pub async fn profile_from_session(
        &self,
        id: &str,
        profile_id: String,
    ) -> Result<(ConnectionProfile, String), String> {
        let session = self.session(id).await?;
        let profile = ConnectionProfile {
            id: profile_id,
            name: session.info.name.clone(),
            host: session.info.host.clone(),
            port: session.info.port,
            database: session.info.database.clone(),
            user: session.info.user.clone(),
            auto_connect: true,
        };
        let password =
            String::from_utf8(session.config.get_password().unwrap_or_default().to_vec())
                .map_err(|_| "Credencial no disponible.".to_owned())?;
        Ok((profile, password))
    }
    pub async fn mark_saved_session(&self, profile_id: String, id: String) {
        self.saved_sessions.lock().await.insert(profile_id, id);
    }
    pub async fn reconnect_saved(
        &self,
        profile: ConnectionProfile,
        password: String,
    ) -> Result<ConnectionInfo, String> {
        let _guard = self.restoring.lock().await;
        let existing = self.saved_sessions.lock().await.get(&profile.id).cloned();
        if let Some(id) = existing {
            if let Ok(session) = self.session(&id).await {
                if !session.client.is_closed() && !session.sql.is_closed() {
                    return Ok(session.info.clone());
                }
            }
            self.disconnect(&id).await?;
        }
        let info = self
            .connect(ConnectionInput {
                name: profile.name,
                host: profile.host,
                port: profile.port,
                database: profile.database,
                user: profile.user,
                password,
            })
            .await?;
        self.saved_sessions
            .lock()
            .await
            .insert(profile.id, info.id.clone());
        Ok(info)
    }
}
