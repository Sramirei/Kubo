use super::*;
fn request(action: serde_json::Value) -> StructureInput {
    serde_json::from_value(serde_json::json!({"connectionId":"x","table":{"schema":"public","name":"orders"},"confirmation":"public.orders.rule","action":action})).unwrap()
}
#[test]
fn typed_constraints_quote_and_validate_destinations() {
    let input = request(
        serde_json::json!({"kind":"addConstraint","constraint":{"kind":"foreignKey","name":"rule","columns":["customer\"id"],"referencedTable":{"schema":"public","name":"people"},"referencedColumns":["id"],"onDelete":"restrict","onUpdate":"noAction"}}),
    );
    assert_eq!(statement(&input).unwrap(), "ALTER TABLE ONLY \"public\".\"orders\" ADD CONSTRAINT \"rule\" FOREIGN KEY (\"customer\"\"id\") REFERENCES \"public\".\"people\" (\"id\") ON DELETE RESTRICT ON UPDATE NO ACTION");
    let mut bad = input;
    bad.confirmation = None;
    assert!(statement(&bad).is_err());
    for columns in [serde_json::json!([]), serde_json::json!(["id", "id"])] {
        assert!(statement(&request(serde_json::json!({"kind":"addConstraint","constraint":{"kind":"unique","name":"rule","columns":columns}}))).is_err());
    }
    let invalid = serde_json::json!({"connectionId":"x","table":{"schema":"public","name":"orders"},"action":{"kind":"addConstraint","constraint":{"kind":"check","name":"rule","column":"amount","operator":"sql","value":"DROP TABLE x"}}});
    assert!(serde_json::from_value::<StructureInput>(invalid).is_err());
}
#[test]
fn checks_and_constraint_lifecycle_are_confirmed() {
    let check = request(
        serde_json::json!({"kind":"addConstraint","constraint":{"kind":"check","name":"rule","column":"amount","operator":"greaterOrEqual","value":"0"}}),
    );
    assert!(statement(&check)
        .unwrap()
        .ends_with("CHECK (\"amount\" >= E'0')"));
    for (action, suffix) in [
        (
            serde_json::json!({"kind":"dropConstraint","name":"rule"}),
            "DROP CONSTRAINT \"rule\" RESTRICT",
        ),
        (
            serde_json::json!({"kind":"renameConstraint","name":"rule","newName":"renamed"}),
            "RENAME CONSTRAINT \"rule\" TO \"renamed\"",
        ),
        (
            serde_json::json!({"kind":"validateConstraint","name":"rule"}),
            "VALIDATE CONSTRAINT \"rule\"",
        ),
    ] {
        assert!(statement(&request(action)).unwrap().ends_with(suffix));
    }
}

#[tokio::test]
#[ignore = "own isolated PostgreSQL cluster only"]
async fn structure_postgres_roundtrip_constraints() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let state = DatabaseState::default();
    let id = state
        .connect(ConnectionInput {
            name: "constraints fixture".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
            password: String::new(),
        })
        .await
        .unwrap()
        .id;
    let session = state.session(&id).await.unwrap();
    let schema = format!("constraint_{}", std::process::id());
    let parent = TableRef {
        schema: schema.clone(),
        name: "parent".into(),
    };
    let child = TableRef {
        schema: schema.clone(),
        name: "child".into(),
    };
    session.client.batch_execute(&format!("CREATE SCHEMA {}; CREATE TABLE {} (id integer, other integer); CREATE TABLE {} (id integer, parent_id integer, other integer); INSERT INTO {} VALUES (1,2); INSERT INTO {} VALUES (1,1,2)",quote_ident(&schema),qualified(&parent),qualified(&child),qualified(&parent),qualified(&child))).await.unwrap();
    let apply = |table: &TableRef, name: &str, action: serde_json::Value| -> StructureInput {
        serde_json::from_value(serde_json::json!({"connectionId":id,"table":table,"confirmation":format!("{}.{}.{}",table.schema,table.name,name),"action":action})).unwrap()
    };
    state.structure_operation(apply(&parent,"pk",serde_json::json!({"kind":"addConstraint","constraint":{"kind":"primaryKey","name":"pk","columns":["id","other"]}}))).await.unwrap();
    state.structure_operation(apply(&child,"fk",serde_json::json!({"kind":"addConstraint","constraint":{"kind":"foreignKey","name":"fk","columns":["parent_id","other"],"referencedTable":parent,"referencedColumns":["id","other"],"onDelete":"restrict","onUpdate":"cascade"}}))).await.unwrap();
    let catalog = state.structure_catalog(&id, parent.clone()).await.unwrap();
    assert!(catalog
        .constraints
        .iter()
        .any(|c| c.table == "child" && c.kind == "f"));
    assert!(state
        .structure_operation(apply(
            &parent,
            "pk",
            serde_json::json!({"kind":"dropConstraint","name":"pk"})
        ))
        .await
        .is_err());
    assert!(session
        .client
        .batch_execute(&format!("INSERT INTO {} VALUES (2,9,9)", qualified(&child)))
        .await
        .is_err());
    state.structure_operation(apply(&child,"positive",serde_json::json!({"kind":"addConstraint","constraint":{"kind":"check","name":"positive","column":"id","operator":"greater","value":"0"}}))).await.unwrap();
    assert!(state.structure_operation(apply(&child,"positive",serde_json::json!({"kind":"replaceConstraint","name":"positive","constraint":{"kind":"check","name":"positive","column":"id","operator":"less","value":"0"}}))).await.is_err());
    assert!(state
        .structure_catalog(&id, child.clone())
        .await
        .unwrap()
        .constraints
        .iter()
        .any(|c| c.name == "positive" && c.definition.contains("> 0")));
    state.structure_operation(apply(&child,"positive",serde_json::json!({"kind":"renameConstraint","name":"positive","newName":"positive_new"}))).await.unwrap();
    session
        .client
        .batch_execute(&format!(
            "ALTER TABLE {} ADD CONSTRAINT unchecked CHECK (id>0) NOT VALID",
            qualified(&child)
        ))
        .await
        .unwrap();
    state
        .structure_operation(apply(
            &child,
            "unchecked",
            serde_json::json!({"kind":"validateConstraint","name":"unchecked"}),
        ))
        .await
        .unwrap();
    assert!(
        state
            .structure_catalog(&id, child.clone())
            .await
            .unwrap()
            .constraints
            .iter()
            .find(|c| c.name == "unchecked")
            .unwrap()
            .validated
    );
    session
        .client
        .batch_execute(&format!(
            "CREATE TABLE {}.inherited () INHERITS ({})",
            quote_ident(&schema),
            qualified(&child)
        ))
        .await
        .unwrap();
    assert!(state.structure_operation(apply(&child,"scoped",serde_json::json!({"kind":"addConstraint","constraint":{"kind":"check","name":"scoped","column":"id","operator":"greater","value":"-1"}}))).await.is_err());
    let inherited = TableRef {
        schema: schema.clone(),
        name: "inherited".into(),
    };
    assert!(!state
        .structure_catalog(&id, inherited)
        .await
        .unwrap()
        .constraints
        .iter()
        .any(|c| c.name == "scoped"));
    state
        .structure_operation(apply(
            &child,
            "fk",
            serde_json::json!({"kind":"dropConstraint","name":"fk"}),
        ))
        .await
        .unwrap();
    state
        .structure_operation(apply(
            &parent,
            "pk",
            serde_json::json!({"kind":"dropConstraint","name":"pk"}),
        ))
        .await
        .unwrap();
    // Administrator metadata and explicit role changes on isolated objects only.
    let admin_role = format!("kubo_admin_fixture_{}", std::process::id());
    let objects = state.programmable_objects(&id).await.unwrap();
    assert!(objects.iter().all(|object| object.schema != "pg_catalog"));
    assert!(state
        .relation_graph(&id)
        .await
        .unwrap()
        .iter()
        .all(|edge| edge.schema != "pg_catalog"));
    state
        .admin_operation(
            &id,
            crate::databases::administration::AdminAction::CreateRole {
                name: admin_role.clone(),
            },
            &admin_role,
        )
        .await
        .unwrap();
    assert!(state
        .roles(&id)
        .await
        .unwrap()
        .iter()
        .any(|r| r.name == admin_role && !r.login && !r.superuser && !r.create_role));
    state
        .admin_operation(
            &id,
            crate::databases::administration::AdminAction::DropRole {
                name: admin_role.clone(),
            },
            &admin_role,
        )
        .await
        .unwrap();
    // Replace a name while its original relation is locked by another connection.
    let race = TableRef {
        schema: schema.clone(),
        name: "race".into(),
    };
    session
        .client
        .batch_execute(&format!("CREATE TABLE {} (id integer)", qualified(&race)))
        .await
        .unwrap();
    let (blocker, driver) = session.config.connect(NoTls).await.unwrap();
    let driver = tokio::spawn(async move {
        let _ = driver.await;
    });
    blocker
        .batch_execute(&format!(
            "BEGIN; LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            qualified(&race)
        ))
        .await
        .unwrap();
    let pending=state.structure_operation(apply(&race,"scope",serde_json::json!({"kind":"addConstraint","constraint":{"kind":"check","name":"scope","column":"id","operator":"greater","value":"0"}})));
    tokio::pin!(pending);
    let wait_for_lock = async {
        loop {
            let waiting:bool = blocker.query_one("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_stat_activity WHERE application_name='Kubo' AND wait_event_type='Lock' AND query LIKE $1)", &[&format!("LOCK TABLE ONLY {}%",qualified(&race))]).await.unwrap().get(0);
            if waiting {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::select! {
        result=&mut pending => panic!("DDL unexpectedly finished before lock: {result:?}"),
        result=tokio::time::timeout(Duration::from_secs(2),wait_for_lock) => result.unwrap(),
    }

    blocker
        .batch_execute(&format!(
            "ALTER TABLE {} RENAME TO race_old; CREATE TABLE {} (id integer); COMMIT",
            qualified(&race),
            qualified(&race)
        ))
        .await
        .unwrap();
    assert!(pending.await.unwrap_err().contains("cambió"));
    assert!(!state
        .structure_catalog(&id, race)
        .await
        .unwrap()
        .constraints
        .iter()
        .any(|c| c.name == "scope"));
    drop(blocker);
    driver.abort();
    session
        .client
        .batch_execute(&format!("DROP SCHEMA {} CASCADE", quote_ident(&schema)))
        .await
        .unwrap();
    // Close waits for server cancellation instead of abandoning an active SQL operation.
    let sleeping = state.execute(QueryInput {
        connection_id: id.clone(),
        operation_id: "close-fixture".into(),
        sql: "SELECT pg_sleep(30)".into(),
        timeout_seconds: 60,
    });
    tokio::pin!(sleeping);
    let wait_for_query = async {
        loop {
            let running:bool=session.client.query_one("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_stat_activity WHERE pid=$1 AND state='active' AND query LIKE 'SELECT pg_sleep(30)%')",&[&session.sql_pid]).await.unwrap().get(0);
            if running {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::select! {
        _result=&mut sleeping => panic!("Sleep ended before closing"),
        result=tokio::time::timeout(Duration::from_secs(2),wait_for_query)=>result.unwrap(),
    }
    let (closed, result) = tokio::time::timeout(Duration::from_secs(8), async {
        tokio::join!(state.disconnect(&id), &mut sleeping)
    })
    .await
    .unwrap();
    closed.unwrap();
    assert!(result.unwrap().error.is_some());
    assert!(state.session(&id).await.is_err());
}

#[test]
fn confirmation_distinguishes_names_with_dots() {
    let mut a = request(serde_json::json!({"kind":"dropConstraint","name":"c"}));
    a.table.name = "a.b".into();
    a.confirmation = Some("public.a.b.c".into());
    assert!(statement(&a).is_err());
    a.confirmation = Some("public.\"a.b\".c".into());
    assert!(statement(&a).is_ok());
    let mut b = request(serde_json::json!({"kind":"dropConstraint","name":"b.c"}));
    b.table.name = "a".into();
    b.confirmation = a.confirmation;
    assert!(statement(&b).is_err());
    b.confirmation = Some("public.a.\"b.c\"".into());
    assert!(statement(&b).is_ok());
}
