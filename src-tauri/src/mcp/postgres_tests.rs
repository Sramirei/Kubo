use super::*;
use crate::databases::{ConnectionInput, DatabaseState, QueryInput, TableRef};
use serde_json::{json, Value};
use std::sync::Arc;
struct DbBackend(Arc<DatabaseState>);
impl Backend for DbBackend {
    fn resolve<'a>(&'a self, s: &'a Selection) -> BackendFuture<'a, Binding> {
        Box::pin(async move {
            match s {
                Selection::Table {
                    connection_id,
                    schema,
                    table,
                } => Ok(Binding {
                    identity: self
                        .0
                        .agent_identity(
                            connection_id,
                            &TableRef {
                                schema: schema.clone(),
                                name: table.clone(),
                            },
                        )
                        .await?
                        .to_string(),
                    label: format!("{schema}.{table}"),
                    kind: "table".into(),
                }),
                _ => Err("unsupported".into()),
            }
        })
    }
    fn read<'a>(&'a self, r: &'a Resource, allowed: &'a [Resource]) -> BackendFuture<'a, Value> {
        Box::pin(async move {
            if let Selection::Table {
                connection_id,
                schema,
                table,
            } = &r.selection
            {
                let targets = allowed
                    .iter()
                    .filter(|a| a.selection.connection_id() == Some(connection_id.as_str()))
                    .map(|a| (a.identity.parse().unwrap(), a.view.id.clone()))
                    .collect::<Vec<_>>();
                self.0
                    .agent_schema(
                        connection_id,
                        &TableRef {
                            schema: schema.clone(),
                            name: table.clone(),
                        },
                        r.identity.parse().unwrap(),
                        &targets,
                    )
                    .await
            } else {
                Err("unsupported".into())
            }
        })
    }
    fn environment(&self) -> BackendFuture<'_, Value> {
        Box::pin(async { Err("denied".into()) })
    }
}
#[tokio::test]
#[ignore = "only scripts/test-postgres.mjs --mcp disposable cluster"]
async fn postgres_mcp_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let db = Arc::new(DatabaseState::default());
    let info = db
        .connect(ConnectionInput {
            name: "MCP disposable".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
            password: String::new(),
        })
        .await
        .unwrap();
    let query = |sql: &str| QueryInput {
        connection_id: info.id.clone(),
        operation_id: "mcp-qa".into(),
        sql: sql.into(),
        timeout_seconds: 10,
    };
    assert!(db.execute(query("CREATE TABLE mcp_private_parent (id int PRIMARY KEY); CREATE TABLE mcp_selected (id int PRIMARY KEY, parent_id int REFERENCES mcp_private_parent(id), label text DEFAULT 'PRIVATE_DEFAULT_SECRET'); CREATE INDEX mcp_expression ON mcp_selected ((label || 'PRIVATE_INDEX_SECRET'));" )).await.unwrap().error.is_none());
    let store = Arc::new(super::tests::MemoryStore::default());
    let state = State::new(store.clone());
    state.set_enabled(true).await.unwrap();
    let backend = DbBackend(db.clone());
    let selection = |table: &str| Selection::Table {
        connection_id: info.id.clone(),
        schema: "public".into(),
        table: table.into(),
    };
    let a = state
        .create(
            GrantInput {
                name: "a".into(),
                environment: false,
                proposals: true,
                selections: vec![selection("mcp_selected")],
            },
            &backend,
        )
        .await
        .unwrap();
    let token = store.get(&a.id).unwrap();
    let schema = state
        .call(
            &a.id,
            &token,
            "kubo_schema",
            json!({"resourceId":a.resources[0].id}),
            &backend,
        )
        .await
        .unwrap();
    assert!(!schema.to_string().contains("PRIVATE_"));
    assert!(!schema.to_string().contains("mcp_private_parent"));
    assert!(schema["relations"].as_array().unwrap().is_empty());
    assert_eq!(schema["columns"].as_array().unwrap().len(), 3);
    state.call(&a.id,&token,"kubo_propose_sql",json!({"resourceId":a.resources[0].id,"title":"Review only","sql":"DROP TABLE mcp_selected"}),&backend).await.unwrap();
    let result = db
        .execute(query("SELECT count(*) FROM mcp_selected"))
        .await
        .unwrap();
    assert!(result.error.is_none());
    assert_eq!(result.results[0].rows[0][0].as_deref(), Some("0"));
    let b = state
        .create(
            GrantInput {
                name: "b".into(),
                environment: false,
                proposals: false,
                selections: vec![selection("mcp_selected"), selection("mcp_private_parent")],
            },
            &backend,
        )
        .await
        .unwrap();
    let btoken = store.get(&b.id).unwrap();
    let value = state
        .call(
            &b.id,
            &btoken,
            "kubo_schema",
            json!({"resourceId":b.resources[0].id}),
            &backend,
        )
        .await
        .unwrap();
    assert_eq!(value["relations"][0]["targetResourceId"], b.resources[1].id);
    assert!(state
        .call(
            &a.id,
            &token,
            "kubo_schema",
            json!({"resourceId":b.resources[1].id}),
            &backend
        )
        .await
        .is_err());
    assert!(db.execute(query("ALTER TABLE mcp_selected RENAME TO mcp_old; CREATE TABLE mcp_selected (new_column int)")).await.unwrap().error.is_none());
    assert!(state
        .call(
            &a.id,
            &token,
            "kubo_schema",
            json!({"resourceId":a.resources[0].id}),
            &backend
        )
        .await
        .is_err());
    db.disconnect(&info.id).await.unwrap();
    assert!(db.agent_connections().await.is_empty());
    assert!(state
        .call(
            &b.id,
            &btoken,
            "kubo_schema",
            json!({"resourceId":b.resources[1].id}),
            &backend
        )
        .await
        .is_err());
    state.set_enabled(false).await.unwrap();
}

#[tokio::test]
#[ignore = "disposable PostgreSQL only; serial catalog-lock regression"]
async fn postgres_mcp_roundtrip_cancelled_metadata_keeps_gate() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port: u16 = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let user = std::env::var("KUBO_TEST_PG_USER").unwrap();
    let db = Arc::new(DatabaseState::default());
    let info = db
        .connect(ConnectionInput {
            name: "MCP cancellation".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user: user.clone(),
            password: String::new(),
        })
        .await
        .unwrap();
    let config = || {
        let mut c = tokio_postgres::Config::new();
        c.host("127.0.0.1")
            .port(port)
            .user(&user)
            .dbname("postgres");
        c
    };
    let (locker, driver) = config().connect(tokio_postgres::NoTls).await.unwrap();
    let locker_task = tokio::spawn(driver);
    let (observer, driver) = config().connect(tokio_postgres::NoTls).await.unwrap();
    let observer_task = tokio::spawn(driver);
    let watching=observer.prepare("SELECT count(*) FROM pg_stat_activity WHERE wait_event_type='Lock' AND query LIKE 'SELECT c.oid,c.relkind%'").await.unwrap();
    observer.query_one(&watching, &[]).await.unwrap();
    locker
        .batch_execute("BEGIN; LOCK TABLE pg_catalog.pg_class IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let task = tokio::spawn({
        let db = db.clone();
        let id = info.id.clone();
        async move {
            db.agent_identity(
                &id,
                &TableRef {
                    schema: "public".into(),
                    name: "mcp_selected".into(),
                },
            )
            .await
        }
    });
    let waiting = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let n: i64 = observer.query_one(&watching, &[]).await.unwrap().get(0);
            if n > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await;
    task.abort();
    let _ = task.await;
    let subsequent =
        tokio::time::timeout(std::time::Duration::from_millis(150), db.catalog(&info.id)).await;
    locker.batch_execute("ROLLBACK").await.unwrap();
    assert!(
        waiting.is_ok(),
        "native metadata query must actually be waiting on the disposable catalog lock"
    );
    assert!(
        matches!(subsequent,Ok(Err(ref error)) if error.contains("Espera")),
        "cancelled waiter must not release browse_gate while server query is still queued"
    );
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if db.catalog(&info.id).await.is_ok() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    db.disconnect(&info.id).await.unwrap();
    locker_task.abort();
    observer_task.abort();
}
