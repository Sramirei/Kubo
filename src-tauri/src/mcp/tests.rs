use super::*;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
#[derive(Default)]
pub(super) struct MemoryStore(Mutex<HashMap<String, String>>);
impl SecretStore for MemoryStore {
    fn set(&self, id: &str, token: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(id.into(), token.into());
        Ok(())
    }
    fn get(&self, id: &str) -> Result<String, String> {
        self.0
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or("missing".into())
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}
pub(super) struct FakeBackend;
impl Backend for FakeBackend {
    fn resolve<'a>(&'a self, selection: &'a Selection) -> BackendFuture<'a, Binding> {
        Box::pin(async move {
            Ok(Binding {
                identity: format!("{selection:?}"),
                label: "selected".into(),
                kind: "table".into(),
            })
        })
    }
    fn read<'a>(
        &'a self,
        _resource: &'a Resource,
        _allowed: &'a [Resource],
    ) -> BackendFuture<'a, serde_json::Value> {
        Box::pin(async { Ok(json!({"columns":[{"name":"id","dataType":"integer"}]})) })
    }
    fn environment(&self) -> BackendFuture<'_, serde_json::Value> {
        Box::pin(async { Ok(json!({"services":[]})) })
    }
}
pub(super) fn grant() -> GrantInput {
    GrantInput {
        name: "QA".into(),
        environment: false,
        proposals: true,
        selections: vec![Selection::Table {
            connection_id: "disposable".into(),
            schema: "public".into(),
            table: "qa".into(),
        }],
    }
}
#[tokio::test]
async fn permission_is_checked_and_sql_is_only_a_proposal() {
    let store = Arc::new(MemoryStore::default());
    let state = State::new(store.clone());
    state.set_enabled(true).await.unwrap();
    let a = state.create(grant(), &FakeBackend).await.unwrap();
    let b = state.create(grant(), &FakeBackend).await.unwrap();
    let token = store.get(&a.id).unwrap();
    let other = store.get(&b.id).unwrap();
    assert!(state
        .call(&a.id, "bad", "kubo_resources", json!({}), &FakeBackend)
        .await
        .is_err());
    assert!(state
        .call(&a.id, &token, "kubo_environment", json!({}), &FakeBackend)
        .await
        .is_err());
    assert!(state
        .call(
            &b.id,
            &other,
            "kubo_schema",
            json!({"resourceId":a.resources[0].id}),
            &FakeBackend
        )
        .await
        .is_err());
    let proposal = state
        .call(
            &a.id,
            &token,
            "kubo_propose_sql",
            json!({"resourceId":a.resources[0].id,"title":"review","sql":"DROP TABLE public.qa"}),
            &FakeBackend,
        )
        .await
        .unwrap();
    assert_eq!(proposal["status"], "pending");
    assert_eq!(state.snapshot().proposals.len(), 1);
    assert!(state
        .call(
            &b.id,
            &other,
            "kubo_proposal_status",
            json!({"proposalId":proposal["id"]}),
            &FakeBackend
        )
        .await
        .is_err());
    state.revoke(&a.id).await.unwrap();
    assert!(state.snapshot().proposals.is_empty());
    assert!(state
        .call(&a.id, &token, "kubo_resources", json!({}), &FakeBackend)
        .await
        .is_err());
}
#[tokio::test]
async fn unknown_fields_limits_and_disabled_runtime_fail_closed() {
    let store = Arc::new(MemoryStore::default());
    let state = State::new(store.clone());
    assert!(state.create(grant(), &FakeBackend).await.is_err());
    state.set_enabled(true).await.unwrap();
    let a = state.create(grant(), &FakeBackend).await.unwrap();
    let token = store.get(&a.id).unwrap();
    assert!(state
        .call(
            &a.id,
            &token,
            "kubo_resources",
            json!({"extra":true}),
            &FakeBackend
        )
        .await
        .is_err());
    for i in 0..20 {
        state
            .call(
                &a.id,
                &token,
                "kubo_propose_sql",
                json!({"resourceId":a.resources[0].id,"title":format!("p{i}"),"sql":"SELECT 1"}),
                &FakeBackend,
            )
            .await
            .unwrap();
    }
    assert!(state
        .call(
            &a.id,
            &token,
            "kubo_propose_sql",
            json!({"resourceId":a.resources[0].id,"title":"over","sql":"SELECT 1"}),
            &FakeBackend
        )
        .await
        .is_err());
    state.set_enabled(false).await.unwrap();
    assert!(state.snapshot().clients.is_empty());
    assert!(store.get(&a.id).is_err());
}
struct WaitingBackend {
    entered: tokio::sync::Semaphore,
    released: tokio::sync::Semaphore,
    wait_resolve: bool,
}
impl Backend for WaitingBackend {
    fn resolve<'a>(&'a self, s: &'a Selection) -> BackendFuture<'a, Binding> {
        Box::pin(async move {
            if self.wait_resolve {
                self.entered.add_permits(1);
                self.released.acquire().await.unwrap().forget();
            }
            FakeBackend.resolve(s).await
        })
    }
    fn read<'a>(
        &'a self,
        r: &'a Resource,
        allowed: &'a [Resource],
    ) -> BackendFuture<'a, serde_json::Value> {
        Box::pin(async move {
            self.entered.add_permits(1);
            self.released.acquire().await.unwrap().forget();
            FakeBackend.read(r, allowed).await
        })
    }
    fn environment(&self) -> BackendFuture<'_, serde_json::Value> {
        FakeBackend.environment()
    }
}
#[tokio::test]
async fn revocation_during_read_does_not_deliver_data() {
    let store = Arc::new(MemoryStore::default());
    let state = Arc::new(State::new(store.clone()));
    state.set_enabled(true).await.unwrap();
    let c = state.create(grant(), &FakeBackend).await.unwrap();
    let token = store.get(&c.id).unwrap();
    let backend = Arc::new(WaitingBackend {
        entered: tokio::sync::Semaphore::new(0),
        released: tokio::sync::Semaphore::new(0),
        wait_resolve: false,
    });
    let task = tokio::spawn({
        let state = state.clone();
        let backend = backend.clone();
        let id = c.id.clone();
        let r = c.resources[0].id.clone();
        async move {
            state
                .call(
                    &id,
                    &token,
                    "kubo_schema",
                    json!({"resourceId":r}),
                    backend.as_ref(),
                )
                .await
        }
    });
    backend.entered.acquire().await.unwrap().forget();
    state.revoke(&c.id).await.unwrap();
    backend.released.add_permits(1);
    assert!(task.await.unwrap().is_err());
}
#[tokio::test]
async fn creation_started_before_disable_cannot_reappear_after_enable() {
    let store = Arc::new(MemoryStore::default());
    let state = Arc::new(State::new(store));
    state.set_enabled(true).await.unwrap();
    let backend = Arc::new(WaitingBackend {
        entered: tokio::sync::Semaphore::new(0),
        released: tokio::sync::Semaphore::new(0),
        wait_resolve: true,
    });
    let task = tokio::spawn({
        let state = state.clone();
        let backend = backend.clone();
        async move { state.create(grant(), backend.as_ref()).await }
    });
    backend.entered.acquire().await.unwrap().forget();
    state.set_enabled(false).await.unwrap();
    state.set_enabled(true).await.unwrap();
    backend.released.add_permits(1);
    assert!(task.await.unwrap().is_err());
    assert!(state.snapshot().clients.is_empty());
}
#[tokio::test]
async fn expired_proposals_are_not_opened_and_activity_is_bounded() {
    let store = Arc::new(MemoryStore::default());
    let state = State::new(store.clone());
    state.set_enabled(true).await.unwrap();
    let c = state.create(grant(), &FakeBackend).await.unwrap();
    let token = store.get(&c.id).unwrap();
    for _ in 0..205 {
        state
            .call(&c.id, &token, "kubo_status", json!({}), &FakeBackend)
            .await
            .unwrap();
    }
    assert_eq!(state.snapshot().activity.len(), 200);
    assert!(state
        .call(
            &c.id,
            &token,
            "kubo_propose_sql",
            json!({"resourceId":c.resources[0].id,"title":"invalid","sql":"x".repeat(32769)}),
            &FakeBackend
        )
        .await
        .is_err());
}
struct GoneBackend;
impl Backend for GoneBackend {
    fn resolve<'a>(&'a self, _: &'a Selection) -> BackendFuture<'a, Binding> {
        Box::pin(async { Err("closed".into()) })
    }
    fn read<'a>(
        &'a self,
        _: &'a Resource,
        _: &'a [Resource],
    ) -> BackendFuture<'a, serde_json::Value> {
        Box::pin(async { Err("closed".into()) })
    }
    fn environment(&self) -> BackendFuture<'_, serde_json::Value> {
        Box::pin(async { Err("closed".into()) })
    }
}
#[tokio::test]
async fn stale_proposal_can_be_discarded_without_reopening_its_resource() {
    let store = Arc::new(MemoryStore::default());
    let state = State::new(store.clone());
    state.set_enabled(true).await.unwrap();
    let c = state.create(grant(), &FakeBackend).await.unwrap();
    let token = store.get(&c.id).unwrap();
    let p = state
        .call(
            &c.id,
            &token,
            "kubo_propose_sql",
            json!({"resourceId":c.resources[0].id,"title":"review","sql":"SELECT 1"}),
            &FakeBackend,
        )
        .await
        .unwrap();
    let id = p["id"].as_str().unwrap();
    assert!(state.proposal(id, true, &GoneBackend).await.is_err());
    assert!(state.proposal(id, false, &GoneBackend).await.is_ok());
}
#[test]
#[ignore = "explicit temporary native MCP keychain check"]
fn mcp_native_store_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_KEYCHAIN").as_deref(), Ok("1"));
    let id = super::state::random_hex(16).unwrap();
    let token = super::state::random_hex(32).unwrap();
    let result = NativeStore
        .set(&id, &token)
        .and_then(|()| NativeStore.get(&id));
    let removed = NativeStore.delete(&id);
    assert!(
        result.is_ok_and(|value| value == token),
        "Native MCP credential roundtrip failed"
    );
    assert!(removed.is_ok(), "Native MCP credential cleanup failed");
}

#[tokio::test]
#[ignore = "explicit native executable + temporary MCP keychain entry; no provider accounts"]
async fn mcp_native_executable_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_KEYCHAIN").as_deref(), Ok("1"));
    let binary =
        std::env::var("KUBO_TEST_MCP_BINARY").expect("set the absolute compiled Kubo path");
    assert!(std::path::Path::new(&binary).is_absolute());
    let runtime = Runtime::new();
    runtime.enabled(true, Arc::new(FakeBackend)).await.unwrap();
    let result = async {
        let client = runtime
            .state
            .create(
                GrantInput {
                    name: "Temporary native MCP acceptance".into(),
                    environment: true,
                    proposals: false,
                    selections: vec![],
                },
                &FakeBackend,
            )
            .await?;
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("scripts/test-mcp.mjs");
        for modern in [false, true] {
            let binary = binary.clone();
            let script = script.clone();
            let id = client.id.clone();
            let output = tokio::task::spawn_blocking(move || {
                let mut command = std::process::Command::new("node");
                command.env("KUBO_MCP_TRACE", "1");
                command
                    .arg(script)
                    .args(["--client", &id, "--binary", &binary]);
                if modern {
                    command.arg("--modern");
                }
                command.output()
            })
            .await
            .map_err(|_| "smoke worker failed")?
            .map_err(|_| "could not launch independent client")?;
            if !output.status.success() {
                return Err(format!(
                    "Independent MCP client failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            let report: serde_json::Value =
                serde_json::from_slice(&output.stdout).map_err(|_| "invalid smoke output")?;
            if report["connected"] != true
                || report["arbitraryResourceDenied"] != true
                || report["environmentOperationsDenied"] != true
                || report["toolCount"] != 12
            {
                return Err("native smoke did not confirm connection and authorization".into());
            }
        }
        Ok::<_, String>(())
    }
    .await;
    let cleanup = runtime.enabled(false, Arc::new(FakeBackend)).await;
    assert!(cleanup.is_ok(), "temporary MCP credential cleanup failed");
    assert!(result.is_ok(), "{}", result.err().unwrap_or_default());
}
