// Kept for the shared settings UI and tests; Windows has no private MCP transport yet.
#[cfg(all(test, unix))]
mod environment_tests;
#[cfg_attr(windows, allow(dead_code))]
mod operations;
#[cfg(all(test, unix))]
mod operations_tests;
#[cfg_attr(windows, allow(dead_code))]
mod state;
#[cfg_attr(windows, allow(dead_code))]
mod types;
pub use operations::OperationView;
#[cfg_attr(windows, allow(dead_code))]
mod environment;
#[cfg(unix)]
pub use state::TOOLS;
pub use state::{valid_id, State};
pub use types::*;
#[cfg_attr(windows, allow(dead_code))]
mod native;
#[cfg(test)]
mod tests;
pub use native::{NativeBackend, NativeStore};
#[cfg(unix)]
mod bridge;
#[cfg(windows)]
#[path = "windows.rs"]
mod bridge;
#[cfg(unix)]
mod protocol;
pub use bridge::Runtime;
#[cfg(unix)]
pub use protocol::run_mode;
#[cfg(windows)]
pub fn run_mode() -> Option<i32> {
    (std::env::args().nth(1).as_deref() == Some("--mcp-stdio")).then(|| {
        eprintln!("El puente MCP todavía no está disponible en Windows.");
        2
    })
}
#[cfg(test)]
mod postgres_tests;
