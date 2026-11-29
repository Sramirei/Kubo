use super::*;

#[test]
fn validates_loopback_without_accepting_connection_strings() {
    assert_eq!(validate_host("localhost").unwrap(), "127.0.0.1");
    assert!(validate_host("example.com").is_err());
    assert!(validate_host("127.0.0.1 host=example.com").is_err());
}

#[test]
fn quotes_identifiers_instead_of_treating_them_as_sql() {
    assert_eq!(quote_ident("una\"tabla"), "\"una\"\"tabla\"");
    assert_eq!(quote_ident("público"), "\"público\"");
}

#[tokio::test]
#[ignore = "requires a private disposable PostgreSQL cluster; see scripts/test-postgres.mjs"]
async fn postgres_workspace_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port: u16 = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432, "Never test against the default personal server");
    let state = DatabaseState::default();
    let info = state
        .connect(ConnectionInput {
            name: "Integration".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
            password: String::new(),
        })
        .await
        .unwrap();
    let id = info.id;
    let schema = format!("kubo_test_{}", std::process::id());
    let query_sequence = AtomicU64::new(1);
    let run = |sql: String| QueryInput {
        operation_id: query_sequence.fetch_add(1, Ordering::Relaxed).to_string(),
        connection_id: id.clone(),
        sql,
        timeout_seconds: 5,
    };
    let setup=format!("CREATE SCHEMA {schema}; CREATE TABLE {schema}.\"una\"\"tabla\" (id bigserial PRIMARY KEY, nombre text NOT NULL, cantidad numeric(30,2), meta jsonb); CREATE TABLE {schema}.sin_clave (nombre text);");
    assert!(state.execute(run(setup)).await.unwrap().error.is_none());
    let table = TableRef {
        schema: schema.clone(),
        name: "una\"tabla".into(),
    };
    let catalog = state.catalog(&id).await.unwrap();
    assert!(catalog.iter().any(|t| t.name == table.name));
    let cols = state.describe(&id, table.clone()).await.unwrap();
    assert!(cols[0].primary_key);
    let input = || ReadInput {
        connection_id: id.clone(),
        table: table.clone(),
        offset: 0,
        sort: None,
        descending: false,
        filter: String::new(),
    };
    let values = [
        ("nombre".into(), Some("Lucía ' ; DROP TABLE nunca".into())),
        ("cantidad".into(), Some("99999999999999999999.99".into())),
        ("meta".into(), None),
    ]
    .into_iter()
    .collect();
    state
        .mutate(MutationInput {
            connection_id: id.clone(),
            table: table.clone(),
            action: MutationAction::Insert,
            values,
            identity: None,
        })
        .await
        .unwrap();
    let page = state.read(input()).await.unwrap();
    assert_eq!(page.rows.len(), 1);
    assert_eq!(
        page.rows[0].cells[2].value.as_deref(),
        Some("99999999999999999999.99")
    );
    assert!(page.rows[0].cells[3].value.is_none());
    let old = page.rows[0].identity.clone();
    let changed = [("nombre".into(), Some("Actualizado".into()))]
        .into_iter()
        .collect();
    state
        .mutate(MutationInput {
            connection_id: id.clone(),
            table: table.clone(),
            action: MutationAction::Update,
            values: changed,
            identity: old.clone(),
        })
        .await
        .unwrap();
    let conflict = state
        .mutate(MutationInput {
            connection_id: id.clone(),
            table: table.clone(),
            action: MutationAction::Delete,
            values: Default::default(),
            identity: old,
        })
        .await;
    assert!(conflict.unwrap_err().contains("cambió"));
    let partition_sql=format!("CREATE TABLE {schema}.particiones (parte integer, id integer, nombre text, PRIMARY KEY(parte,id)) PARTITION BY LIST(parte); CREATE TABLE {schema}.parte_a PARTITION OF {schema}.particiones FOR VALUES IN (1); CREATE TABLE {schema}.parte_b PARTITION OF {schema}.particiones FOR VALUES IN (2); INSERT INTO {schema}.particiones SELECT p,g,'igual' FROM generate_series(1,2) p CROSS JOIN generate_series(60,1,-1) g;");
    assert!(state
        .execute(run(partition_sql))
        .await
        .unwrap()
        .error
        .is_none());
    let partition_input = || ReadInput {
        connection_id: id.clone(),
        table: TableRef {
            schema: schema.clone(),
            name: "particiones".into(),
        },
        offset: 0,
        sort: Some("nombre".into()),
        descending: false,
        filter: String::new(),
    };
    let partition_page = state.read(partition_input()).await.unwrap();
    assert_eq!(
        partition_page.rows[0].cells[1].value.as_deref(),
        Some("1"),
        "Ordering ties uses the entire primary key, not heap order"
    );
    let partition_next = state
        .read(ReadInput {
            offset: 100,
            ..partition_input()
        })
        .await
        .unwrap();
    let identities = partition_page
        .rows
        .iter()
        .chain(partition_next.rows.iter())
        .map(|r| {
            let i = r.identity.as_ref().unwrap();
            format!("{}:{}", i.tableoid, i.ctid)
        })
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(
        identities.len(),
        120,
        "Pages do not repeat physical rows from different partitions"
    );
    let no_pk = state
        .mutate(MutationInput {
            connection_id: id.clone(),
            table: TableRef {
                schema: schema.clone(),
                name: "sin_clave".into(),
            },
            action: MutationAction::Delete,
            values: Default::default(),
            identity: None,
        })
        .await;
    assert!(no_pk.unwrap_err().contains("clave primaria"));
    let cancellation_input = run("SELECT pg_sleep(10)".into());
    let operation_id = cancellation_input.operation_id.clone();
    let cancellation_query = state.execute(cancellation_input);
    let cancellation = async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        state.cancel(&id, &operation_id).await.unwrap();
    };
    let (cancelled, ()) = tokio::join!(cancellation_query, cancellation);
    assert!(cancelled.unwrap().error.is_some());
    assert!(state
        .execute(run("SELECT 7".into()))
        .await
        .unwrap()
        .error
        .is_none());
    let next = state.execute(run("SELECT pg_sleep(0.2)".into()));
    let stale_cancel = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        state.cancel(&id, "old-query").await.unwrap();
    };
    let (next, ()) = tokio::join!(next, stale_cancel);
    assert!(
        next.unwrap().error.is_none(),
        "A stale cancel must not interrupt a new operation"
    );
    let multi = state
        .execute(run(
            "SELECT 9007199254740993::bigint AS exacto; SELECT NULL AS vacio;".into(),
        ))
        .await
        .unwrap();
    assert_eq!(multi.results.len(), 2);
    assert_eq!(
        multi.results[0].rows[0][0].as_deref(),
        Some("9007199254740993")
    );
    assert!(multi.results[1].rows[0][0].is_none());
    let tx = state
        .execute(run(format!(
            "BEGIN; UPDATE {} SET nombre='Sin confirmar';",
            qualified(&table)
        )))
        .await
        .unwrap();
    assert!(tx.transaction_open);
    assert_eq!(
        state.read(input()).await.unwrap().rows[0].cells[1]
            .value
            .as_deref(),
        Some("Actualizado")
    );
    assert!(
        !state
            .execute(run("ROLLBACK".into()))
            .await
            .unwrap()
            .transaction_open
    );
    let failed = state
        .execute(run("SELECT 1; SELECT from NO_EXISTE;".into()))
        .await
        .unwrap();
    assert!(failed.error.is_some());
    assert!(!failed.results.is_empty());
    let timeout = state
        .execute(QueryInput {
            connection_id: id.clone(),
            operation_id: "timeout-test".into(),
            sql: "SELECT pg_sleep(10)".into(),
            timeout_seconds: 1,
        })
        .await
        .unwrap();
    assert!(timeout.error.is_some());
    assert!(state
        .execute(run("SELECT 42".into()))
        .await
        .unwrap()
        .error
        .is_none());
    assert!(state
        .execute(run(format!(
            "INSERT INTO {}(nombre) SELECT 'Fila '||g FROM generate_series(1,105) g",
            qualified(&table)
        )))
        .await
        .unwrap()
        .error
        .is_none());
    let page = state.read(input()).await.unwrap();
    assert_eq!(page.rows.len(), 100);
    assert!(page.has_more);
    let next = state
        .read(ReadInput {
            offset: 100,
            ..input()
        })
        .await
        .unwrap();
    assert_eq!(next.rows.len(), 6);
    assert!(!next.has_more);
    let filtered = state
        .read(ReadInput {
            filter: "Actualizado".into(),
            ..input()
        })
        .await
        .unwrap();
    assert_eq!(filtered.rows.len(), 1);
    let record = filtered.rows[0].identity.clone();
    state
        .mutate(MutationInput {
            connection_id: id.clone(),
            table,
            action: MutationAction::Delete,
            values: Default::default(),
            identity: record,
        })
        .await
        .unwrap();
    assert!(state
        .execute(run(format!("DROP SCHEMA {schema} CASCADE")))
        .await
        .unwrap()
        .error
        .is_none());
    state.disconnect(&id).await.unwrap();
    assert!(state.catalog(&id).await.is_err());
}
