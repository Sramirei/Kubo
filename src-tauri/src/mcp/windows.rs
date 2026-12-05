//! Fail closed until a Windows private IPC transport has its own acceptance.
use super::*;
use std::sync::Arc;

pub struct Runtime {
    pub state: Arc<State>,
}
impl Runtime {
    pub fn new() -> Self {
        Self {
            state: Arc::new(State::new(Arc::new(NativeStore))),
        }
    }
    pub async fn enabled(&self, enabled: bool, _backend: Arc<dyn Backend>) -> Result<(), String> {
        if enabled {
            return Err("El puente MCP todavía no está disponible en Windows.".into());
        }
        self.state.set_enabled(false).await
    }
    pub fn shutdown(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn windows_mcp_cannot_enable_or_create_credentials() {
        let runtime = Runtime::new();
        assert!(runtime
            .enabled(true, Arc::new(super::super::tests::FakeBackend))
            .await
            .is_err());
        assert!(!runtime.state.snapshot().enabled);
        assert!(runtime.state.snapshot().clients.is_empty());
        runtime
            .enabled(false, Arc::new(super::super::tests::FakeBackend))
            .await
            .unwrap();
    }
}
