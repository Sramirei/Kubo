use super::*;
use crate::mysql::data::Cell;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

fn input<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

#[test]
fn accepts_only_literal_loopback_and_quotes_identifiers() {
    assert_eq!(loopback("LocalHost").unwrap(), "127.0.0.1");
    assert_eq!(loopback("::1").unwrap(), "::1");
    assert!(loopback("localhost.example.org").is_err());
    assert!(loopback("mysql://user@localhost/db").is_err());
    assert_eq!(identifier("a`b").unwrap(), "`a``b`");
    assert!(identifier("bad\0name").is_err());
    assert!(writable_database("MYSQL").is_err());
}

async fn query(state: &State, id: &str, name: &str, sql: &str, timeout: u64) -> QueryOutcome {
    state
        .execute(input(
            json!({"connectionId": id, "operationId": name, "sql": sql, "timeoutSeconds": timeout,
        "database": "kubo_qa"}),
        ))
        .await
        .unwrap()
}

fn complete(outcome: QueryOutcome) -> Vec<query::QueryResult> {
    assert_eq!(outcome.status, "completed", "{:?}", outcome.error);
    outcome.results
}

#[tokio::test]
#[ignore = "use node scripts/test-mysql.mjs for the disposable MariaDB instance"]
async fn mysql_mariadb_roundtrip() {
    assert_eq!(
        std::env::var("KUBO_TEST_MARIADB_ISOLATED").as_deref(),
        Ok("1")
    );
    let port = std::env::var("KUBO_TEST_MARIADB_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let password = std::env::var("KUBO_TEST_MARIADB_SECRET").unwrap();
    let state = State::default();
    let connected = state
        .connect(ConnectionInput {
            name: "QA".into(),
            host: "127.0.0.1".into(),
            port,
            user: "kuboqa".into(),
            password,
            database: "kubo_qa".into(),
        })
        .await
        .unwrap();
    assert_eq!(connected.product, "MariaDB");
    println!("Validated {}", connected.version);
    let id = &connected.id;
    let objects = complete(query(&state, id, "setup", r#"
        CREATE TABLE parent (id BIGINT UNSIGNED PRIMARY KEY, note VARCHAR(160) NULL, amount DECIMAL(38,10), bytes VARBINARY(32), label VARCHAR(20) DEFAULT 'a''b', at DATETIME(6)) ENGINE=InnoDB;
        CREATE TABLE child (part INT NOT NULL, id BIGINT UNSIGNED NOT NULL, PRIMARY KEY (part,id), CONSTRAINT fk_child_parent FOREIGN KEY (id) REFERENCES parent (id)) ENGINE=InnoDB;
        CREATE TABLE no_key (value VARCHAR(32)) ENGINE=InnoDB;
        CREATE TABLE csv_copy LIKE parent;
        CREATE VIEW parent_view AS SELECT id FROM parent;
        INSERT INTO parent (id,note,amount,bytes,at) VALUES (18446744073709551615, 'ñ', 1234567890123456789012345678.0123456789, 0x00ff, '2026-11-28 10:11:12.000001'), (18446744073709551614, NULL, 0.0100000000, 0xab, NULL);
        INSERT INTO child VALUES (1,18446744073709551614);
        SELECT note FROM parent WHERE note IS NOT NULL;
    "#, 10).await);
    assert_eq!(objects.len(), 8);
    assert_eq!(objects[5].affected_rows, "2");
    assert_eq!(objects[7].rows, vec![vec![Cell::Text("ñ".into())]]);
    let catalog = state.catalog(id).await.unwrap();
    let qa = catalog.iter().find(|db| db.name == "kubo_qa").unwrap();
    assert!(qa
        .tables
        .iter()
        .any(|table| table.name == "parent_view" && table.kind == "VIEW"));
    let table = TableRef {
        database: "kubo_qa".into(),
        name: "parent".into(),
    };
    let structure = state.describe(id, table.clone()).await.unwrap();
    assert!(structure.editable);
    assert_eq!(structure.primary_key, ["id"]);

    let page: Page = state
        .read(input(json!({
            "connectionId": id, "table": &table, "offset": 0, "limit": 1
        })))
        .await
        .unwrap();
    assert_eq!(
        page.rows[0][0],
        Cell::Unsigned("18446744073709551614".into())
    );
    assert_eq!(page.rows[0][1], Cell::Null);
    assert_eq!(page.next_offset, Some(1));
    let next = state
        .read(input(json!({
            "connectionId": id, "table": &table, "offset": 1, "limit": 1
        })))
        .await
        .unwrap();
    assert_eq!(
        next.rows[0][0],
        Cell::Unsigned("18446744073709551615".into())
    );
    assert_eq!(
        next.rows[0][2],
        Cell::Decimal("1234567890123456789012345678.0123456789".into())
    );
    assert_eq!(next.rows[0][3], Cell::Binary("00ff".into()));
    assert_eq!(
        next.rows[0][5],
        Cell::Temporal("2026-11-28 10:11:12.000001".into())
    );
    assert_eq!(next.next_offset, None);
    let original = next
        .structure
        .columns
        .iter()
        .map(|column| column.name.clone())
        .zip(next.rows[0].clone())
        .collect::<std::collections::BTreeMap<_, _>>();
    let mutation = |value| input(json!({ "connectionId": id, "table": &table, "action": value }));
    assert_eq!(
        state
            .mutate(mutation(json!({ "kind": "update", "original": original,
                "values": { "note": { "kind": "text", "value": "\\N" } }
            })))
            .await
            .unwrap(),
        1
    );
    assert!(state
        .mutate(mutation(
            json!({ "kind": "delete", "original": original, "confirmation": "kubo_qa.parent" })
        ))
        .await
        .unwrap_err()
        .contains("cambió"));
    let protected = state.mutate(input(json!({
        "connectionId": id, "table": {"database":"kubo_qa","name":"no_key"},
        "action":{"kind":"delete","original":{"value":{"kind":"null"}},"confirmation":"kubo_qa.no_key"}
    }))).await;
    assert!(protected.unwrap_err().contains("clave primaria"));

    let export = tempfile::tempdir().unwrap();
    let csv_path = export.path().join("table.csv");
    let backup_path = export.path().join("backup.jsonl");
    assert_eq!(
        state
            .export_csv(id, "csv-export", table.clone(), &csv_path)
            .await
            .unwrap(),
        2
    );
    assert!(state
        .export_csv(id, "csv-no-clobber", table.clone(), &csv_path)
        .await
        .unwrap_err()
        .contains("Ya existe"));
    let target = TableRef {
        database: "kubo_qa".into(),
        name: "csv_copy".into(),
    };
    assert_eq!(
        state
            .import_csv(id, "csv-import", target.clone(), &csv_path)
            .await
            .unwrap(),
        2
    );
    let copied = complete(
        query(
            &state,
            id,
            "csv",
            "SELECT note, HEX(bytes), amount FROM csv_copy ORDER BY id;",
            5,
        )
        .await,
    );
    assert_eq!(copied[0].rows[1][0], Cell::Text("\\N".into()));
    assert_eq!(
        copied[0].rows[1][2],
        Cell::Decimal("1234567890123456789012345678.0123456789".into())
    );

    complete(
        query(
            &state,
            id,
            "objects",
            r#"
        CREATE FUNCTION qa_zero() RETURNS INT DETERMINISTIC RETURN 0;
        CREATE PROCEDURE qa_notes() BEGIN SELECT COUNT(*) FROM kubo_qa.parent; END;
        CREATE VIEW a_view AS SELECT id FROM kubo_qa.parent_view;
        CREATE TRIGGER qa_trigger BEFORE INSERT ON kubo_qa.parent FOR EACH ROW
          BEGIN
            IF NEW.id = 3 THEN
              INSERT INTO kubo_qa.no_key VALUES ('trigger; literal kubo_qa.no_key');
            END IF;
          END;
        CREATE EVENT qa_event ON SCHEDULE EVERY 1 HOUR STARTS CURRENT_TIMESTAMP + INTERVAL 1 HOUR
          ON COMPLETION PRESERVE ENABLE DO UPDATE kubo_qa.parent SET note = 'event';
    "#,
            10,
        )
        .await,
    );
    assert_eq!(
        state
            .backup(id, "backup", "kubo_qa", &backup_path)
            .await
            .unwrap(),
        5
    );
    let saved = std::fs::read_to_string(&backup_path).unwrap();
    let metadata: Value = serde_json::from_str(saved.lines().next().unwrap()).unwrap();
    assert_eq!(metadata["format"], "kubo-mysql-v2");
    assert_eq!(metadata["objects"].as_array().unwrap().len(), 6);
    assert!(state
        .restore(
            id,
            "restore-no-confirm",
            "kubo_restored",
            "wrong",
            &backup_path
        )
        .await
        .is_err());
    assert!(state
        .restore(id, "restore-no-clobber", "kubo_qa", "kubo_qa", &backup_path)
        .await
        .is_err());
    assert_eq!(
        state
            .restore(
                id,
                "restore",
                "kubo_restored",
                "kubo_restored",
                &backup_path
            )
            .await
            .unwrap(),
        5
    );
    let restored = complete(
        query(
            &state,
            id,
            "restored",
            "SELECT note, label FROM kubo_restored.parent ORDER BY id;",
            5,
        )
        .await,
    );
    assert_eq!(
        restored[0].rows[1],
        vec![Cell::Text("\\N".into()), Cell::Text("a'b".into())]
    );

    let program_metadata = complete(query(&state, id, "restored-programs", r#"
        SELECT COUNT(*) FROM kubo_restored.a_view;
        SELECT kubo_restored.qa_zero();
        CALL kubo_restored.qa_notes();
        SELECT STATUS FROM information_schema.EVENTS WHERE EVENT_SCHEMA='kubo_restored' AND EVENT_NAME='qa_event';
        INSERT INTO kubo_restored.parent(id) VALUES (3);
        SELECT value FROM kubo_restored.no_key;
        SELECT COUNT(*) FROM kubo_qa.no_key;
    "#, 10).await);
    let representation = |cell: &Cell| serde_json::to_value(cell).unwrap()["value"].clone();
    assert_eq!(representation(&program_metadata[0].rows[0][0]), "2");
    assert_eq!(representation(&program_metadata[1].rows[0][0]), "0");
    assert_eq!(representation(&program_metadata[2].rows[0][0]), "2");
    assert!(program_metadata
        .iter()
        .any(|set| set.rows == [vec![Cell::Text("DISABLED".into())]]));
    assert!(program_metadata
        .iter()
        .any(|set| set.rows == [vec![Cell::Text("trigger; literal kubo_qa.no_key".into())]]));
    assert_eq!(
        representation(&program_metadata.last().unwrap().rows[0][0]),
        "0"
    );

    let rejected_path = export.path().join("outside.jsonl");
    complete(
        query(
            &state,
            id,
            "outside",
            r#"
      CREATE DATABASE kubo_outside;
      CREATE TABLE kubo_outside.marker (val INT);
      INSERT INTO kubo_outside.marker VALUES (1);
      CREATE VIEW outside_view AS SELECT val FROM kubo_outside.marker;
    "#,
            5,
        )
        .await,
    );
    assert!(state
        .backup(id, "reject-outside", "kubo_qa", &rejected_path)
        .await
        .unwrap_err()
        .contains("otra base"));
    assert!(!rejected_path.exists());

    let timeout = query(&state, id, "timeout", "SELECT SLEEP(20);", 1).await;
    assert_eq!(timeout.status, "timeout", "{:?}", timeout.error);
    let pending = query(&state, id, "cancel-me", "SELECT SLEEP(20);", 30);
    let cancel = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        state.cancel(id, "different").await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        state.cancel(id, "cancel-me").await.unwrap();
    };
    let (cancelled, ()) = tokio::join!(pending, cancel);
    assert_eq!(cancelled.status, "cancelled", "{:?}", cancelled.error);
    assert!(cancelled.elapsed_ms >= 390);
    complete(query(&state, id, "after-cancel", "SELECT 1;", 3).await);

    let cancelled_path = export.path().join("cancelled.csv");
    let _reservation = state.reserve_transfer(id, "picker-cancel").await.unwrap();
    state.cancel_transfer(id, "picker-cancel").await.unwrap();
    assert!(state
        .export_csv(id, "picker-cancel", table.clone(), &cancelled_path)
        .await
        .unwrap_err()
        .contains("canceló"));
    assert!(!cancelled_path.exists());

    complete(
        query(
            &state,
            id,
            "slow-trigger",
            r#"
        CREATE TRIGGER slow_restore BEFORE INSERT ON csv_copy FOR EACH ROW
        BEGIN IF NEW.id = 0 THEN DO SLEEP(20); END IF; END;
    "#,
            5,
        )
        .await,
    );
    let cancellation_source = export.path().join("cancel-source.csv");
    std::fs::write(&cancellation_source, "id,note\n1,first\n0,slow\n").unwrap();
    let work = state.import_csv(id, "active-import", target, &cancellation_source);
    let cancel = async {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let status = state.transfer_status(id, "active-import").await.unwrap();
                if status.is_some_and(|status| serde_json::to_value(status).unwrap()["rows"] == "1")
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        })
        .await
        .unwrap();
        state.cancel_transfer(id, "picker-cancel").await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        state.cancel_transfer(id, "active-import").await.unwrap();
    };
    let (result, ()) = tokio::join!(work, cancel);
    assert!(result.unwrap_err().contains("canceló"));
    let remaining = complete(
        query(
            &state,
            id,
            "import-rolled-back",
            "SELECT COUNT(*) FROM csv_copy WHERE id IN (0,1)",
            5,
        )
        .await,
    );
    assert_eq!(representation(&remaining[0].rows[0][0]), "0");

    let ddl = |confirmation: &str| {
        input(json!({
            "connectionId": id, "database": "kubo_qa", "action": { "kind": "createTable", "name": "new object" }, "confirmation": confirmation
        }))
    };
    assert!(state.ddl(ddl("wrong")).await.is_err());
    state.ddl(ddl("kubo_qa.new object")).await.unwrap();
    state.disconnect(id).await.unwrap();
    assert!(state.catalog(id).await.is_err());
}
