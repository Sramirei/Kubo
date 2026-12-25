#[cfg(all(test, unix))]
mod environment_tests;
mod operations;
#[cfg(all(test, unix))]
mod operations_tests;
mod state;
mod types;
pub use operations::OperationView;
mod environment;
pub use state::{valid_id, State, TOOLS};
pub use types::*;
mod native;
#[cfg(test)]
mod tests;
pub use native::{NativeBackend, NativeStore};
#[cfg(unix)]
mod bridge;
// Windows uses a private named pipe instead of a Unix socket; same wire protocol.
#[cfg(windows)]
#[path = "windows.rs"]
mod bridge;
mod protocol;
pub use bridge::Runtime;
pub use protocol::run_mode;
#[cfg(test)]
mod postgres_tests;
