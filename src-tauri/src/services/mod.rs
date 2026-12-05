//! Owned local instances. Never adopt an external PID, data directory or listener.
mod manager;
pub(crate) mod mysql;
mod providers;
pub(crate) mod storage;
mod supervisor;
#[cfg(all(test, unix))]
mod tests;
pub use manager::Manager;
#[cfg(all(test, unix))]
pub use providers::providers;
pub use providers::Provider;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use storage::*;

pub(crate) fn run_mode() -> Option<i32> {
    (std::env::args().nth(1).as_deref() == Some(supervisor::MODE)).then(|| {
        if cfg!(windows) {
            1
        } else {
            supervisor::run()
        }
    })
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub id: String,
    pub name: String,
    pub provider_id: String,
    pub kind: Kind,
    pub port: u16,
    pub user: String,
    pub major: String,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Postgres,
    Apache,
    Mysql,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub name: String,
    pub provider_id: String,
    pub port: u16,
    #[serde(default)]
    pub password: String,
}
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Start,
    Stop,
    Restart,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub config: Config,
    pub state: String,
    pub healthy: bool,
    pub error: Option<String>,
    pub url: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub id: String,
    pub error: Option<String>,
}
fn error(_: impl std::fmt::Display) -> String {
    "No se pudo acceder a los archivos privados del servicio.".into()
}
fn valid_id(id: &str) -> Result<(), String> {
    if id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        Ok(())
    } else {
        Err("Identificador de servicio inválido.".into())
    }
}
fn folder(root: &Path, id: &str) -> Result<PathBuf, String> {
    valid_id(id)?;
    let path = root.join(id);
    private_existing(&path)?;
    if read(&path.join("owner"))? != b"kubo-service-v1" {
        return Err("Marcador de propiedad inválido.".into());
    }
    Ok(path)
}
fn validate(config: &Config) -> Result<(), String> {
    valid_id(&config.id)?;
    if config.name.trim().is_empty()
        || config.name.len() > 80
        || config.name.chars().any(char::is_control)
        || config.port < 1024
        || config.port == 5432
    {
        return Err("Usa un nombre válido y un puerto entre 1024 y 65535 distinto de 5432.".into());
    }
    Ok(())
}
