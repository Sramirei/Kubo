use super::*;
fn column(name: &str) -> ColumnDefinition {
    ColumnDefinition {
        name: name.into(),
        data_type: VisualType {
            kind: TypeKind::Text,
            length: None,
            precision: None,
            scale: None,
        },
        nullable: true,
        identity: false,
        primary_key: false,
    }
}
fn input(action: StructureAction) -> StructureInput {
    StructureInput {
        connection_id: "test".into(),
        table: TableRef {
            schema: "public".into(),
            name: "odd\"table".into(),
        },
        action,
        confirmation: None,
    }
}
#[test]
fn visual_types_are_closed_and_validate_parameters() {
    assert!(serde_json::from_str::<VisualType>(r#"{"kind":"text; DROP SCHEMA public"}"#).is_err());
    assert!(serde_json::from_str::<VisualType>(r#"{"kind":"text","sql":"DROP TABLE a"}"#).is_err());
    let mut ty = column("a").data_type;
    ty.length = Some(12);
    assert!(ty.sql().is_err());
    ty.kind = TypeKind::Varchar;
    assert_eq!(ty.sql().unwrap(), "pg_catalog.varchar(12)");
    ty.length = Some(0);
    assert!(ty.sql().is_err());
    ty.kind = TypeKind::Numeric;
    ty.length = None;
    ty.precision = Some(20);
    ty.scale = Some(4);
    assert_eq!(ty.sql().unwrap(), "pg_catalog.numeric(20,4)");
    ty.scale = Some(21);
    assert!(ty.sql().is_err());
    ty.scale = None;
    ty.precision = Some(1001);
    assert!(ty.sql().is_err());
}
#[test]
fn identifiers_and_destructive_confirmation_are_enforced() {
    let sql = statement(&input(StructureAction::AddColumn {
        column: column("x\"; DROP TABLE users; --"),
    }))
    .unwrap();
    assert!(sql.contains("\"x\"\"; DROP TABLE users; --\" pg_catalog.text"));
    let mut drop = input(StructureAction::DropColumn { name: "a".into() });
    assert!(statement(&drop).is_err());
    drop.confirmation = Some("public.odd\"table.a".into());
    assert_eq!(
        statement(&drop).unwrap(),
        "ALTER TABLE \"public\".\"odd\"\"table\" DROP COLUMN \"a\" RESTRICT"
    );
    drop.table.schema = "pg_catalog".into();
    assert!(statement(&drop).is_err());
    assert!(identifier(&"é".repeat(32)).is_err());
    assert!(identifier("a\0b").is_err());
    assert!(statement(&input(StructureAction::CreateIndex {
        name: "a".into(),
        columns: vec!["x".into(), "x".into()],
        unique: false
    }))
    .is_err());
}
#[test]
fn table_builder_rejects_duplicates_invalid_identity_and_multiple_primary_keys() {
    assert!(statement(&input(StructureAction::CreateTable { columns: vec![] })).is_err());
    assert!(statement(&input(StructureAction::CreateTable {
        columns: vec![column("a"), column("a")]
    }))
    .is_err());
    let mut a = column("a");
    a.identity = true;
    assert!(column_sql(&a).is_err());
    a.identity = false;
    a.primary_key = true;
    a.nullable = false;
    let mut b = a.clone();
    b.name = "b".into();
    assert!(statement(&input(StructureAction::CreateTable {
        columns: vec![a, b]
    }))
    .is_err());
    let json = serde_json::to_value(input(StructureAction::RenameColumn {
        name: "a".into(),
        new_name: "b".into(),
    }))
    .unwrap();
    assert_eq!(json["action"]["newName"], "b");
    let json = serde_json::json!({"connectionId":"x","table":{"schema":"public","name":"a"},"action":{"kind":"createIndex","name":"i","columns":["a"],"unique":false,"expression":"DROP TABLE b"}});
    assert!(serde_json::from_value::<StructureInput>(json).is_err());
}

#[test]
fn nullability_requires_exact_confirmation_and_quotes_identifiers() {
    let mut request = serde_json::json!({
        "connectionId": "test", "table": {"schema": "public", "name": "odd\"table"},
        "action": {"kind": "setNullable", "name": "x\";SELECT 1;--", "nullable": false}
    });
    let parsed: StructureInput = serde_json::from_value(request.clone()).unwrap();
    assert!(statement(&parsed).is_err());
    request["confirmation"] = "public.odd\"table.x\";SELECT 1;--".into();
    let parsed: StructureInput = serde_json::from_value(request.clone()).unwrap();
    assert_eq!(
        statement(&parsed).unwrap(),
        "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"x\"\";SELECT 1;--\" SET NOT NULL"
    );
    request["action"]["nullable"] = true.into();
    let parsed: StructureInput = serde_json::from_value(request.clone()).unwrap();
    assert!(statement(&parsed).unwrap().ends_with("DROP NOT NULL"));
    request["action"]["name"] = "a\0b".into();
    let parsed: StructureInput = serde_json::from_value(request).unwrap();
    assert!(statement(&parsed).is_err());
}

#[test]
fn column_type_and_default_actions_are_closed_and_require_confirmation() {
    let base = serde_json::json!({"connectionId":"test","table":{"schema":"public","name":"odd\"table"},"confirmation":"public.odd\"table.note"});
    for (action, expected) in [
        (serde_json::json!({"kind":"setColumnType","name":"note","dataType":{"kind":"varchar","length":42}}), "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"note\" TYPE pg_catalog.varchar(42)"),
        (serde_json::json!({"kind":"setColumnDefault","name":"note","value":{"kind":"literal","value":""}}), "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"note\" SET DEFAULT E''"),
        (serde_json::json!({"kind":"setColumnDefault","name":"note","value":{"kind":"null"}}), "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"note\" SET DEFAULT NULL"),
        (serde_json::json!({"kind":"setColumnDefault","name":"note","value":{"kind":"currentDate"}}), "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"note\" SET DEFAULT CURRENT_DATE"),
        (serde_json::json!({"kind":"setColumnDefault","name":"note","value":{"kind":"currentTimestamp"}}), "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"note\" SET DEFAULT CURRENT_TIMESTAMP"),
        (serde_json::json!({"kind":"dropColumnDefault","name":"note"}), "ALTER TABLE \"public\".\"odd\"\"table\" ALTER COLUMN \"note\" DROP DEFAULT"),
    ] {
        let mut request = base.clone();
        request["action"] = action;
        let parsed: StructureInput = serde_json::from_value(request.clone()).unwrap();
        assert_eq!(statement(&parsed).unwrap(), expected);
        request["confirmation"] = "public.other.note".into();
        let parsed: StructureInput = serde_json::from_value(request).unwrap();
        assert!(statement(&parsed).is_err());
    }
    for value in ["a\0b".to_owned(), "é".repeat(4097)] {
        let mut request = base.clone();
        request["action"] = serde_json::json!({"kind":"setColumnDefault","name":"note","value":{"kind":"literal","value":value}});
        let parsed: StructureInput = serde_json::from_value(request).unwrap();
        assert!(statement(&parsed).is_err());
    }
    for data_type in [
        serde_json::json!({"kind":"varchar","length":0}),
        serde_json::json!({"kind":"numeric","precision":2,"scale":3}),
        serde_json::json!({"kind":"text","length":3}),
    ] {
        let mut request = base.clone();
        request["action"] =
            serde_json::json!({"kind":"setColumnType","name":"note","dataType":data_type});
        let parsed: StructureInput = serde_json::from_value(request).unwrap();
        assert!(statement(&parsed).is_err());
    }
    let mut using = base.clone();
    using["action"] = serde_json::json!({"kind":"setColumnType","name":"note","dataType":{"kind":"integer"},"using":"note::int"});
    assert!(serde_json::from_value::<StructureInput>(using).is_err());
    let mut request = base;
    request["action"] = serde_json::json!({"kind":"setColumnDefault","name":"note","value":{"kind":"expression","sql":"SELECT 1"}});
    assert!(serde_json::from_value::<StructureInput>(request).is_err());
}

#[tokio::test]
#[ignore = "requires own disposable loopback cluster; never personal port 5432"]
async fn structure_postgres_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let port: u16 = std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap();
    assert_ne!(port, 5432);
    let user = std::env::var("KUBO_TEST_PG_USER").unwrap();
    let state = DatabaseState::default();
    let id = state
        .connect(ConnectionInput {
            name: "Structure disposable".into(),
            host: "127.0.0.1".into(),
            port,
            database: "postgres".into(),
            user,
            password: String::new(),
        })
        .await
        .unwrap()
        .id;
    let schema = format!("structure_{}", std::process::id());
    let table = TableRef {
        schema: schema.clone(),
        name: "odd\"table".into(),
    };
    let operation = |action| StructureInput {
        connection_id: id.clone(),
        table: table.clone(),
        action,
        confirmation: None,
    };
    state
        .structure_operation(operation(StructureAction::CreateSchema))
        .await
        .unwrap();
    let mut pk = column("id");
    pk.data_type.kind = TypeKind::Integer;
    pk.identity = true;
    pk.primary_key = true;
    pk.nullable = false;
    state
        .structure_operation(operation(StructureAction::CreateTable {
            columns: vec![pk, column("note")],
        }))
        .await
        .unwrap();
    let first = state.structure_catalog(&id, table.clone()).await.unwrap();
    assert!(first.editable);
    assert_eq!(first.columns.len(), 2);
    assert!(first.indexes[0].constraint_backed);
    // Constraint-backed indexes cannot be dropped through the visual action.
    let pk_name = first.indexes[0].name.clone();
    let mut drop_pk = operation(StructureAction::DropIndex {
        name: pk_name.clone(),
    });
    drop_pk.confirmation = Some(format!("{schema}.{pk_name}"));
    assert!(state.structure_operation(drop_pk).await.is_err());
    state
        .structure_operation(operation(StructureAction::AddColumn {
            column: column("x\";SELECT 1;--"),
        }))
        .await
        .unwrap();
    state
        .structure_operation(operation(StructureAction::RenameColumn {
            name: "x\";SELECT 1;--".into(),
            new_name: "renamed".into(),
        }))
        .await
        .unwrap();
    state
        .structure_operation(operation(StructureAction::CreateIndex {
            name: "note_idx".into(),
            columns: vec!["note".into(), "renamed".into()],
            unique: true,
        }))
        .await
        .unwrap();
    let current = state.structure_catalog(&id, table.clone()).await.unwrap();
    assert_eq!(current.columns.len(), 3);
    assert!(current
        .indexes
        .iter()
        .any(|i| i.name == "note_idx" && i.unique && i.valid));
    let session = state.session(&id).await.unwrap();
    // Reject existing NULLs atomically, then exercise both directions on quoted identifiers.
    session
        .client
        .batch_execute(&format!(
            "INSERT INTO {} (note) VALUES (NULL)",
            qualified(&table)
        ))
        .await
        .unwrap();
    let nullability = |name: &str, nullable| {
        let mut request = operation(StructureAction::SetNullable {
            name: name.into(),
            nullable,
        });
        request.confirmation = Some(format!("{schema}.{}.{name}", table.name));
        request
    };
    let error = state
        .structure_operation(nullability("note", false))
        .await
        .unwrap_err();
    assert!(error.contains("23502"));
    assert!(
        state
            .structure_catalog(&id, table.clone())
            .await
            .unwrap()
            .columns
            .iter()
            .find(|c| c.name == "note")
            .unwrap()
            .nullable
    );
    assert_eq!(
        session
            .client
            .query_one(
                &format!(
                    "SELECT count(*) FROM {} WHERE note IS NULL",
                    qualified(&table)
                ),
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    session
        .client
        .batch_execute(&format!("UPDATE {} SET note='kept'", qualified(&table)))
        .await
        .unwrap();
    state
        .structure_operation(nullability("note", false))
        .await
        .unwrap();
    assert!(
        !state
            .structure_catalog(&id, table.clone())
            .await
            .unwrap()
            .columns
            .iter()
            .find(|c| c.name == "note")
            .unwrap()
            .nullable
    );
    state
        .structure_operation(nullability("note", true))
        .await
        .unwrap();
    assert!(
        state
            .structure_catalog(&id, table.clone())
            .await
            .unwrap()
            .columns
            .iter()
            .find(|c| c.name == "note")
            .unwrap()
            .nullable
    );
    assert!(state
        .structure_operation(nullability("id", true))
        .await
        .is_err());
    let mut identity = column("sequence");
    identity.data_type.kind = TypeKind::Integer;
    identity.identity = true;
    identity.nullable = false;
    state
        .structure_operation(operation(StructureAction::AddColumn { column: identity }))
        .await
        .unwrap();
    assert!(state
        .structure_operation(nullability("sequence", true))
        .await
        .is_err());
    state
        .structure_operation(operation(StructureAction::AddColumn {
            column: column("nullable\"quoted"),
        }))
        .await
        .unwrap();
    session
        .client
        .batch_execute(&format!(
            "UPDATE {} SET \"nullable\"\"quoted\"='kept'",
            qualified(&table)
        ))
        .await
        .unwrap();
    state
        .structure_operation(nullability("nullable\"quoted", false))
        .await
        .unwrap();
    let mut drop_quoted = operation(StructureAction::DropColumn {
        name: "nullable\"quoted".into(),
    });
    drop_quoted.confirmation = Some(format!("{schema}.{}.nullable\"quoted", table.name));
    state.structure_operation(drop_quoted).await.unwrap();
    session.client.batch_execute(&format!("CREATE TABLE {}.child (parent integer REFERENCES {}(id)); CREATE VIEW {}.dependent AS SELECT renamed FROM {}; CREATE ROLE structure_reader_{}",quote_ident(&schema),qualified(&table),quote_ident(&schema),qualified(&table),std::process::id())).await.unwrap();
    let current = state.structure_catalog(&id, table.clone()).await.unwrap();
    assert!(current.constraints.iter().any(|c| c.kind == "f"
        && c.table == "child"
        && c.referenced_table.as_deref() == Some(table.name.as_str())));
    let mut drop = operation(StructureAction::DropColumn {
        name: "renamed".into(),
    });
    drop.confirmation = Some(format!("{schema}.{}.renamed", table.name));
    assert!(state.structure_operation(drop.clone()).await.is_err()); // external dependency + RESTRICT
    session
        .client
        .batch_execute(&format!("DROP VIEW {}.dependent", quote_ident(&schema)))
        .await
        .unwrap();
    let mut index_drop = operation(StructureAction::DropIndex {
        name: "note_idx".into(),
    });
    index_drop.confirmation = Some(format!("{schema}.note_idx"));
    state.structure_operation(index_drop).await.unwrap();
    state.structure_operation(drop).await.unwrap();
    // Type conversion uses assignment casts only; a failed narrowing preserves data and metadata.
    let alter = |action| {
        let name = match &action {
            StructureAction::SetColumnType { name, .. }
            | StructureAction::SetColumnDefault { name, .. }
            | StructureAction::DropColumnDefault { name } => name,
            _ => unreachable!(),
        };
        let mut request = operation(action.clone());
        request.confirmation = Some(format!("{schema}.{}.{name}", table.name));
        request
    };
    let mut ty = column("note").data_type;
    ty.kind = TypeKind::Varchar;
    ty.length = Some(20);
    state
        .structure_operation(alter(StructureAction::SetColumnType {
            name: "note".into(),
            data_type: ty.clone(),
        }))
        .await
        .unwrap();
    ty.length = Some(2);
    assert!(state
        .structure_operation(alter(StructureAction::SetColumnType {
            name: "note".into(),
            data_type: ty
        }))
        .await
        .is_err());
    let columns = state
        .structure_catalog(&id, table.clone())
        .await
        .unwrap()
        .columns;
    assert_eq!(
        columns.iter().find(|c| c.name == "note").unwrap().data_type,
        "character varying(20)"
    );
    assert_eq!(
        session
            .client
            .query_one(
                &format!("SELECT note FROM {} LIMIT 1", qualified(&table)),
                &[]
            )
            .await
            .unwrap()
            .get::<_, String>(0),
        "kept"
    );
    let mut ty = column("note").data_type;
    ty.kind = TypeKind::Integer;
    assert!(state
        .structure_operation(alter(StructureAction::SetColumnType {
            name: "note".into(),
            data_type: ty
        }))
        .await
        .is_err());
    state
        .structure_operation(alter(StructureAction::SetColumnType {
            name: "note".into(),
            data_type: column("note").data_type,
        }))
        .await
        .unwrap();
    // A dependent view prevents conversion; neither the view nor column is removed.
    session
        .client
        .batch_execute(&format!(
            "CREATE VIEW {}.note_view AS SELECT note FROM {}",
            quote_ident(&schema),
            qualified(&table)
        ))
        .await
        .unwrap();
    let mut ty = column("note").data_type;
    ty.kind = TypeKind::Varchar;
    ty.length = Some(100);
    assert!(state
        .structure_operation(alter(StructureAction::SetColumnType {
            name: "note".into(),
            data_type: ty
        }))
        .await
        .is_err());
    session
        .client
        .batch_execute(&format!("DROP VIEW {}.note_view", quote_ident(&schema)))
        .await
        .unwrap();
    // Literal quoting must not interpret SQL or depend on the session string setting.
    let literal = "x\\'; SELECT 1; --\n雪";
    for setting in ["off", "on"] {
        session
            .client
            .batch_execute(&format!("SET standard_conforming_strings={setting}"))
            .await
            .unwrap();
        state
            .structure_operation(alter(StructureAction::SetColumnDefault {
                name: "note".into(),
                value: ColumnDefault::Literal {
                    value: literal.into(),
                },
            }))
            .await
            .unwrap();
        let row = session
            .client
            .query_one(
                &format!(
                    "INSERT INTO {} DEFAULT VALUES RETURNING note",
                    qualified(&table)
                ),
                &[],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, String>(0), literal);
    }
    assert_eq!(
        session
            .client
            .query_one(
                &format!("SELECT note FROM {} WHERE id=1", qualified(&table)),
                &[]
            )
            .await
            .unwrap()
            .get::<_, String>(0),
        "kept"
    );
    for literal in ["", "NULL"] {
        state
            .structure_operation(alter(StructureAction::SetColumnDefault {
                name: "note".into(),
                value: ColumnDefault::Literal {
                    value: literal.into(),
                },
            }))
            .await
            .unwrap();
        assert_eq!(
            session
                .client
                .query_one(
                    &format!(
                        "INSERT INTO {} DEFAULT VALUES RETURNING note",
                        qualified(&table)
                    ),
                    &[]
                )
                .await
                .unwrap()
                .get::<_, String>(0),
            literal
        );
    }
    for action in [
        StructureAction::SetColumnDefault {
            name: "note".into(),
            value: ColumnDefault::Null,
        },
        StructureAction::DropColumnDefault {
            name: "note".into(),
        },
    ] {
        state.structure_operation(alter(action)).await.unwrap();
        assert!(session
            .client
            .query_one(
                &format!(
                    "INSERT INTO {} DEFAULT VALUES RETURNING note",
                    qualified(&table)
                ),
                &[]
            )
            .await
            .unwrap()
            .get::<_, Option<String>>(0)
            .is_none());
    }
    for (name, kind, value, expression) in [
        (
            "created_day",
            TypeKind::Date,
            ColumnDefault::CurrentDate,
            "created_day=CURRENT_DATE",
        ),
        (
            "created_at",
            TypeKind::Timestamptz,
            ColumnDefault::CurrentTimestamp,
            "created_at IS NOT NULL AND created_at<=CURRENT_TIMESTAMP",
        ),
    ] {
        let mut c = column(name);
        c.data_type.kind = kind;
        state
            .structure_operation(operation(StructureAction::AddColumn { column: c }))
            .await
            .unwrap();
        state
            .structure_operation(alter(StructureAction::SetColumnDefault {
                name: name.into(),
                value,
            }))
            .await
            .unwrap();
        assert!(session
            .client
            .query_one(
                &format!(
                    "INSERT INTO {} DEFAULT VALUES RETURNING {expression}",
                    qualified(&table)
                ),
                &[]
            )
            .await
            .unwrap()
            .get::<_, bool>(0));
    }
    // Invalid typed defaults fail atomically, and generated/identity guards run in the backend.
    let before = state
        .structure_catalog(&id, table.clone())
        .await
        .unwrap()
        .columns
        .into_iter()
        .find(|c| c.name == "created_day")
        .unwrap()
        .default_value;
    assert!(state
        .structure_operation(alter(StructureAction::SetColumnDefault {
            name: "created_day".into(),
            value: ColumnDefault::Literal {
                value: "not a date".into()
            }
        }))
        .await
        .is_err());
    assert_eq!(
        state
            .structure_catalog(&id, table.clone())
            .await
            .unwrap()
            .columns
            .into_iter()
            .find(|c| c.name == "created_day")
            .unwrap()
            .default_value,
        before
    );
    session
        .client
        .batch_execute(&format!(
            "ALTER TABLE {} ADD COLUMN computed integer GENERATED ALWAYS AS (id::integer+1) STORED",
            qualified(&table)
        ))
        .await
        .unwrap();
    for name in ["sequence", "computed"] {
        for action in [
            StructureAction::SetColumnType {
                name: name.into(),
                data_type: column(name).data_type,
            },
            StructureAction::SetColumnDefault {
                name: name.into(),
                value: ColumnDefault::Null,
            },
            StructureAction::DropColumnDefault { name: name.into() },
        ] {
            assert!(state
                .structure_operation(alter(action))
                .await
                .unwrap_err()
                .contains("desde SQL"));
        }
    }
    // Check a role that can inspect but cannot alter the table; server checks actual permissions.
    let role = format!("structure_reader_{}", std::process::id());
    session
        .client
        .batch_execute(&format!(
            "GRANT USAGE ON SCHEMA {} TO {}; SET ROLE {}",
            quote_ident(&schema),
            quote_ident(&role),
            quote_ident(&role)
        ))
        .await
        .unwrap();
    assert!(
        !state
            .structure_catalog(&id, table.clone())
            .await
            .unwrap()
            .editable
    );
    let error = state
        .structure_operation(operation(StructureAction::AddColumn {
            column: column("forbidden"),
        }))
        .await
        .unwrap_err();
    assert!(error.contains("42501"));
    assert!(!error.contains(&table.name));
    let error = state
        .structure_operation(nullability("note", false))
        .await
        .unwrap_err();
    assert!(error.contains("42501"));
    for action in [
        StructureAction::SetColumnType {
            name: "note".into(),
            data_type: column("note").data_type,
        },
        StructureAction::SetColumnDefault {
            name: "note".into(),
            value: ColumnDefault::Null,
        },
        StructureAction::DropColumnDefault {
            name: "note".into(),
        },
    ] {
        assert!(state
            .structure_operation(alter(action))
            .await
            .unwrap_err()
            .contains("42501"));
    }
    session
        .client
        .batch_execute(&format!(
            "RESET ROLE; DROP SCHEMA {} CASCADE; DROP ROLE {}",
            quote_ident(&schema),
            quote_ident(&role)
        ))
        .await
        .unwrap();
    state.disconnect(&id).await.unwrap();
}
