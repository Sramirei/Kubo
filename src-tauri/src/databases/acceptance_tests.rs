//! Real native acceptance. Only the disposable harness may supply this endpoint.
use super::*;

async fn fixture() -> (DatabaseState, String) {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let state = DatabaseState::default();
    let info = state
        .connect(ConnectionInput {
            name: "Acceptance".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
            password: "kubo_acceptance_secret".into(),
        })
        .await
        .unwrap();
    (state, info.id)
}
fn query(id: &str, sql: &str) -> QueryInput {
    QueryInput {
        connection_id: id.into(),
        operation_id: "acceptance".into(),
        sql: sql.into(),
        timeout_seconds: 10,
    }
}
fn read(id: &str, name: &str) -> ReadInput {
    ReadInput {
        connection_id: id.into(),
        table: TableRef {
            schema: "public".into(),
            name: name.into(),
        },
        offset: 0,
        sort: None,
        descending: false,
        filter: String::new(),
    }
}
#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_05_sort_and_literal_filter() {
    let (state, id) = fixture().await;
    assert!(state.execute(query(&id,"CREATE TABLE acceptance_sort (id int PRIMARY KEY, label text, payload json); INSERT INTO acceptance_sort VALUES (1,'100%','2'),(2,'a_b','1'),(3,'ordinary','3'),(4,'back\\slash','4')")).await.unwrap().error.is_none());
    let mut input = read(&id, "acceptance_sort");
    input.sort = Some("payload".into());
    let page = state.read(input).await.unwrap();
    assert_eq!(page.rows[0].cells[0].value.as_deref(), Some("2"));
    for (filter, expected) in [("%", "1"), ("_", "2"), ("\\", "4")] {
        let mut input = read(&id, "acceptance_sort");
        input.filter = filter.into();
        let page = state.read(input).await.unwrap();
        assert_eq!(page.rows.len(), 1, "literal {filter}");
        assert_eq!(page.rows[0].cells[0].value.as_deref(), Some(expected));
    }
    state.disconnect(&id).await.unwrap();
}
#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_06_view_column_named_t() {
    let (state, id) = fixture().await;
    assert!(state
        .execute(query(
            &id,
            "CREATE VIEW acceptance_view AS SELECT 'hello'::text AS t, 7 AS n"
        ))
        .await
        .unwrap()
        .error
        .is_none());
    let page = state.read(read(&id, "acceptance_view")).await.unwrap();
    assert_eq!(page.rows[0].cells[0].value.as_deref(), Some("hello"));
    assert!(!page.editable);
    state.disconnect(&id).await.unwrap();
}
#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_10_server_error_and_multiple_results() {
    let (state, id) = fixture().await;
    let result = state
        .execute(query(&id, "SELECT 10 AS first; SELECT 20 AS second"))
        .await
        .unwrap();
    assert!(result.error.is_none());
    assert_eq!(result.results.len(), 2);
    assert_eq!(result.results[1].rows[0][0].as_deref(), Some("20"));
    let error = state
        .execute(query(&id, "SELECT FROM"))
        .await
        .unwrap()
        .error
        .unwrap();
    assert!(error.contains("42601"));
    assert!(error.contains("syntax error"), "{error}");
    assert!(error.contains("12"), "server position: {error}");
    let error = state
        .execute(query(&id, "SELECT kubo_acceptance_secret"))
        .await
        .unwrap()
        .error
        .unwrap();
    assert!(!error.contains("kubo_acceptance_secret"));
    assert!(error.contains("contenido omitido"));
    let error = state
        .execute(query(
            &id,
            "DO $$ BEGIN RAISE EXCEPTION 'private_value'; END $$",
        ))
        .await
        .unwrap()
        .error
        .unwrap();
    assert!(!error.contains("private_value"));
    state.disconnect(&id).await.unwrap();
}
#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_11_failed_script_does_not_report_rolled_back_writes() {
    let (state, id) = fixture().await;
    assert!(state
        .execute(query(
            &id,
            "CREATE TABLE acceptance_rollback (id int PRIMARY KEY)"
        ))
        .await
        .unwrap()
        .error
        .is_none());
    let result = state
        .execute(query(
            &id,
            "INSERT INTO acceptance_rollback VALUES (1); SELECT 1/0",
        ))
        .await
        .unwrap();
    assert!(result.error.is_some());
    assert!(state
        .read(read(&id, "acceptance_rollback"))
        .await
        .unwrap()
        .rows
        .is_empty());
    assert!(result.results.iter().all(|r| r.affected_rows.is_none()));
    let committed = state
        .execute(query(
            &id,
            "BEGIN; INSERT INTO acceptance_rollback VALUES (2); COMMIT; SELECT 1/0",
        ))
        .await
        .unwrap();
    assert!(committed.error.is_some());
    assert!(committed.results.iter().all(|r| r.affected_rows.is_none()));
    assert_eq!(
        state
            .read(read(&id, "acceptance_rollback"))
            .await
            .unwrap()
            .rows
            .len(),
        1
    );
    let open = state
        .execute(query(
            &id,
            "BEGIN; INSERT INTO acceptance_rollback VALUES (3); SELECT 1/0",
        ))
        .await
        .unwrap();
    assert!(open.error.is_some());
    assert!(open.transaction_open);
    assert!(open.results.iter().all(|r| r.affected_rows.is_none()));
    assert!(state
        .execute(query(&id, "ROLLBACK"))
        .await
        .unwrap()
        .error
        .is_none());
    assert_eq!(
        state
            .read(read(&id, "acceptance_rollback"))
            .await
            .unwrap()
            .rows
            .len(),
        1
    );
    state.disconnect(&id).await.unwrap();
}
#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_15_restart_guides_reconnect() {
    let (state, id) = fixture().await;
    // The harness exposes only its newly created datadir and pg_ctl, never a PID/port kill.
    let ctl = std::env::var("KUBO_TEST_PG_CTL").unwrap();
    let data = std::env::var("KUBO_TEST_PG_DATA").unwrap();
    assert!(std::path::Path::new(&data)
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("kubo-pg-test-"));
    assert!(std::process::Command::new(ctl)
        .args(["-D", &data, "-m", "fast", "-w", "restart"])
        .status()
        .unwrap()
        .success());
    let error = state
        .catalog(&id)
        .await
        .err()
        .expect("dead session must fail");
    assert!(error.contains("vuelve a conectar"), "{error}");
    state.disconnect(&id).await.unwrap();
    let (fresh, new_id) = fixture().await;
    fresh.catalog(&new_id).await.unwrap();
    fresh.disconnect(&new_id).await.unwrap();
}

#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_10_cancellation_stops_server_work() {
    let (state, id) = fixture().await;
    let session = state.session(&id).await.unwrap();
    let started = std::time::Instant::now();
    let execution = state.execute(query(&id, "SELECT pg_sleep(8)"));
    let cancellation = async {
        tokio::time::timeout(Duration::from_secs(3),async {
            loop {
                let row=session.client.query_one("SELECT state='active' AND wait_event='PgSleep' FROM pg_stat_activity WHERE pid=$1",&[&session.sql_pid]).await.unwrap();
                if row.get::<_,Option<bool>>(0)==Some(true) {break;}
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.expect("server must actually be executing pg_sleep before cancelling");
        state.cancel(&id, "stale-operation").await.unwrap();
        state.cancel(&id, "acceptance").await.unwrap();
    };
    let (outcome, ()) = tokio::join!(execution, cancellation);
    assert!(outcome.unwrap().error.unwrap().contains("57014"));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(state
        .execute(query(&id, "SELECT 42"))
        .await
        .unwrap()
        .error
        .is_none());
    let active: i64=session.client.query_one("SELECT count(*) FROM pg_stat_activity WHERE pid=$1 AND state='active' AND wait_event='PgSleep'",&[&session.sql_pid]).await.unwrap().get(0);
    assert_eq!(active, 0);
    state.disconnect(&id).await.unwrap();
}

#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_05_preserves_native_domain_order() {
    let (state, id) = fixture().await;
    assert!(state.execute(query(&id,"CREATE DOMAIN acceptance_number AS numeric; CREATE TABLE acceptance_domain (n acceptance_number); INSERT INTO acceptance_domain VALUES (10),(2)")).await.unwrap().error.is_none());
    let mut input = read(&id, "acceptance_domain");
    input.sort = Some("n".into());
    let page = state.read(input).await.unwrap();
    assert_eq!(page.rows[0].cells[0].value.as_deref(), Some("2"));
    state.disconnect(&id).await.unwrap();
}

#[tokio::test]
#[ignore = "disposable PostgreSQL only"]
async fn postgres_acceptance_05_nested_json_order() {
    let (state, id) = fixture().await;
    assert!(state.execute(query(&id,"CREATE TABLE acceptance_array (id int PRIMARY KEY, payload json[]); INSERT INTO acceptance_array VALUES (1,ARRAY['2'::json]),(2,ARRAY['1'::json])")).await.unwrap().error.is_none());
    let mut input = read(&id, "acceptance_array");
    input.sort = Some("payload".into());
    assert_eq!(
        state.read(input).await.unwrap().rows[0].cells[0]
            .value
            .as_deref(),
        Some("2")
    );
    let mut input = read(&id, "acceptance_array");
    input.sort = Some("payload".into());
    input.descending = true;
    assert_eq!(
        state.read(input).await.unwrap().rows[0].cells[0]
            .value
            .as_deref(),
        Some("1")
    );
    state.disconnect(&id).await.unwrap();
}
