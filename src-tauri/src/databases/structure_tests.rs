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
