use super::*;

#[test]
fn connection_restricts_hosts_and_validates_names() {
    for host in ["localhost", "::1", "127.0.0.2"] {
        assert!(local_endpoint(host).is_ok());
    }
    for host in [
        "example.org",
        "127.0.0.1:27017",
        "127.1",
        "127.0.0.1@bad",
        "::ffff:127.0.0.1",
        "0.0.0.0",
    ] {
        assert!(local_endpoint(host).is_err());
    }
    assert!(database_name("a.b").is_err());
    assert!(user_database("ADMIN").is_err());
}

#[test]
fn canonical_ejson_preserves_values_and_order() {
    let sample = doc! {
        "third": { "z": 2_i64, "a": 1_i32 },
        "_id": mongodb::bson::oid::ObjectId::new(),
        "date": mongodb::bson::DateTime::from_millis(-9_007_199_254_740_995),
        "bin": Bson::Binary(mongodb::bson::Binary { subtype: mongodb::bson::spec::BinarySubtype::Uuid, bytes: vec![17;16] }),
        "clocks": [Bson::Timestamp(mongodb::bson::Timestamp { time: u32::MAX, increment: u32::MAX }), Bson::Double(-0.0)],
    };
    let json = ejson::encode(sample.clone()).unwrap();
    assert_eq!(
        ejson::bytes(&sample).unwrap(),
        ejson::bytes(&ejson::document(&json).unwrap()).unwrap()
    );
    assert!(json.starts_with(r#"{"third":{"z":{"$numberLong":"2"},"a":{"$numberInt":"1"}}"#));
    assert!(ejson::document(r#"{"x":1,"x":2}"#).is_err());
    assert!(ejson::document(r#"{"x":{"$oid":"invalid"}}"#).is_err());
    assert!(ejson::document(r#"{"x":{"$numberLong":"9223372036854775808"}}"#).is_err());
}

#[test]
fn readonly_aggregate_rejects_write_stages_and_invalid_shapes() {
    assert!(parse_pipeline(r#"[{"$match":{"enabled":true}}]"#).is_ok());
    for query in [
        r#"[{"$out":"elsewhere"}]"#,
        r#"[{"$facet":{"x":[{"$merge":"elsewhere"}]}}]"#,
        r#"[{"$changeStream":{}}]"#,
        r#"[1]"#,
        r#"[{}]"#,
        r#"[{"$match":{},"$project":{}}]"#,
    ] {
        assert!(parse_pipeline(query).is_err(), "{query}");
    }
}

#[tokio::test]
async fn cancellation_is_scoped_to_one_operation_and_session() {
    let state = State::default();
    let session = Arc::new(Session {
        client: Client::with_options(
            ClientOptions::builder()
                .hosts(vec![ServerAddress::Tcp {
                    host: "127.0.0.1".into(),
                    port: Some(1),
                }])
                .direct_connection(true)
                .build(),
        )
        .unwrap(),
        info: ConnectionInfo {
            id: "fixture".into(),
            host: "127.0.0.1".into(),
            port: 1,
            username: None,
            auth_database: "admin".into(),
        },
        password: None,
        closing: AtomicBool::default(),
        writes: Mutex::default(),
        operations: Mutex::default(),
        jobs: Mutex::default(),
    });
    state
        .sessions
        .lock()
        .await
        .insert("fixture".into(), Arc::clone(&session));
    let clean = Arc::clone(&session);
    let first = tokio::spawn(async move {
        run_operation(
            &clean,
            "first",
            Duration::from_secs(3),
            std::future::pending::<Result<(), String>>(),
        )
        .await
    });
    let other = Arc::clone(&session);
    let second = tokio::spawn(async move {
        run_operation(
            &other,
            "second",
            Duration::from_secs(3),
            std::future::pending::<Result<(), String>>(),
        )
        .await
    });
    tokio::time::timeout(Duration::from_secs(1), async {
        while session.operations.lock().await.len() < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(state.cancel("missing", "first").await.is_err());
    state.cancel("fixture", "first").await.unwrap();
    assert_eq!(first.await.unwrap().unwrap_err(), CANCELLED);
    assert!(!second.is_finished());
    state.cancel("fixture", "second").await.unwrap();
    assert_eq!(second.await.unwrap().unwrap_err(), CANCELLED);
}

fn target(database: &str, collection: &str) -> Target {
    Target {
        database: database.into(),
        collection: collection.into(),
    }
}

fn admin(id: &str, target: Target, action: AdminAction) -> AdminInput {
    AdminInput {
        id: id.into(),
        target,
        action,
        name: None,
        json: None,
        validation_level: None,
        validation_action: None,
        unique: None,
        confirmation: None,
    }
}

fn mutation(id: &str, target: Target, action: MutationAction) -> MutationInput {
    MutationInput {
        id: id.into(),
        target,
        action,
        document: None,
        original: None,
        confirmation: None,
    }
}

fn finding(id: &str, target: Target) -> FindInput {
    FindInput {
        id: id.into(),
        target,
        operation_id: "find".into(),
        filter: "{}".into(),
        projection: "{}".into(),
        sort: "{}".into(),
        offset: 0,
        limit: 2,
        timeout_seconds: 5,
    }
}

async fn transfer(
    state: &State,
    id: &str,
    target: Target,
    kind: &str,
    scope: &str,
    path: &std::path::Path,
) -> serde_json::Value {
    let confirmation = if scope == "database" {
        target.database.clone()
    } else {
        namespace(&target)
    };
    let input: TransferInput = serde_json::from_value(serde_json::json!({
        "id": id, "target": target, "kind": kind, "scope": scope, "confirmation": confirmation,
    }))
    .unwrap();
    let job = state.start_transfer(input, path.to_owned()).await.unwrap();
    let job = serde_json::to_value(job).unwrap();
    let job_id = job["id"].as_str().unwrap();
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let job =
                serde_json::to_value(state.transfer_status(id, job_id).await.unwrap()).unwrap();
            if !matches!(job["phase"].as_str(), Some("running" | "publishing")) {
                break job;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "usa scripts/test-mongo.mjs para iniciar un mongod desechable con autenticación"]
async fn mongo_workspace_roundtrip() {
    assert_eq!(
        std::env::var("KUBO_TEST_MONGO_ISOLATED").as_deref(),
        Ok("1")
    );
    let port: u16 = std::env::var("KUBO_TEST_MONGO_PORT")
        .unwrap()
        .parse()
        .unwrap();
    assert!(port >= 1024 && port != 27017);
    let setup = Client::with_options(
        ClientOptions::builder()
            .hosts(vec![ServerAddress::Tcp {
                host: "127.0.0.1".into(),
                port: Some(port),
            }])
            .direct_connection(true)
            .build(),
    )
    .unwrap();
    let user = "kubo_native_fixture";
    let password = "qa-fixture:#@?[]{}";
    setup
        .database("admin")
        .run_command(doc! {
            "createUser": user, "pwd": password, "roles": [{ "role": "root", "db": "admin" }],
        })
        .await
        .unwrap();
    setup.shutdown().await;
    let state = State::default();
    let connect = |password: &str| ConnectionInput {
        host: "localhost".into(),
        port,
        username: Some(user.into()),
        password: Some(password.into()),
        auth_database: "admin".into(),
    };
    let wrong = state.connect(connect("qa-other-secret")).await.unwrap_err();
    assert!(wrong.contains("credenciales"));
    assert!(!wrong.contains("qa-other-secret"));
    let session = state.connect(connect(password)).await.unwrap();
    let id = &session.id;
    let source = target("kubo_mongo_src", "documents");
    let empty = target("kubo_mongo_src", "empty");
    for destination in [&source, &empty] {
        state
            .admin(admin(
                id,
                destination.clone(),
                AdminAction::CreateCollection,
            ))
            .await
            .unwrap();
    }
    let catalog = state.catalog(id, None).await.unwrap();
    assert!(catalog.databases.contains(&source.database));
    assert_eq!(
        state
            .catalog(id, Some(&source.database))
            .await
            .unwrap()
            .collections
            .len(),
        2
    );

    let first = r#"{"_id":{"$oid":"6a6f8b73405da070cb140000"},"z":{"$numberLong":"9007199254740993"},"nested":{"z":7,"a":[true,null,{"$date":{"$numberLong":"-1"}}]},"payload":{"$binary":{"base64":"AQID","subType":"00"}},"nullable":null}"#;
    let mut insert = mutation(id, source.clone(), MutationAction::Insert);
    insert.document = Some(first.into());
    assert_eq!(state.mutate(insert).await.unwrap().affected, 1);
    let mut insert = mutation(id, source.clone(), MutationAction::Insert);
    insert.document = Some(r#"{"_id":{"$numberInt":"1"},"z":7,"nested":{}}"#.into());
    state.mutate(insert).await.unwrap();
    let mut duplicate = mutation(id, source.clone(), MutationAction::Duplicate);
    duplicate.document = Some(first.into());
    assert_ne!(
        state.mutate(duplicate).await.unwrap().id_json,
        r#"{"_id":{"$oid":"6a6f8b73405da070cb140000"}}"#
    );

    let mut query = finding(id, source.clone());
    query.limit = 1;
    assert_eq!(state.find(query).await.unwrap().next_offset, Some(1));
    let mut query = finding(id, source.clone());
    query.filter = r#"{"_id":{"$oid":"6a6f8b73405da070cb140000"}}"#.into();
    let original = state.find(query).await.unwrap().documents.remove(0);
    assert!(original.editable);
    assert_eq!(
        ejson::bytes(&ejson::document(first).unwrap()).unwrap(),
        ejson::bytes(&ejson::document(&original.json).unwrap()).unwrap()
    );

    let mut projected = finding(id, source.clone());
    projected.projection = r#"{"z":1,"_id":0}"#.into();
    projected.sort = r#"{"z":-1}"#.into();
    assert!(!state.find(projected).await.unwrap().documents[0].editable);

    let mut changes = mutation(id, source.clone(), MutationAction::Replace);
    changes.original = Some(original.json.clone());
    changes.document = Some(
        original
            .json
            .replace("9007199254740993", "9007199254740997"),
    );
    assert_eq!(state.mutate(changes).await.unwrap().affected, 1);

    let mut query = finding(id, source.clone());
    query.filter = r#"{"_id":{"$oid":"6a6f8b73405da070cb140000"}}"#.into();
    let snapshot = state.find(query).await.unwrap().documents.remove(0);
    let client = state.session(id).await.unwrap().client.clone();
    let collection = collection(&client, &source).unwrap();
    let oid = mongodb::bson::oid::ObjectId::parse_str("6a6f8b73405da070cb140000").unwrap();
    collection
        .update_one(doc! { "_id": oid }, doc! { "$set": { "nested.z": 7_i64 } })
        .await
        .unwrap();
    assert!(matches!(
        collection
            .find_one(doc! { "_id": oid })
            .await
            .unwrap()
            .unwrap()
            .get_document("nested")
            .unwrap()
            .get("z"),
        Some(Bson::Int64(7))
    ));
    let mut stale = mutation(id, source.clone(), MutationAction::Replace);
    stale.original = Some(snapshot.json.clone());
    stale.document = Some(snapshot.json.clone());
    assert!(state.mutate(stale).await.unwrap_err().contains("cambió"));
    let mut stale_delete = mutation(id, source.clone(), MutationAction::Delete);
    stale_delete.original = Some(snapshot.json);
    stale_delete.confirmation = Some(namespace(&source));
    assert!(state
        .mutate(stale_delete)
        .await
        .unwrap_err()
        .contains("cambió"));

    let pipeline = AggregateInput {
        id: id.clone(),
        target: source.clone(),
        operation_id: "aggregate".into(),
        pipeline: r#"[{"$match":{"nested.z":7}},{"$count":"rows"}]"#.into(),
        offset: 0,
        limit: 20,
        timeout_seconds: 5,
    };
    assert_eq!(
        state.aggregate(pipeline).await.unwrap().documents[0].json,
        r#"{"rows":{"$numberInt":"2"}}"#
    );

    let mut index = admin(id, source.clone(), AdminAction::CreateIndex);
    index.name = Some("by_z".into());
    index.json = Some(r#"{"z":1,"nested.z":-1}"#.into());
    state.admin(index).await.unwrap();
    let mut validator = admin(id, source.clone(), AdminAction::SetValidator);
    validator.json = Some(r#"{"$jsonSchema":{"required":["z"]}}"#.into());
    validator.confirmation = Some(namespace(&source));
    state.admin(validator).await.unwrap();
    let mut invalid = mutation(id, source.clone(), MutationAction::Insert);
    invalid.document = Some("{}".into());
    assert!(state
        .mutate(invalid)
        .await
        .unwrap_err()
        .contains("validador"));
    let details = state.describe(id, source.clone()).await.unwrap();
    assert_eq!(details.indexes.len(), 2);
    assert!(details.validator.contains("required"));

    let directory = tempfile::tempdir().unwrap();
    let json = directory.path().join("documents.jsonl");
    let outcome = transfer(&state, id, source.clone(), "export", "collection", &json).await;
    assert_eq!(outcome["phase"], "complete", "{outcome}");
    assert_eq!(outcome["documents"], 3);
    let into = target("kubo_mongo_json", "documents");
    let outcome = transfer(&state, id, into.clone(), "import", "collection", &json).await;
    assert_eq!(outcome["phase"], "complete", "{outcome}");
    let imported = state.find(finding(id, into.clone())).await.unwrap();
    assert_eq!(imported.documents.len(), 2);
    assert!(imported.documents[1].json.contains("9007199254740997"));
    let duplicate = transfer(&state, id, into, "import", "collection", &json).await;
    assert_eq!(duplicate["phase"], "failed", "{duplicate}");
    assert!(duplicate["error"].as_str().unwrap().contains("ya existe"));

    let file = directory.path().join("source.kubomongo");
    let outcome = transfer(&state, id, source.clone(), "backup", "collection", &file).await;
    assert_eq!(outcome["phase"], "complete", "{outcome}");
    let restored = target("kubo_mongo_bson", "restored");
    let outcome = transfer(&state, id, restored.clone(), "restore", "collection", &file).await;
    assert_eq!(outcome["phase"], "complete", "{outcome}");
    let restored_details = state.describe(id, restored.clone()).await.unwrap();
    assert_eq!(restored_details.validator, details.validator);
    assert_eq!(
        restored_details
            .indexes
            .iter()
            .map(|index| &index.keys)
            .collect::<Vec<_>>(),
        details
            .indexes
            .iter()
            .map(|index| &index.keys)
            .collect::<Vec<_>>()
    );

    let imported_snapshot = state
        .find(finding(id, restored.clone()))
        .await
        .unwrap()
        .documents
        .remove(0);
    let mut delete = mutation(id, restored.clone(), MutationAction::Delete);
    delete.original = Some(imported_snapshot.json.clone());
    delete.confirmation = Some("wrong".into());
    assert!(state
        .mutate(delete)
        .await
        .unwrap_err()
        .contains("confirmar"));
    let mut delete = mutation(id, restored.clone(), MutationAction::Delete);
    delete.original = Some(imported_snapshot.json);
    delete.confirmation = Some(namespace(&restored));
    assert_eq!(state.mutate(delete).await.unwrap().affected, 1);
    let mut rename_action = admin(id, restored.clone(), AdminAction::RenameCollection);
    rename_action.name = Some("renamed".into());
    rename_action.confirmation = Some(namespace(&restored));
    state.admin(rename_action).await.unwrap();
    assert!(state
        .describe(id, target(&restored.database, "renamed"))
        .await
        .is_ok());

    let db_file = directory.path().join("database.kubomongo");
    let outcome = transfer(
        &state,
        id,
        target(&source.database, ""),
        "backup",
        "database",
        &db_file,
    )
    .await;
    assert_eq!(outcome["phase"], "complete", "{outcome}");
    let db_target = target("kubo_mongo_copy", "");
    let outcome = transfer(
        &state,
        id,
        db_target.clone(),
        "restore",
        "database",
        &db_file,
    )
    .await;
    assert_eq!(outcome["phase"], "complete", "{outcome}");
    assert_eq!(
        state
            .catalog(id, Some(&db_target.database))
            .await
            .unwrap()
            .collections
            .len(),
        2
    );

    let damaged = directory.path().join("damaged.kubomongo");
    let mut bytes = std::fs::read(&db_file).unwrap();
    bytes.truncate(bytes.len() - 3);
    std::fs::write(&damaged, bytes).unwrap();
    let damaged_target = target("kubo_mongo_damaged", "");
    let outcome = transfer(
        &state,
        id,
        damaged_target.clone(),
        "restore",
        "database",
        &damaged,
    )
    .await;
    assert_eq!(outcome["phase"], "failed", "{outcome}");
    assert!(outcome["error"].as_str().unwrap().contains("incompleto"));
    assert!(state
        .catalog(id, Some(&damaged_target.database))
        .await
        .unwrap()
        .collections
        .is_empty());

    // The publisher has observed an empty destination. An independent MongoDB client
    // creates that name before the publish step. The shared rename path is the commit fence.
    let staged = target("kubo_mongo_race", "stage");
    let contested = target("kubo_mongo_race", "contested");
    state
        .admin(admin(id, staged.clone(), AdminAction::CreateCollection))
        .await
        .unwrap();
    assert!(specification(&client, &contested).await.is_err());
    let outsider = state.connect(connect(password)).await.unwrap();
    let outsider_client = state.session(&outsider.id).await.unwrap().client.clone();
    let outsider_collection = super::collection(&outsider_client, &contested).unwrap();
    outsider_collection
        .insert_one(doc! { "_id": "outside", "retained": true })
        .await
        .unwrap();
    assert!(rename(&client, &staged, &contested).await.is_err());
    assert!(specification(&client, &staged).await.is_ok());
    assert!(outsider_collection
        .find_one(doc! { "_id": "outside", "retained": true })
        .await
        .unwrap()
        .is_some());
    state.disconnect(&outsider.id).await.unwrap();

    let backlog = directory.path().join("backlog.jsonl");
    std::fs::write(&backlog, "{\"pending\":true}\n".repeat(50_000)).unwrap();
    let cancelled_target = target("kubo_mongo_cancelled", "documents");
    let input: TransferInput = serde_json::from_value(serde_json::json!({
        "id": id, "target": cancelled_target, "kind": "import", "confirmation": namespace(&cancelled_target),
    })).unwrap();
    let cancelled_job =
        serde_json::to_value(state.start_transfer(input, backlog).await.unwrap()).unwrap();
    let operation_id = cancelled_job["id"].as_str().unwrap();
    state.cancel(id, operation_id).await.unwrap();
    let cancelled = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let job = serde_json::to_value(state.transfer_status(id, operation_id).await.unwrap())
                .unwrap();
            if job["phase"] != "running" {
                break job;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(cancelled["phase"], "cancelled", "{cancelled}");
    assert!(state
        .catalog(id, Some(&cancelled_target.database))
        .await
        .unwrap()
        .collections
        .is_empty());

    let profile_path = directory.path().join("mongo-connections.json");
    let anonymous = setup_profile_fixture(&state, port, &profile_path).await;
    assert!(anonymous.is_err());

    let mut drop = admin(
        id,
        target(&db_target.database, ""),
        AdminAction::DropDatabase,
    );
    drop.confirmation = Some(db_target.database.clone());
    state.admin(drop).await.unwrap();
    state.disconnect(id).await.unwrap();
    assert!(state.catalog(id, None).await.is_err());
}

async fn setup_profile_fixture(
    state: &State,
    port: u16,
    path: &std::path::Path,
) -> Result<(), String> {
    // No prompts or mutations in the user's secure store during server integration.
    let no_user = state
        .connect(ConnectionInput {
            host: "127.0.0.1".into(),
            port,
            auth_database: "admin".into(),
            username: None,
            password: None,
        })
        .await?;
    let saved = state.remember_profile(&no_user.id, path).await?;
    assert_eq!(saved.len(), 1);
    let reopened = state.reconnect_profile(&saved[0].id, path).await?;
    assert_eq!(reopened.id, no_user.id);
    forget_profile(path, &saved[0].id)?;
    let result = state.catalog(&no_user.id, None).await;
    state.disconnect(&no_user.id).await?;
    result.map(|_| ())
}
