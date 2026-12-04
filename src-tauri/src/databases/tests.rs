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
    assert!(state.execute(run(format!("CREATE TABLE {schema}.identidad (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, nombre text NOT NULL)"))).await.unwrap().error.is_none());
    let identity_columns = state
        .describe(
            &id,
            TableRef {
                schema: schema.clone(),
                name: "identidad".into(),
            },
        )
        .await
        .unwrap();
    assert!(
        identity_columns[0].default_value.is_some(),
        "BY DEFAULT identity must be omitted by default in the insert form"
    );
    assert!(
        !identity_columns[0].generated,
        "BY DEFAULT identity still allows explicitly supplied values"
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
    csv_and_table_actions_roundtrip(&state, &id, &schema).await;
    assert!(state
        .execute(run(format!("DROP SCHEMA {schema} CASCADE")))
        .await
        .unwrap()
        .error
        .is_none());
    state.disconnect(&id).await.unwrap();
    assert!(state.catalog(&id).await.is_err());
}

async fn csv_and_table_actions_roundtrip(state: &DatabaseState, id: &str, schema: &str) {
    let counter = AtomicU64::new(1000);
    let run = |sql: String| QueryInput {
        connection_id: id.into(),
        operation_id: format!("actions-{}", counter.fetch_add(1, Ordering::Relaxed)),
        sql,
        timeout_seconds: 5,
    };
    let sql = format!("CREATE TABLE {schema}.csv_source (id integer PRIMARY KEY, value text, note text DEFAULT 'default'); CREATE TABLE {schema}.csv_target (LIKE {schema}.csv_source INCLUDING ALL); INSERT INTO {schema}.csv_source VALUES (1,NULL,'null'),(2,'','empty'),(3,E'\\\\N','literal'),(4,E'Unicode á,\\ncomillas \" y salto','unicode'),(5,repeat('á',12000),'large'); CREATE TABLE {schema}.csv_generated (id integer GENERATED ALWAYS AS IDENTITY, value text); CREATE TABLE {schema}.csv_sequence (id bigserial PRIMARY KEY, value text); INSERT INTO {schema}.csv_sequence(value) VALUES('one'); CREATE VIEW {schema}.csv_view AS SELECT * FROM {schema}.csv_source; CREATE VIEW {schema}.csv_bad AS SELECT 1/(id-id) AS fail FROM {schema}.csv_source;");
    let setup = state.execute(run(sql)).await.unwrap();
    assert!(setup.error.is_none(), "{:?}", setup.error);
    let table = |name: &str| TableRef {
        schema: schema.into(),
        name: name.into(),
    };
    let input = |name: &str, csv: &str| CsvImportInput {
        connection_id: id.into(),
        table: table(name),
        csv: csv.into(),
    };
    let operation = |name: &str, operation, new_name| TableOperationInput {
        connection_id: id.into(),
        table: table(name),
        operation,
        new_name,
    };
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("export.csv");
    let report = state
        .export_csv(id, table("csv_source"), &destination)
        .await
        .unwrap();
    assert_eq!(report.rows, 5);
    let csv = std::fs::read_to_string(&destination).unwrap();
    assert_eq!(report.bytes, csv.len() as u64);
    assert!(
        csv.contains(&"á".repeat(12000)),
        "Export must retain values larger than preview limits"
    );
    assert!(csv.contains("\\N"));
    assert!(csv.contains("\"\\N\""), "Literal NULL marker is quoted");
    let preview = state
        .preview_import(input("csv_target", &csv))
        .await
        .unwrap();
    assert_eq!(preview.rows, 5);
    assert_eq!(preview.sample[4][1].chars().count(), 256);
    assert_eq!(
        state.import_csv(input("csv_target", &csv)).await.unwrap(),
        5
    );
    let same = state.execute(run(format!("SELECT NOT EXISTS ((SELECT * FROM {schema}.csv_source EXCEPT SELECT * FROM {schema}.csv_target) UNION ALL (SELECT * FROM {schema}.csv_target EXCEPT SELECT * FROM {schema}.csv_source))"))).await.unwrap();
    assert_eq!(same.results[0].rows[0][0].as_deref(), Some("t"));
    // Failure after a valid row must roll back the valid row too.
    let error = state
        .import_csv(input("csv_target", "id,value\n6,valid\n1,duplicate\n"))
        .await
        .unwrap_err();
    assert!(error.contains("23505"));
    let count = state
        .execute(run(format!("SELECT count(*) FROM {schema}.csv_target")))
        .await
        .unwrap();
    assert_eq!(count.results[0].rows[0][0].as_deref(), Some("5"));
    assert!(state
        .import_csv(input("csv_target", "id,value\n6,valid\n7\n"))
        .await
        .is_err());
    assert!(state
        .preview_import(input("csv_target", "missing\nx\n"))
        .await
        .is_err());
    assert!(state
        .preview_import(input("csv_target", "id,id\n6,6\n"))
        .await
        .is_err());
    assert!(state
        .preview_import(input("csv_generated", "id,value\n1,x\n"))
        .await
        .unwrap_err()
        .contains("generadas"));
    assert_eq!(
        state
            .import_csv(input("csv_generated", "value\nx\n"))
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        state
            .export_csv(id, table("csv_view"), &destination)
            .await
            .unwrap()
            .rows,
        5
    );
    assert!(state.import_csv(input("csv_view", &csv)).await.is_err());
    let previous = std::fs::read(&destination).unwrap();
    assert!(state
        .export_csv(id, table("csv_bad"), &destination)
        .await
        .is_err());
    assert_eq!(std::fs::read(&destination).unwrap(), previous);
    assert_eq!(
        std::fs::read_dir(directory.path()).unwrap().count(),
        1,
        "Failed exports leave no temporary files"
    );
    let session = state.session(id).await.unwrap();
    let timeout: String = session
        .client
        .query_one("SHOW statement_timeout", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        timeout, "10s",
        "Transfer timeout must not leak into browsing"
    );
    let gate = session.browse_gate.lock().await;
    assert!(state
        .preview_import(input("csv_target", &csv))
        .await
        .is_err());
    assert!(state
        .table_operation(operation("csv_target", TableOperation::Truncate, None))
        .await
        .is_err());
    drop(gate);
    assert!(state
        .table_operation(operation("csv_source", TableOperation::Drop, None))
        .await
        .unwrap_err()
        .contains("dependientes"));
    state
        .table_operation(operation("csv_view", TableOperation::Drop, None))
        .await
        .unwrap();
    state
        .table_operation(operation("csv_bad", TableOperation::Drop, None))
        .await
        .unwrap();
    state
        .table_operation(operation(
            "csv_source",
            TableOperation::Rename,
            Some("csv\" renamed; --".into()),
        ))
        .await
        .unwrap();
    assert!(state
        .catalog(id)
        .await
        .unwrap()
        .iter()
        .any(|t| t.name == "csv\" renamed; --"));
    state
        .table_operation(operation("csv\" renamed; --", TableOperation::Drop, None))
        .await
        .unwrap();
    state
        .table_operation(operation("csv_sequence", TableOperation::Truncate, None))
        .await
        .unwrap();
    let identity = state
        .execute(run(format!(
            "INSERT INTO {schema}.csv_sequence(value) VALUES('two') RETURNING id"
        )))
        .await
        .unwrap();
    assert_eq!(
        identity.results[0].rows[0][0].as_deref(),
        Some("2"),
        "TRUNCATE continues the identity sequence"
    );
    assert!(state
        .table_operation(operation(
            "csv_target",
            TableOperation::Rename,
            Some("á".repeat(32))
        ))
        .await
        .is_err());
    let references = state
        .execute(run(format!(
            "CREATE TABLE {schema}.csv_child (parent integer REFERENCES {schema}.csv_target(id))"
        )))
        .await
        .unwrap();
    assert!(references.error.is_none());
    assert!(state
        .table_operation(operation("csv_target", TableOperation::Truncate, None))
        .await
        .is_err());
    assert!(state
        .table_operation(operation("csv_target", TableOperation::Drop, None))
        .await
        .is_err());
    assert!(state
        .export_csv(
            id,
            TableRef {
                schema: "pg_catalog".into(),
                name: "pg_class".into()
            },
            &destination
        )
        .await
        .is_err());
}

#[test]
fn accepts_common_localhost_spelling_without_enabling_remote_access() {
    assert_eq!(validate_host(" local host ").unwrap(), "127.0.0.1");
    assert_eq!(validate_host("LOCALHOST").unwrap(), "127.0.0.1");
    assert!(validate_host("postgres.example.com").is_err());
}

#[tokio::test]
#[ignore = "requires private disposable cluster"]
async fn postgres_workspace_roundtrip_explorer() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let state = DatabaseState::default();
    let info = state
        .connect(ConnectionInput {
            name: "Explorer QA".into(),
            host: "local host".into(),
            port,
            database: "postgres".into(),
            user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
            password: String::new(),
        })
        .await
        .unwrap();
    let session = state.session(&info.id).await.unwrap();
    let name = format!("kubo_explorer_{}", std::process::id());
    session
        .client
        .batch_execute(&format!("CREATE DATABASE {}", quote_ident(&name)))
        .await
        .unwrap();
    let server = state.server_catalog(&info.id).await.unwrap();
    assert!(server
        .databases
        .iter()
        .any(|d| d.name == name && d.connectable));
    let next = state.switch_database(&info.id, &name).await.unwrap();
    let next_session = state.session(&next.id).await.unwrap();
    next_session
        .client
        .batch_execute("CREATE SCHEMA empty_schema")
        .await
        .unwrap();
    assert!(state
        .server_catalog(&next.id)
        .await
        .unwrap()
        .schemas
        .contains(&"empty_schema".into()));
    let renamed = format!("{name}\" renamed");
    let result = state
        .database_operation(DatabaseOperationInput {
            connection_id: next.id.clone(),
            database: name.clone(),
            operation: DatabaseOperation::Rename,
            new_name: Some(renamed.clone()),
        })
        .await
        .unwrap();
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(result.closed_session_ids, vec![next.id.clone()]);
    assert!(state.session(&next.id).await.is_err());
    assert!(state
        .server_catalog(&info.id)
        .await
        .unwrap()
        .databases
        .iter()
        .any(|d| d.name == renamed));
    // An external client must survive an attempted DROP; never use FORCE.
    let reopened = state.switch_database(&info.id, &renamed).await.unwrap();
    let reopened_session = state.session(&reopened.id).await.unwrap();
    let (external, external_driver) = reopened_session.config.connect(NoTls).await.unwrap();
    let external_task = tokio::spawn(async move {
        let _ = external_driver.await;
    });
    let rejected = state
        .database_operation(DatabaseOperationInput {
            connection_id: reopened.id.clone(),
            database: renamed.clone(),
            operation: DatabaseOperation::Drop,
            new_name: None,
        })
        .await
        .unwrap();
    assert!(rejected
        .error
        .as_deref()
        .is_some_and(|e| e.contains("55006")));
    assert_eq!(rejected.closed_session_ids, vec![reopened.id]);
    assert_eq!(
        external
            .query_one("SELECT 1", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        1
    );
    drop(external);
    external_task.abort();
    let result = state
        .database_operation(DatabaseOperationInput {
            connection_id: info.id.clone(),
            database: renamed,
            operation: DatabaseOperation::Drop,
            new_name: None,
        })
        .await
        .unwrap();
    assert!(result.error.is_none());
    assert!(state
        .database_operation(DatabaseOperationInput {
            connection_id: info.id.clone(),
            database: "postgres".into(),
            operation: DatabaseOperation::Drop,
            new_name: None
        })
        .await
        .is_err());
    state.disconnect(&info.id).await.unwrap();
}

#[tokio::test]
#[ignore = "requires private PostgreSQL and explicit native credential-store QA"]
async fn postgres_secure_reconnect() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    assert_eq!(std::env::var("KUBO_TEST_KEYCHAIN").as_deref(), Ok("1"));
    let port = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let state = DatabaseState::default();
    let info = state
        .connect(ConnectionInput {
            name: "Secure QA".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
            password: "isolated-qa-password".into(),
        })
        .await
        .unwrap();
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("connections.json");
    let profile_id = format!("qa-reconnect-{}", std::process::id());
    let (profile, password) = state
        .profile_from_session(&info.id, profile_id.clone())
        .await
        .unwrap();
    // Match the IPC path: Linux Secret Service owns a runtime internally and
    // must not be called directly from an async Tokio worker.
    let save_path = path.clone();
    tokio::task::spawn_blocking(move || {
        credentials::remember(&credentials::NativeStore, &save_path, profile, &password)
    })
    .await
    .unwrap()
    .unwrap();
    state.disconnect(&info.id).await.unwrap();
    let result = async {
        let load_path = path.clone();
        let load_id = profile_id.clone();
        let (profile, password) = tokio::task::spawn_blocking(move || {
            credentials::load(&credentials::NativeStore, &load_path, &load_id)
        })
        .await
        .unwrap()?;
        let restarted = DatabaseState::default();
        let next = restarted
            .reconnect_saved(profile.clone(), password.clone())
            .await?;
        let repeated = restarted.reconnect_saved(profile, password).await?;
        assert_eq!(
            next.id, repeated.id,
            "idempotent restore must not duplicate backend sessions"
        );
        assert!(!restarted
            .server_catalog(&next.id)
            .await?
            .databases
            .is_empty());
        restarted.disconnect(&next.id).await?;
        Ok::<_, String>(())
    }
    .await;
    let remove_path = path.clone();
    tokio::task::spawn_blocking(move || {
        credentials::remove(&credentials::NativeStore, &remove_path, &profile_id)
    })
    .await
    .unwrap()
    .unwrap();
    result.unwrap();
    assert!(!std::fs::read_to_string(path)
        .unwrap()
        .contains("isolated-qa-password"));
}
