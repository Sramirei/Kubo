use super::*;
use crate::databases::ConnectionInput;

fn temporary_job(kind: BackupKind) -> Operation {
    Operation::new("test".into(), kind, "database".into())
}

#[test]
fn validates_destination_names_and_preserves_literal_libpq_database_names() {
    assert!(validate_target("résumé \"copy\"", "résumé \"copy\"").is_ok());
    for name in [
        "postgres",
        "template0",
        "template1",
        "",
        " abc",
        "fmt\0",
        "new\nname",
    ] {
        assert!(validate_target(name, name).is_err(), "{name:?}");
    }
    assert!(validate_target(&"é".repeat(32), &"é".repeat(32)).is_err());
    assert!(validate_target("new", "NEW").is_err());
    assert_eq!(libpq_database("host=x'\\z"), "dbname='host=x\\'\\\\z'");
}

#[test]
fn cancellation_and_publication_are_ordered() {
    let job = temporary_job(BackupKind::Backup);
    job.cancel();
    assert!(matches!(
        job.enter(BackupPhase::Finalizing),
        Err(Failure::Cancelled)
    ));
    job.finish(Err(Failure::Cancelled));
    assert_eq!(job.snapshot().phase, BackupPhase::Cancelled);

    let job = temporary_job(BackupKind::Backup);
    job.enter(BackupPhase::Finalizing).unwrap();
    job.cancel();
    assert_eq!(job.snapshot().phase, BackupPhase::Finalizing);
    job.finish(Ok(None));
    assert_eq!(job.snapshot().phase, BackupPhase::Completed);
}

async fn wait_for_job(manager: &BackupManager, initial: BackupJob) -> BackupJob {
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let current = manager.status(&initial.id).unwrap();
            if current.phase.terminal() {
                return current;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("PostgreSQL job did not reach a terminal state")
}

async fn wait_for_phase(manager: &BackupManager, id: &str, phase: BackupPhase) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let job = manager.status(id).unwrap();
            if job.phase == phase {
                break;
            }
            assert!(
                !job.phase.terminal(),
                "Unexpected terminal phase: {:?} {:?}",
                job.phase,
                job.error
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
}

async fn wait_for_sleeping_restore(maintenance: &Client) -> String {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let row = maintenance.query_opt(
                "SELECT datname FROM pg_stat_activity WHERE application_name='Kubo respaldos' AND wait_event='PgSleep'",
                &[],
            ).await.unwrap();
            if let Some(row) = row {
                break row.get(0);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }).await.unwrap()
}

#[tokio::test]
#[ignore = "requires a disposable cluster with KUBO_TEST_PG_ISOLATED=1"]
async fn postgres_backups_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_PG_ISOLATED").as_deref(), Ok("1"));
    let directory = tempfile::tempdir().unwrap();
    let state = DatabaseState::default();
    let manager = BackupManager::default();
    let input = ConnectionInput {
        name: "Backup QA".into(),
        host: "127.0.0.1".into(),
        port: std::env::var("KUBO_TEST_PG_PORT").unwrap().parse().unwrap(),
        database: "postgres".into(),
        user: std::env::var("KUBO_TEST_PG_USER").unwrap(),
        password: std::env::var("KUBO_TEST_PG_PASSWORD").unwrap_or_default(),
    };
    let connection = state.connect(input).await.unwrap();
    let session = state.session(&connection.id).await.unwrap();
    for statement in [
        "CREATE DATABASE \"host=fake' db\"",
        "CREATE ROLE kubo_backup_grantee",
        "CREATE DATABASE kubo_backup_existing",
    ] {
        session.client.batch_execute(statement).await.unwrap();
    }
    let source = state
        .switch_database(&connection.id, "host=fake' db")
        .await
        .unwrap();
    let source_session = state.session(&source.id).await.unwrap();
    source_session
        .client
        .batch_execute(
            "
        CREATE SCHEMA qa;
        CREATE TABLE qa.parents (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, notice text);
        CREATE TABLE qa.children (id int PRIMARY KEY, parent_id bigint REFERENCES qa.parents);
        CREATE INDEX parents_notice_idx ON qa.parents (notice);
        INSERT INTO qa.parents(notice) VALUES ('respaldo'),(NULL),('');
        INSERT INTO qa.children VALUES (3,1);
        GRANT USAGE ON SCHEMA qa TO kubo_backup_grantee;
        GRANT SELECT ON qa.parents TO kubo_backup_grantee;
    ",
        )
        .await
        .unwrap();

    let path = directory.path().join("source copy.dump");
    let job = manager
        .start_backup(&state, &source.id, path.clone())
        .await
        .unwrap();
    let status = wait_for_job(&manager, job).await;
    assert_eq!(status.phase, BackupPhase::Completed, "{:?}", status.error);
    assert_eq!(status.bytes, Some(std::fs::metadata(&path).unwrap().len()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o077,
            0
        );
    }
    let archived = std::fs::read(&path).unwrap();
    assert!(archived.starts_with(b"PGDMP"));
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);

    let result = manager.start_backup(&state, &source.id, path.clone()).await;
    assert!(
        result.is_err(),
        "refuse to overwrite a selected existing file"
    );
    assert_eq!(std::fs::read(&path).unwrap(), archived);

    let result = manager
        .start_restore(&state, &source.id, "new", "wrong", path.clone())
        .await;
    assert!(result.is_err());
    let job = manager
        .start_restore(
            &state,
            &source.id,
            "kubo_backup_existing",
            "kubo_backup_existing",
            path.clone(),
        )
        .await
        .unwrap();
    let status = wait_for_job(&manager, job).await;
    assert_eq!(status.phase, BackupPhase::Failed);
    assert!(status.error.unwrap().contains("Ya existe"));
    assert!(session
        .client
        .query_one(
            "SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname='kubo_backup_existing')",
            &[]
        )
        .await
        .unwrap()
        .get::<_, bool>(0));

    let bad = directory.path().join("bad.dump");
    std::fs::write(&bad, b"PGDMP broken archive").unwrap();
    let job = manager
        .start_restore(&state, &source.id, "corrupt", "corrupt", bad)
        .await
        .unwrap();
    let status = wait_for_job(&manager, job).await;
    assert_eq!(status.phase, BackupPhase::Failed);
    assert!(status.error.unwrap().contains("archivo"));

    let new_name = "copia \"útil\"";
    let job = manager
        .start_restore(&state, &source.id, new_name, new_name, path.clone())
        .await
        .unwrap();
    let status = wait_for_job(&manager, job).await;
    assert_eq!(status.phase, BackupPhase::Completed, "{:?}", status.error);

    let restored_id = state
        .switch_database(&connection.id, new_name)
        .await
        .unwrap();
    let restored = state.session(&restored_id.id).await.unwrap();
    let row = restored.client.query_one("SELECT array_agg(notice ORDER BY id), has_table_privilege('kubo_backup_grantee','qa.parents','SELECT'), to_regclass('qa.parents_notice_idx') IS NOT NULL FROM qa.parents", &[]).await.unwrap();
    let values: Vec<Option<String>> = row.get(0);
    assert_eq!(values, [Some("respaldo".into()), None, Some(String::new())]);
    assert!(row.get::<_, bool>(1));
    assert!(row.get::<_, bool>(2));
    assert_eq!(
        restored
            .client
            .query_one(
                "INSERT INTO qa.parents(notice) VALUES ('new') RETURNING id",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        4
    );
    assert!(restored
        .client
        .execute("INSERT INTO qa.children VALUES (4,99)", &[])
        .await
        .is_err());

    restored.client.batch_execute("REVOKE SELECT ON qa.parents FROM kubo_backup_grantee; REVOKE USAGE ON SCHEMA qa FROM kubo_backup_grantee;").await.unwrap();
    source_session.client.batch_execute("REVOKE SELECT ON qa.parents FROM kubo_backup_grantee; REVOKE USAGE ON SCHEMA qa FROM kubo_backup_grantee;").await.unwrap();
    session
        .client
        .batch_execute("DROP ROLE kubo_backup_grantee")
        .await
        .unwrap();
    let failure = manager
        .start_restore(&state, &source.id, "fails", "fails", path)
        .await
        .unwrap();
    assert_eq!(
        wait_for_job(&manager, failure).await.phase,
        BackupPhase::Failed
    );
    assert!(!session.client.query_one("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname IN ('fails', 'corrupt') OR left(datname, 13) = 'kubo_restore_')", &[]).await.unwrap().get::<_, bool>(0));

    source_session
        .sql
        .batch_execute("BEGIN; LOCK TABLE qa.parents IN ACCESS EXCLUSIVE MODE;")
        .await
        .unwrap();
    let cancelled_path = directory.path().join("cancelled.dump");
    let cancelled = manager
        .start_backup(&state, &source.id, cancelled_path.clone())
        .await
        .unwrap();
    wait_for_phase(&manager, &cancelled.id, BackupPhase::Dumping).await;
    manager.cancel(&cancelled.id).unwrap();
    assert_eq!(
        wait_for_job(&manager, cancelled).await.phase,
        BackupPhase::Cancelled
    );
    assert!(!cancelled_path.exists());
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 2);

    let race_path = directory.path().join("became occupied.dump");
    let race = manager
        .start_backup(&state, &source.id, race_path.clone())
        .await
        .unwrap();
    wait_for_phase(&manager, &race.id, BackupPhase::Dumping).await;
    std::fs::write(&race_path, "other file").unwrap();
    source_session.sql.batch_execute("ROLLBACK").await.unwrap();
    let status = wait_for_job(&manager, race).await;
    assert_eq!(status.phase, BackupPhase::Failed);
    assert!(status.error.unwrap().contains("Otro archivo"));
    assert_eq!(std::fs::read_to_string(&race_path).unwrap(), "other file");

    source_session.client.batch_execute("
        CREATE FUNCTION qa.check_slow(id int) RETURNS boolean LANGUAGE sql IMMUTABLE AS 'SELECT id > 0';
        CREATE TABLE qa.slow_data(id int CHECK (qa.check_slow(id)));
        INSERT INTO qa.slow_data VALUES (1);
        CREATE OR REPLACE FUNCTION qa.check_slow(id int) RETURNS boolean LANGUAGE sql IMMUTABLE AS 'SELECT id > 0 FROM pg_sleep(4)';
    ").await.unwrap();
    let slow_path = directory.path().join("slow.dump");
    let dump = manager
        .start_backup(&state, &source.id, slow_path.clone())
        .await
        .unwrap();
    assert_eq!(
        wait_for_job(&manager, dump).await.phase,
        BackupPhase::Completed
    );

    let target = "kubo_backup_cancelled_restore";
    let restore = manager
        .start_restore(&state, &source.id, target, target, slow_path.clone())
        .await
        .unwrap();
    let staging = wait_for_sleeping_restore(&session.client).await;
    manager.cancel(&restore.id).unwrap();
    let status = wait_for_job(&manager, restore).await;
    assert_eq!(status.phase, BackupPhase::Cancelled, "{:?}", status.error);
    assert_eq!(database_oid(&session.client, target).await.unwrap(), None);
    assert_eq!(database_oid(&session.client, &staging).await.unwrap(), None);

    let target = "kubo_backup_concurrent_target";
    let restore = manager
        .start_restore(&state, &source.id, target, target, slow_path.clone())
        .await
        .unwrap();
    let staging = wait_for_sleeping_restore(&session.client).await;
    session
        .client
        .batch_execute("CREATE DATABASE kubo_backup_concurrent_target")
        .await
        .unwrap();
    let concurrent_oid = database_oid(&session.client, target)
        .await
        .unwrap()
        .unwrap();
    let status = wait_for_job(&manager, restore).await;
    assert_eq!(status.phase, BackupPhase::Failed);
    assert_eq!(
        database_oid(&session.client, target).await.unwrap(),
        Some(concurrent_oid)
    );
    assert_eq!(database_oid(&session.client, &staging).await.unwrap(), None);

    let target = "kubo_backup_external_session";
    let restore = manager
        .start_restore(&state, &source.id, target, target, slow_path)
        .await
        .unwrap();
    let staging = wait_for_sleeping_restore(&session.client).await;
    let mut external_config = session.config.clone();
    external_config.dbname(&staging);
    let (external, driver) = external_config.connect(NoTls).await.unwrap();
    let external_driver = tokio::spawn(driver);
    manager.cancel(&restore.id).unwrap();
    let status = wait_for_job(&manager, restore).await;
    assert_eq!(status.phase, BackupPhase::Failed);
    assert!(status.error.unwrap().contains(&staging));
    assert_eq!(
        external
            .query_one("SELECT 1", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        1
    );
    assert_eq!(database_oid(&session.client, target).await.unwrap(), None);
    assert!(database_oid(&session.client, &staging)
        .await
        .unwrap()
        .is_some());
    drop(external);
    external_driver.await.unwrap().unwrap();
    session
        .client
        .batch_execute(&format!("DROP DATABASE {}", quote_ident(&staging)))
        .await
        .unwrap();

    source_session
        .sql
        .batch_execute("BEGIN; LOCK TABLE qa.parents IN ACCESS EXCLUSIVE MODE;")
        .await
        .unwrap();
    let shutdown_path = directory.path().join("shutdown.dump");
    let job = manager
        .start_backup(&state, &source.id, shutdown_path.clone())
        .await
        .unwrap();
    wait_for_phase(&manager, &job.id, BackupPhase::Dumping).await;
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let blocked: bool = session.client.query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE application_name='Kubo respaldos' AND wait_event_type='Lock')",
                &[],
            ).await.unwrap().get(0);
            if blocked {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }).await.unwrap();
    manager.shutdown();
    assert_eq!(
        manager.status(&job.id).unwrap().phase,
        BackupPhase::Cancelled
    );
    assert!(!shutdown_path.exists());
    assert!(manager
        .start_backup(&state, &source.id, shutdown_path)
        .await
        .is_err());
    source_session.sql.batch_execute("ROLLBACK").await.unwrap();
}
