mod admin;
mod data;
mod dump;
mod profiles;
mod programs;
mod query;
#[cfg(test)]
mod tests;
mod transfer;
mod transfer_jobs;

pub use admin::{Account, Server, UserInfo, UserInput};
pub use data::{DdlInput, MutationInput, Page, ReadInput, Structure, TableRef};
pub use profiles::{forget_profile, profiles, Profile};
pub use query::{QueryInput, QueryOutcome};
pub use transfer_jobs::TransferStatus;

use mysql_async::{prelude::Queryable, Conn, Opts, OptsBuilder};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    future::Future,
    sync::Arc,
    time::Duration,
};
use tokio::sync::{watch, Mutex, Notify};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub password: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub version: String,
    pub product: &'static str,
}

#[derive(Serialize)]
pub struct DatabaseInfo {
    pub name: String,
    pub tables: Vec<TableInfo>,
}

#[derive(Serialize)]
pub struct TableInfo {
    pub name: String,
    pub kind: String,
    pub engine: Option<String>,
}

#[derive(Default)]
pub struct State {
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    next_id: std::sync::atomic::AtomicU64,
    connecting: Mutex<()>,
    profile_gate: Mutex<()>,
}

struct Session {
    info: ConnectionInfo,
    opts: Opts,
    queries: Mutex<Queries>,
    work: Mutex<()>,
    transfers: std::sync::Mutex<transfer_jobs::Jobs>,
    closed: std::sync::atomic::AtomicBool,
}

#[derive(Default)]
struct Queries {
    active: Option<ActiveQuery>,
    used_id: HashSet<String>,
}

struct ActiveQuery {
    id: String,
    cancel: Arc<Notify>,
    completed: watch::Receiver<Option<bool>>,
}

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);
const VISUAL_TIMEOUT: Duration = Duration::from_secs(15);
const BUSY: &str = "Espera a que termine la operación en esta conexión.";
const CLOSED: &str = "La conexión MySQL / MariaDB ya está cerrada.";
const SYSTEM_DATABASES: [&str; 4] = ["information_schema", "performance_schema", "sys", "mysql"];

fn loopback(host: &str) -> Result<&'static str, String> {
    let host = host.trim();
    if host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" {
        return Ok("127.0.0.1");
    }
    if host == "::1" {
        return Ok("::1");
    }
    Err("Usa localhost, 127.0.0.1 o ::1 para conectarte a un servidor local.".into())
}

fn identifier(name: &str) -> Result<String, String> {
    if name.trim().is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err("El identificador debe contener de 1 a 64 caracteres válidos.".into());
    }
    Ok(format!("`{}`", name.replace('`', "``")))
}

fn writable_database(name: &str) -> Result<String, String> {
    if SYSTEM_DATABASES
        .iter()
        .any(|item| name.eq_ignore_ascii_case(item))
    {
        return Err(
            "Las bases de sistema se pueden inspeccionar. Usa el editor SQL para administrarlas."
                .into(),
        );
    }
    identifier(name)
}

fn db_error(error: mysql_async::Error) -> String {
    let mysql_async::Error::Server(error) = error else {
        return "MySQL / MariaDB perdió la conexión o no completó el protocolo.".into();
    };
    let context = match error.code {
        1045 => "El servidor rechazó el usuario o la contraseña",
        1044 | 1142 | 1143 | 1227 => "El usuario no tiene permiso para esta operación",
        1049 => "La base de datos no existe",
        1050 | 1007 => "El objeto ya existe",
        1051 | 1146 => "La tabla ya no existe",
        1048 | 1364 => "Falta un valor obligatorio",
        1054 | 1136 => "La estructura cambió o la columna no existe",
        1062 => "Ya existe una fila con esa clave única",
        1064 => "El servidor rechazó la sintaxis SQL",
        1205 | 1213 => "Otra operación mantiene un bloqueo. Vuelve a intentarlo",
        1264 | 1265 | 1292 | 1366 | 1406 => {
            "El valor excede el tamaño o no corresponde al tipo de columna"
        }
        1451 | 1452 => "Una clave foránea impide la operación",
        1317 | 1969 | 3024 => "El servidor interrumpió la consulta",
        _ => "MySQL / MariaDB rechazó la operación",
    };
    format!("{context} ({}).", error.code)
}

async fn open(opts: Opts) -> Result<Conn, String> {
    tokio::time::timeout(CONNECTION_TIMEOUT, Conn::new(opts))
        .await
        .map_err(|_| {
            "La conexión superó 5 segundos. Comprueba el servidor y el puerto.".to_owned()
        })?
        .map_err(db_error)
}

async fn bounded<T>(work: impl Future<Output = Result<T, String>>) -> Result<T, String> {
    tokio::time::timeout(VISUAL_TIMEOUT, work)
        .await
        .map_err(|_| {
            "La operación superó 15 segundos. Actualiza antes de reintentar una escritura."
                .to_owned()
        })?
}

impl Session {
    async fn visual(&self) -> Result<Conn, String> {
        self.ensure_open()?;
        let mut conn = open(self.opts.clone()).await?;
        conn.query_drop("SET SESSION innodb_lock_wait_timeout = 5, SESSION lock_wait_timeout = 5,
                         SESSION sql_mode = 'STRICT_ALL_TABLES,NO_ENGINE_SUBSTITUTION,NO_AUTO_VALUE_ON_ZERO', SESSION time_zone = '+00:00'")
            .await.map_err(db_error)?;
        Ok(conn)
    }

    fn ensure_open(&self) -> Result<(), String> {
        if self.closed.load(std::sync::atomic::Ordering::Acquire) {
            return Err(CLOSED.into());
        }
        Ok(())
    }
}

impl State {
    async fn session(&self, id: &str) -> Result<Arc<Session>, String> {
        self.sessions
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| CLOSED.to_owned())
    }

    pub async fn connect(&self, input: ConnectionInput) -> Result<ConnectionInfo, String> {
        let host = loopback(&input.host)?;
        if input.port == 0
            || input.name.trim().is_empty()
            || input.name.len() > 100
            || input.user.trim().is_empty()
            || input.user.len() > 256
            || input.user.contains('\0')
            || input.password.len() > 4096
            || input.password.contains('\0')
        {
            return Err("Revisa el nombre de conexión, usuario, contraseña y puerto.".into());
        }
        let database = input.database.trim();
        if !database.is_empty() {
            identifier(database)?;
        }
        let _connecting = self.connecting.lock().await;
        if self.sessions.lock().await.len() >= 5 {
            return Err("Desconecta una sesión antes de abrir otra (máximo cinco).".into());
        }
        let opts: Opts = OptsBuilder::default()
            .ip_or_hostname(host)
            .tcp_port(input.port)
            .prefer_socket(false)
            .user(Some(input.user.as_str()))
            .pass(Some(input.password.as_str()))
            .db_name((!database.is_empty()).then_some(database))
            .into();
        let mut conn = open(opts.clone()).await?;
        let version = bounded(async {
            conn.query_first::<String, _>("SELECT VERSION()")
                .await
                .map_err(db_error)?
                .ok_or_else(|| "El servidor no informó su versión.".to_owned())
        })
        .await?;
        let product = if version.to_ascii_lowercase().contains("mariadb") {
            "MariaDB"
        } else {
            "MySQL"
        };
        let id = format!(
            "mysql-{}",
            self.next_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let info = ConnectionInfo {
            id: id.clone(),
            name: input.name.trim().into(),
            host: host.into(),
            port: input.port,
            database: database.into(),
            user: input.user,
            version,
            product,
        };
        self.sessions.lock().await.insert(
            id,
            Arc::new(Session {
                info: info.clone(),
                opts: OptsBuilder::from_opts(opts).db_name(None::<String>).into(),
                queries: Mutex::new(Queries::default()),
                work: Mutex::new(()),
                transfers: std::sync::Mutex::default(),
                closed: std::sync::atomic::AtomicBool::new(false),
            }),
        );
        Ok(info)
    }

    pub async fn disconnect(&self, id: &str) -> Result<(), String> {
        let Ok(session) = self.session(id).await else {
            return Ok(());
        };
        let running = {
            let jobs = session.transfer_jobs();
            session
                .closed
                .store(true, std::sync::atomic::Ordering::Release);
            jobs.running()
        };
        if let Some(job) = running {
            job.cancel_and_wait().await?;
        }
        let _work = tokio::time::timeout(Duration::from_secs(2), session.work.lock())
            .await
            .map_err(|_| BUSY.to_owned())?;
        let completion = {
            let queries = session.queries.lock().await;
            queries.active.as_ref().map(|query| {
                query.cancel.notify_one();
                query.completed.clone()
            })
        };
        if let Some(mut completion) = completion {
            let closed = tokio::time::timeout(
                Duration::from_secs(12),
                completion.wait_for(Option::is_some),
            )
            .await
            .ok()
            .and_then(Result::ok)
            .is_some_and(|result| *result == Some(true));
            if !closed {
                return Err(
                    "La desconexión no confirmó que el servidor detuviera la ejecución SQL.".into(),
                );
            }
        }
        self.sessions.lock().await.remove(id);
        Ok(())
    }

    pub async fn catalog(&self, id: &str) -> Result<Vec<DatabaseInfo>, String> {
        let session = self.session(id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            data::catalog(&mut conn).await
        })
        .await
    }

    pub async fn describe(&self, id: &str, table: TableRef) -> Result<Structure, String> {
        let session = self.session(id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            data::describe(&mut conn, &table).await
        })
        .await
    }

    pub async fn read(&self, input: ReadInput) -> Result<Page, String> {
        let session = self.session(&input.connection_id).await?;
        bounded(async {
            let mut conn = session.visual().await?;
            data::read(&mut conn, input).await
        })
        .await
    }

    pub async fn mutate(&self, input: MutationInput) -> Result<u64, String> {
        let session = self.session(&input.connection_id).await?;
        let _work = session.work.try_lock().map_err(|_| BUSY.to_owned())?;
        bounded(async {
            let mut conn = session.visual().await?;
            data::mutate(&mut conn, input).await
        })
        .await
    }

    pub async fn ddl(&self, input: DdlInput) -> Result<(), String> {
        let session = self.session(&input.connection_id).await?;
        let _work = session.work.try_lock().map_err(|_| BUSY.to_owned())?;
        bounded(async {
            let mut conn = session.visual().await?;
            data::ddl(&mut conn, input).await
        })
        .await
    }
}
