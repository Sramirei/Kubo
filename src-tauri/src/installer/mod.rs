mod archive;
pub(crate) mod catalog;
mod download;
mod jobs;
pub use jobs::{Controller, InstallInput, Snapshot};
pub(crate) mod store;
#[cfg(all(test, unix))]
mod tests;
use crate::services::storage::{directory, lease, private_existing, read, regular, write};
pub use catalog::{Package, Role};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
pub use store::Store;
fn io_error(_: impl std::fmt::Display) -> String {
    "No se pudo acceder a los archivos privados de la instalación.".into()
}
