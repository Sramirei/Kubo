use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

use rusqlite::Connection;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::{ConnectionInfo, State, TransferJob};

fn fixture() -> (TempDir, State, ConnectionInfo) {
    let directory = tempfile::tempdir().unwrap();
    let state = State::default();
    let info = state.create(&directory.path().join("work.sqlite")).unwrap();
    (directory, state, info)
}

fn transfer(state: &State) -> TransferJob {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    state
        .start_transfer(&format!(
            "transfer-{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
        .unwrap()
}

fn input<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn wire(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn execute(state: &State, info: &ConnectionInfo, sql: &str) -> Value {
    wire(
        state
            .execute(input(json!({
                "id":info.id,"operationId":"test-query","sql":sql,"timeoutSeconds":5,
                "schemaOnly":false,"confirmation":info.path
            })))
            .unwrap(),
    )
}

fn page(state: &State, info: &ConnectionInfo, name: &str) -> Value {
    wire(
        state.read(input(json!({
            "id":info.id,"object":name,"limit":20,"offset":0,"filter":null,"sort":null,"descending":false
        }))).unwrap(),
    )
}

#[test]
fn opens_distinct_modes_and_profiles_without_recreating_an_existing_database() {
    let (directory, state, info) = fixture();
    let config = directory.path().join("config");
    let path = Path::new(&info.path);
    assert!(state.catalog(&info.id).unwrap().is_empty());
    assert!(state.create(path).err().unwrap().contains("ya existe"));
    let same = state.open(path, false).unwrap();
    assert_eq!(info.id, same.id);
    let read_only = state.open(path, true).unwrap();
    assert_ne!(info.id, read_only.id);
    assert!(read_only.read_only);
    let profile = wire(state.save_profile(&config, &read_only.id).unwrap());
    let profile_id = profile["id"].as_str().unwrap();
    assert_eq!(
        wire(state.save_profile(&config, &read_only.id).unwrap()),
        profile
    );
    assert!(!fs::read_to_string(config.join("sqlite-profiles.json"))
        .unwrap()
        .contains("password"));
    state.disconnect(&read_only.id).unwrap();
    let fresh = State::default();
    assert!(fresh.open_profile(&config, profile_id).unwrap().read_only);
    fresh.remove_profile(&config, profile_id).unwrap();
    assert!(fresh.profiles(&config).unwrap().is_empty());
    assert!(path.exists());
}

#[test]
fn preserves_sqlite_storage_classes_and_explores_metadata() {
    let (_directory, state, info) = fixture();
    execute(
        &state,
        &info,
        r#"
        CREATE TABLE parent (id INTEGER PRIMARY KEY);
        CREATE TABLE "kids""group" (
            id TEXT COLLATE NOCASE, part INTEGER,
            parent INTEGER REFERENCES parent(id) ON DELETE RESTRICT,
            val, note TEXT DEFAULT '', computed TEXT GENERATED ALWAYS AS (note || ':g') STORED,
            PRIMARY KEY (id, part)
        ) WITHOUT ROWID;
        CREATE INDEX idx_expr ON "kids""group"((length(note)) DESC) WHERE note <> '';
        CREATE VIEW example_view AS SELECT * FROM "kids""group";
        CREATE TRIGGER audit AFTER INSERT ON "kids""group" BEGIN
            SELECT length(new.note);
            SELECT length(new.id);
        END;
        INSERT INTO "kids""group" (id, part, val, note) VALUES
            ('a', 9223372036854775807, X'00ff', ''), ('b', -9223372036854775808, NULL, 'mañana🧪'),
            ('c', 3, CAST(X'FF00' AS TEXT), 'dos'), ('d', 4, 0.3333333333333333, 'tres');
    "#,
    );
    let objects = wire(state.catalog(&info.id).unwrap());
    assert_eq!(objects[0]["kind"], "view");
    assert_eq!(objects[1]["name"], "kids\"group");
    assert_eq!(objects[1]["withoutRowid"], true);
    let structure = wire(state.describe(&info.id, "kids\"group").unwrap());
    assert_eq!(structure["columns"][5]["hidden"], 3);
    assert_eq!(structure["foreignKeys"][0]["referenceTable"], "parent");
    assert_eq!(structure["foreignKeys"][0]["onDelete"], "RESTRICT");
    assert_eq!(structure["indexes"][0]["partial"], true);
    assert_eq!(structure["indexes"][0]["columns"][0]["position"], -2);
    assert_eq!(structure["triggers"][0]["name"], "audit");
    let data = page(&state, &info, "kids\"group");
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(
        rows[0][1],
        json!({"kind":"integer","value":"9223372036854775807"})
    );
    assert_eq!(rows[0][3], json!({"kind":"blob","value":"00ff"}));
    assert_eq!(rows[0][4], json!({"kind":"text","value":""}));
    assert_eq!(
        rows[1][1],
        json!({"kind":"integer","value":"-9223372036854775808"})
    );
    assert_eq!(rows[1][3], json!({"kind":"null"}));
    assert_eq!(rows[1][4], json!({"kind":"text","value":"mañana🧪"}));
    assert_eq!(rows[2][3], json!({"kind":"textBytes","value":"ff00"}));
    assert_eq!(
        rows[3][3],
        json!({"kind":"real","value":"0.3333333333333333"})
    );
}

#[test]
fn performs_optimistic_mutation_with_composite_keys_and_current_values() {
    let (_directory, state, info) = fixture();
    execute(&state, &info, "CREATE TABLE items (a TEXT COLLATE NOCASE, b INT, v TEXT COLLATE NOCASE, PRIMARY KEY(a,b));
        INSERT INTO items VALUES ('A',1,'Foo'),('A',2,'Bar'),('B',NULL,'Legacy');
        CREATE TABLE no_pk(value);");
    let original = page(&state, &info, "items");
    let schema = &original["schemaVersion"];
    let rows = original["rows"].as_array().unwrap();
    let external = Connection::open(&info.path).unwrap();
    external
        .execute("UPDATE items SET v = 'foo' WHERE b = 1", [])
        .unwrap();
    let change = |row: &Value, value: &str| {
        input(json!({
            "id":info.id,"object":"items","action":"update","original":row,"schemaVersion":schema,
            "values":{"v":{"kind":"text","value":value}}
        }))
    };
    assert!(state
        .mutate(change(&rows[0], "Overwrite"))
        .unwrap_err()
        .contains("fila cambió"));
    assert!(state
        .mutate(change(&rows[2], "Overwrite"))
        .unwrap_err()
        .contains("clave primaria"));
    let current = page(&state, &info, "items");
    assert_eq!(
        state
            .mutate(change(&current["rows"][0], "guardado"))
            .unwrap(),
        1
    );
    assert_eq!(
        external
            .query_row("SELECT v FROM items WHERE b=1", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "guardado"
    );

    let delete = |confirmation| {
        input(json!({
            "id":info.id,"object":"items","action":"delete","original":current["rows"][1],
            "schemaVersion":schema,"confirmation":confirmation
        }))
    };
    assert!(state
        .mutate(delete("no_pk"))
        .unwrap_err()
        .contains("Confirma"));
    assert_eq!(state.mutate(delete("items")).unwrap(), 1);
    assert_eq!(
        external
            .query_row("SELECT count(*) FROM items", [], |row| row.get::<_, i32>(0))
            .unwrap(),
        2
    );
    external
        .execute("ALTER TABLE items ADD COLUMN extra", [])
        .unwrap();
    assert!(state
        .mutate(change(&current["rows"][0], "stale schema"))
        .unwrap_err()
        .contains("estructura cambió"));
    let inserted = state.mutate(input(json!({
        "id":info.id,"object":"items","action":"insert","schemaVersion":page(&state,&info,"items")["schemaVersion"],
        "values":{"a":{"kind":"text","value":"z"},"b":{"kind":"integer","value":"9223372036854775807"},"v":{"kind":"text","value":""}}
    }))).unwrap();
    assert_eq!(inserted, 1);
}

#[test]
fn pages_in_order_with_bound_filter_values_and_no_skipped_rows() {
    let (_directory, state, info) = fixture();
    execute(
        &state,
        &info,
        "CREATE TABLE items (value TEXT, order_key INT); INSERT INTO items VALUES
        ('x'' or 1=1 --',4),('x'' or 1=1 --',2),('y',1),('x'' or 1=1 --',3);",
    );
    let load = |offset: u32| {
        wire(state.read(input(json!({
        "id":info.id,"object":"items","offset":offset,"limit":2,"sort":"order_key","descending":true,
        "filter":"' OR 1=1 --"
    }))).unwrap())
    };
    let first = load(0);
    assert_eq!(first["rows"][0][1]["value"], "4");
    assert_eq!(first["rows"][1][1]["value"], "3");
    assert_eq!(first["nextOffset"], 2);
    let second = load(2);
    assert_eq!(second["rows"][0][1]["value"], "2");
    assert_eq!(second["nextOffset"], Value::Null);
}

#[test]
fn executes_real_sql_batches_and_rolls_back_on_a_late_error() {
    let (_directory, state, info) = fixture();
    let result = execute(
        &state,
        &info,
        "CREATE TABLE changes(id INTEGER PRIMARY KEY); INSERT INTO changes
        VALUES (1),(2) RETURNING id; SELECT 'semi;colon'; SELECT count(*) FROM changes;",
    );
    assert_eq!(result["statements"][1]["affectedRows"], 2);
    assert_eq!(result["statements"][1]["rows"][1][0]["value"], "2");
    assert_eq!(result["statements"][2]["rows"][0][0]["value"], "semi;colon");
    let try_sql = |sql, schema_only, path: &str| {
        state.execute(input(json!({
        "id":info.id,"operationId":"late","sql":sql,"timeoutSeconds":2,"schemaOnly":schema_only,"confirmation":path
    })))
    };
    let error = try_sql(
        "ALTER TABLE changes ADD COLUMN n; INSERT INTO missing VALUES (1);",
        false,
        &info.path,
    )
    .err()
    .unwrap();
    assert!(error.contains("Sentencia 2"));
    assert_eq!(
        wire(state.describe(&info.id, "changes").unwrap())["columns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(try_sql("DROP TABLE changes;", true, "other.sqlite").is_err());
    assert!(try_sql(
        "ALTER TABLE changes ADD COLUMN n; DELETE FROM changes;",
        true,
        &info.path
    )
    .is_err());
    assert!(try_sql("DELETE FROM changes;", true, &info.path).is_err());
    assert!(try_sql(
        "ALTER TABLE main.changes ADD COLUMN n TEXT DEFAULT 'ñ';",
        true,
        &info.path
    )
    .is_ok());
    assert_eq!(page(&state, &info, "changes")["rows"][0][1]["value"], "ñ");
    let capped = execute(&state, &info, "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i < 300) SELECT i FROM n;");
    assert_eq!(
        capped["statements"][0]["rows"].as_array().unwrap().len(),
        200
    );
    assert_eq!(capped["statements"][0]["truncated"], true);
}

#[test]
fn applies_every_visual_ddl_shape_to_the_selected_file() {
    let (_directory, state, info) = fixture();
    for sql in [
        "CREATE TABLE main.items (id INTEGER PRIMARY KEY, title TEXT);",
        "ALTER TABLE main.items RENAME TO records;",
        "ALTER TABLE main.records RENAME COLUMN title TO label;",
        "ALTER TABLE main.records ADD COLUMN extra TEXT;",
        "CREATE INDEX main.by_label ON records(label);",
        "CREATE VIEW main.visible AS SELECT id, label FROM records;",
        "CREATE TRIGGER main.record_insert AFTER INSERT ON records BEGIN SELECT new.id; END;",
        "DROP INDEX main.by_label;",
        "DROP TRIGGER main.record_insert;",
        "ALTER TABLE main.records DROP COLUMN extra;",
        "DROP VIEW main.visible;",
        "DROP TABLE main.records;",
    ] {
        let result = state.execute(input(json!({
            "id": info.id, "operationId": "visual-ddl", "sql": sql,
            "timeoutSeconds": 2, "schemaOnly": true, "confirmation": info.path
        })));
        assert!(result.is_ok(), "{sql} → {:?}", result.err());
    }
    assert!(state.catalog(&info.id).unwrap().is_empty());
}

#[test]
fn blocks_file_access_from_sql_and_keeps_the_session_usable() {
    let (directory, state, info) = fixture();
    execute(&state, &info, "CREATE TABLE data(value);");
    let file = directory.path().join("not-created.sqlite");
    let attach = format!("ATTACH DATABASE '{}' AS secondary;", file.display());
    let vacuum = format!("VACUUM INTO '{}';", file.display());
    for statement in [
        attach.as_str(),
        vacuum.as_str(),
        "PRAGMA foreign_keys=0;",
        "BEGIN;",
        "SAVEPOINT x;",
    ] {
        assert!(
            state
                .execute(input(json!({
                    "id":info.id,"operationId":"blocked","sql":statement,"timeoutSeconds":2,
                    "schemaOnly":false,"confirmation":info.path
                })))
                .is_err(),
            "unexpected permitted statement {statement}"
        );
    }
    assert!(!file.exists());
    let read_only = state.open(Path::new(&info.path), true).unwrap();
    assert!(state.execute(input(json!({
        "id":read_only.id,"operationId":"readonly","sql":"INSERT INTO data VALUES (1)","timeoutSeconds":2,
        "schemaOnly":false,"confirmation":read_only.path
    }))).is_err());
    assert_eq!(page(&state, &info, "data")["rows"], json!([]));
}

const EXPENSIVE: &str = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<1000000000) SELECT sum(i) FROM n;";

#[test]
fn native_interrupt_and_timeout_revert_the_script() {
    let (_directory, state, info) = fixture();
    execute(&state, &info, "CREATE TABLE data(value);");
    let query = |seconds, id| {
        input(json!({
            "id":info.id,"operationId":id,"sql":format!("INSERT INTO data VALUES ('rolled back'); {EXPENSIVE}"),
            "timeoutSeconds":seconds,"schemaOnly":false,"confirmation":info.path
        }))
    };
    let timeout_start = Instant::now();
    let timeout = state.execute(query(1, "deadline")).err().unwrap();
    assert!(timeout.contains("agotó el tiempo"), "{timeout}");
    assert!(timeout_start.elapsed() < Duration::from_secs(4));
    let connection = state.clone();
    let job = query(15, "interrupt");
    let worker = thread::spawn(move || connection.execute(job));
    let start = Instant::now();
    while state.cancel(&info.id, "interrupt").is_err() {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "query never registered"
        );
        thread::sleep(Duration::from_millis(5));
    }
    assert!(worker.join().unwrap().err().unwrap().contains("cancelada"));
    assert!(start.elapsed() < Duration::from_secs(4));
    assert_eq!(page(&state, &info, "data")["rows"], json!([]));
    assert!(state.cancel(&info.id, "interrupt").is_err());
    execute(&state, &info, "INSERT INTO data VALUES ('next');");
    assert_eq!(page(&state, &info, "data")["rows"][0][0]["value"], "next");
}

#[test]
fn transfers_typed_csv_and_rolls_back_entire_import_on_bad_row() {
    let (directory, state, info) = fixture();
    execute(&state,&info,"CREATE TABLE source(id INTEGER PRIMARY KEY, value, text TEXT, computed AS (length(text)));
        CREATE TABLE target(id INTEGER PRIMARY KEY, value, text TEXT, computed AS (length(text)));
        INSERT INTO source VALUES (1,X'ff00','quote,\"\nñ'),(2,NULL,''),(3,9223372036854775807,'x'),(4,CAST(X'fe' AS TEXT),'y');");
    let path = directory.path().join("test.csv");
    let export = wire(
        state
            .export_csv(&info.id, "source", &path, &transfer(&state))
            .unwrap(),
    );
    assert!(export["bytes"].as_u64().unwrap() > 50);
    assert_eq!(export["rows"], 4);
    assert!(state
        .export_csv(&info.id, "source", &path, &transfer(&state))
        .is_err());
    assert_eq!(
        wire(
            state
                .import_csv(&info.id, "target", &path, true, &transfer(&state))
                .unwrap()
        )["rows"],
        4
    );
    assert_eq!(
        page(&state, &info, "source")["rows"],
        page(&state, &info, "target")["rows"]
    );
    let invalid = directory.path().join("failing.csv");
    fs::write(&invalid, "id,text\n5,rollback\n4,duplicate\n").unwrap();
    assert!(state
        .import_csv(&info.id, "target", &invalid, false, &transfer(&state))
        .err()
        .unwrap()
        .contains("Fila 2"));
    assert_eq!(
        page(&state, &info, "target")["rows"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[test]
fn backup_and_restore_include_wal_commits_without_overwriting_targets() {
    let (directory, state, info) = fixture();
    let external = Connection::open(&info.path).unwrap();
    external
        .query_row("PRAGMA journal_mode = WAL", [], |row| {
            row.get::<_, String>(0)
        })
        .unwrap();
    external.execute_batch("PRAGMA wal_autocheckpoint=0; CREATE TABLE records(id INTEGER PRIMARY KEY, payload TEXT);
        INSERT INTO records VALUES(1,'visible WAL');").unwrap();
    assert!(
        Path::new(&format!("{}-wal", info.path))
            .metadata()
            .unwrap()
            .len()
            > 0
    );
    let backup = directory.path().join("consistent.sqlite");
    state.backup(&info.id, &backup, &transfer(&state)).unwrap();
    assert!(!directory.path().join("consistent.sqlite-wal").exists());
    assert!(state.restore(&backup, &backup, &transfer(&state)).is_err());
    assert!(state
        .restore(&backup, Path::new(&info.path), &transfer(&state))
        .is_err());
    let restored = state
        .restore(
            &backup,
            &directory.path().join("fresh.sqlite"),
            &transfer(&state),
        )
        .unwrap();
    assert_eq!(
        page(&state, &restored, "records")["rows"][0][1]["value"],
        "visible WAL"
    );
    external
        .execute("UPDATE records SET payload='different'", [])
        .unwrap();
    assert_eq!(
        page(&state, &restored, "records")["rows"][0][1]["value"],
        "visible WAL"
    );
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_aliases_sidecars_and_replaced_files() {
    use std::os::unix::fs::symlink;
    let (directory, state, info) = fixture();
    let plain = directory.path().join("plain");
    fs::write(&plain, b"not a database").unwrap();
    assert!(state.open(&plain, false).is_err());
    let link = directory.path().join("link.sqlite");
    symlink(&info.path, &link).unwrap();
    assert!(state.open(&link, true).is_err());
    assert!(state.create(&link).is_err());
    let alias = directory.path().join("alias.sqlite");
    fs::hard_link(&info.path, &alias).unwrap();
    assert!(state.open(&alias, true).is_err());
    fs::remove_file(alias).unwrap();
    let sidecar = format!("{}-wal", info.path);
    symlink(&plain, &sidecar).unwrap();
    assert!(state.catalog(&info.id).err().unwrap().contains("auxiliar"));
    fs::remove_file(sidecar).unwrap();
    let moved = directory.path().join("original.sqlite");
    fs::rename(&info.path, &moved).unwrap();
    state.create(Path::new(&info.path)).unwrap();
    assert!(state
        .catalog(&info.id)
        .err()
        .unwrap()
        .contains("sustituido"));
    assert!(moved.exists());
    assert_eq!(fs::read(&plain).unwrap(), b"not a database");
}

#[test]
fn cancel_transfer_interrupts_csv_and_rolls_back_rows_already_inserted() {
    let (directory, state, info) = fixture();
    execute(&state, &info, "CREATE TABLE items(id INTEGER PRIMARY KEY);
        CREATE TRIGGER slow AFTER INSERT ON items WHEN new.id = 2 BEGIN
            SELECT (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<1000000000) SELECT sum(i) FROM n);
        END;
        INSERT INTO items VALUES(50);");
    let source = directory.path().join("import.csv");
    fs::write(&source, "id\n1\n2\n").unwrap();
    let blocking = state.clone();
    let job = state.start_transfer("in-flight-csv").unwrap();
    let id = info.id.clone();
    let observer = Connection::open(&info.path).unwrap();
    observer.busy_timeout(Duration::ZERO).unwrap();
    let worker = thread::spawn(move || blocking.import_csv(&id, "items", &source, false, &job));
    let started = Instant::now();
    loop {
        match observer.execute_batch("BEGIN IMMEDIATE; ROLLBACK;") {
            Err(error) => {
                assert!(matches!(
                    error.sqlite_error_code(),
                    Some(rusqlite::ErrorCode::DatabaseBusy)
                ));
                break;
            }
            Ok(()) => {
                assert!(
                    started.elapsed() < Duration::from_secs(4),
                    "import never obtained its transaction"
                );
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
    state.cancel_transfer("in-flight-csv").unwrap();
    assert!(worker.join().unwrap().err().unwrap().contains("cancelada"));
    assert_eq!(
        page(&state, &info, "items")["rows"],
        json!([[{"kind":"integer","value":"50"}]])
    );
    let other = state.start_transfer("different-csv").unwrap();
    assert!(state.cancel_transfer("in-flight-csv").is_err());
    other.check().unwrap();
}

#[test]
fn cancel_transfer_interrupts_an_export_cursor_and_discards_the_output() {
    let (directory, state, info) = fixture();
    execute(&state, &info, &format!("CREATE VIEW costly AS {EXPENSIVE}"));
    let job = state.start_transfer("running-export").unwrap();
    let destination = directory.path().join("cancelled.csv");
    let worker_destination = destination.clone();
    let worker_state = state.clone();
    let worker = thread::spawn(move || {
        worker_state.export_csv(&info.id, "costly", &worker_destination, &job)
    });
    let staged = || {
        fs::read_dir(directory.path()).unwrap().any(|file| {
            file.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".kubo-sqlite-")
        })
    };
    let started = Instant::now();
    while !staged() {
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "export did not stage a file"
        );
        thread::sleep(Duration::from_millis(5));
    }
    state.cancel_transfer("running-export").unwrap();
    assert!(worker.join().unwrap().err().unwrap().contains("cancelada"));
    assert!(!destination.exists());
    assert!(!staged());
}

#[test]
fn cancel_transfer_removes_partial_backup_and_restore_destination_stays_new() {
    let (directory, state, info) = fixture();
    execute(
        &state,
        &info,
        "CREATE TABLE items(id INTEGER PRIMARY KEY); INSERT INTO items VALUES(50);",
    );
    let blocker = Connection::open(&info.path).unwrap();
    blocker.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let destination = directory.path().join("cancelled-backup.sqlite");
    let destination_copy = destination.clone();
    let worker_state = state.clone();
    let id = info.id.clone();
    let job = state.start_transfer("running-backup").unwrap();
    let worker = thread::spawn(move || worker_state.backup(&id, &destination_copy, &job));
    let staged = || {
        fs::read_dir(directory.path()).unwrap().any(|file| {
            file.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".kubo-sqlite-")
        })
    };
    let started = Instant::now();
    while !staged() {
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "backup did not stage a file"
        );
        thread::sleep(Duration::from_millis(5));
    }
    state.cancel_transfer("running-backup").unwrap();
    assert!(worker.join().unwrap().err().unwrap().contains("cancelada"));
    assert!(!destination.exists());
    assert!(!staged());
    blocker.execute_batch("ROLLBACK").unwrap();
    assert_eq!(page(&state, &info, "items")["rows"][0][0]["value"], "50");

    let restore = state.start_transfer("cancelled-restore").unwrap();
    state.cancel_transfer("cancelled-restore").unwrap();
    assert!(state
        .restore(Path::new(&info.path), &destination, &restore)
        .err()
        .unwrap()
        .contains("cancelada"));
    assert!(!destination.exists());

    let completed = state.start_transfer("completed-copy").unwrap();
    state.backup(&info.id, &destination, &completed).unwrap();
    assert!(state.cancel_transfer("completed-copy").is_err());
    assert!(destination.exists());
}
