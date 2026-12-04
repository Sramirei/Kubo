use super::*;
#[test]
fn rejects_unsafe_inputs_and_keeps_registry_private() {
    let temp = tempfile::tempdir().unwrap();
    let manager = Manager::new(temp.path().join("services")).unwrap();
    assert!(manager
        .provision(Input {
            name: "bad".into(),
            provider_id: "missing".into(),
            port: 5432,
            password: "test-password".into()
        })
        .is_err());
    assert!(manager.list().unwrap().is_empty());
    assert!(valid_id("../../foreign").is_err());
    assert!(valid_id("0123456789abcdef0123456789abcdef").is_ok());
    manager.shutdown();
    assert!(manager.action(None, Action::Start).is_err());
}
#[cfg(unix)]
#[test]
fn refuses_symlink_root_and_registry() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let external = temp.path().join("external");
    std::fs::create_dir(&external).unwrap();
    let root = temp.path().join("services");
    symlink(&external, &root).unwrap();
    assert!(Manager::new(root.clone()).is_err());
    std::fs::remove_file(&root).unwrap();
    let manager = Manager::new(root.clone()).unwrap();
    drop(manager);
    symlink(external.join("registry.json"), root.join("registry.json")).unwrap();
    assert!(Manager::new(root).is_err());
    assert!(!external.join("registry.json").exists());
}
fn port() -> u16 {
    loop {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        if port != 5432 {
            return port;
        }
    }
}
fn native() {
    assert_eq!(
        std::env::var("KUBO_TEST_OWNED_SERVICES").as_deref(),
        Ok("1"),
        "Explicit disposable native test opt-in required"
    );
}
fn pg() -> providers::Provider {
    providers()
        .into_iter()
        .find(|p| p.kind == Kind::Postgres)
        .expect("Install compatible PostgreSQL before opting into this test")
}
fn provision(manager: &Manager, p: &providers::Provider, port: u16) -> Status {
    manager
        .provision(Input {
            name: "Disposable acceptance".into(),
            provider_id: p.id.clone(),
            port,
            password: "Kubo-temporary-test-only-9841".into(),
        })
        .unwrap()
}
fn sql(root: &Path, c: &Config, statement: &str) -> String {
    let p = providers::resolve(&c.provider_id).unwrap();
    let sock = storage::socket(root, &c.id).unwrap();
    let out = crate::probe::run(
        &p.bin.join("psql"),
        &[
            "-X",
            "-w",
            "-h",
            sock.to_str().unwrap(),
            "-p",
            &c.port.to_string(),
            "-U",
            &c.user,
            "-d",
            "postgres",
            "-At",
            "-v",
            "ON_ERROR_STOP=1",
            "-c",
            statement,
        ],
        std::time::Duration::from_secs(3),
    )
    .unwrap();
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    out.stdout
}
#[test]
#[ignore = "Real installed binaries; disposable owned cluster only, explicit opt-in"]
fn native_postgres_lifecycle_and_authentication() {
    native();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap().join("services");
    let manager = Manager::new(root.clone()).unwrap();
    let p = pg();
    let s = provision(&manager, &p, port());
    let id = &s.config.id;
    assert!(
        manager.action(Some(id), Action::Start).unwrap()[0]
            .error
            .is_none(),
        "{}",
        manager.logs(id).unwrap()
    );
    assert!(manager.list().unwrap()[0].healthy);
    sql(
        &root,
        &s.config,
        "CREATE TABLE acceptance(id int PRIMARY KEY); INSERT INTO acceptance VALUES (42)",
    );
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let mut config = tokio_postgres::Config::new();
        config
            .host("127.0.0.1")
            .port(s.config.port)
            .user(&s.config.user)
            .dbname("postgres")
            .connect_timeout(std::time::Duration::from_secs(3));
        config.password("incorrect");
        assert!(config.connect(tokio_postgres::NoTls).await.is_err());
        config.password("Kubo-temporary-test-only-9841");
        let (client, connection) = config.connect(tokio_postgres::NoTls).await.unwrap();
        let task = tokio::spawn(connection);
        assert_eq!(
            client
                .query_one("SELECT 42::int", &[])
                .await
                .unwrap()
                .get::<_, i32>(0),
            42
        );
        client
            .batch_execute("BEGIN; INSERT INTO acceptance VALUES (99)")
            .await
            .unwrap();
        assert!(manager.action(Some(id), Action::Restart).unwrap()[0]
            .error
            .is_none());
        assert!(
            client.simple_query("SELECT 1").await.is_err(),
            "fast shutdown must disconnect the old transaction"
        );
        drop(client);
        let _ = task.await.unwrap();
    });
    assert_eq!(
        sql(&root, &s.config, "SELECT id FROM acceptance").trim(),
        "42"
    );
    sql(
        &root,
        &s.config,
        "DO $$ BEGIN FOR i IN 1..200 LOOP RAISE LOG '%', repeat('owned-log-',80); END LOOP; END $$",
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !manager.logs(id).unwrap().contains("owned-log-") && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let logs = manager.logs(id).unwrap();
    assert!(logs.contains("owned-log-"));
    assert!(logs.len() <= 16384);
    assert!(!manager
        .logs(id)
        .unwrap()
        .contains("Kubo-temporary-test-only-9841"));
    assert!(
        !String::from_utf8_lossy(&std::fs::read(root.join("registry.json")).unwrap())
            .contains("temporary-test")
    );
    manager.shutdown();
    drop(manager);
    assert!(std::net::TcpStream::connect(("127.0.0.1", s.config.port)).is_err());
    let manager = Manager::new(root.clone()).unwrap();
    assert_eq!(manager.list().unwrap()[0].state, "stopped");
    assert!(manager.action(Some(id), Action::Start).unwrap()[0]
        .error
        .is_none());
    assert_eq!(
        sql(&root, &s.config, "SELECT count(*) FROM acceptance").trim(),
        "1"
    );
    manager.shutdown();
    drop(manager);
    let folder = root.join(id);
    let mut c = s.config.clone();
    c.major = "999".into();
    write(
        &folder.join("config.json"),
        &serde_json::to_vec(&c).unwrap(),
    )
    .unwrap();
    assert!(
        Manager::new(root).is_err(),
        "changed config cannot silently replace registry identity"
    );
}
#[test]
#[ignore = "Real installed binaries; disposable owned cluster only, explicit opt-in"]
fn native_foreign_listener_and_partial_group() {
    native();
    let temp = tempfile::tempdir().unwrap();
    let manager = Manager::new(temp.path().join("services")).unwrap();
    let p = pg();
    let foreign = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let occupied = foreign.local_addr().unwrap().port();
    let s = provision(&manager, &p, occupied);
    let ready = provision(&manager, &p, port());
    let results = manager.action(None, Action::Start).unwrap();
    assert!(results
        .iter()
        .find(|r| r.id == s.config.id)
        .unwrap()
        .error
        .is_some());
    assert!(results
        .iter()
        .find(|r| r.id == ready.config.id)
        .unwrap()
        .error
        .is_none());
    assert!(results
        .iter()
        .find(|r| r.id == s.config.id)
        .unwrap()
        .error
        .as_ref()
        .unwrap()
        .contains(&occupied.to_string()));
    assert!(std::net::TcpStream::connect(("127.0.0.1", occupied)).is_ok());
    manager.shutdown();
    assert!(std::net::TcpStream::connect(("127.0.0.1", occupied)).is_ok());
}
#[test]
#[ignore = "Real installed Apache/mod_php; disposable own docroot only"]
fn native_apache_lifecycle() {
    use std::io::{Read, Write};
    native();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap().join("services");
    let manager = Manager::new(root.clone()).unwrap();
    let p = providers()
        .into_iter()
        .find(|p| p.kind == Kind::Apache)
        .expect("Compatible Apache/mod_php required");
    let s = provision(&manager, &p, port());
    let results = manager.action(Some(&s.config.id), Action::Start).unwrap();
    assert!(results[0].error.is_none(), "{:?}", results[0].error);
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", s.config.port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(3)))
        .unwrap();
    write!(
        stream,
        "GET / HTTP/1.0\r\nHost: kubo-{}.localhost\r\n\r\n",
        s.config.id
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.contains("200 OK"));
    assert!(response.contains("Kubo: Apache/PHP listo"));
    assert!(
        manager.action(Some(&s.config.id), Action::Restart).unwrap()[0]
            .error
            .is_none()
    );
    manager.shutdown();
    assert!(std::net::TcpStream::connect(("127.0.0.1", s.config.port)).is_err());
    assert!(root.join(&s.config.id).join("www/index.php").is_file());
}
#[test]
#[ignore = "Internal parent fixture; never run standalone"]
fn parent_entry() {
    if std::env::var("KUBO_OWNED_PARENT_FIXTURE").as_deref() != Ok("1") {
        return;
    }
    native();
    let root = PathBuf::from(std::env::var_os("KUBO_OWNED_TEST_ROOT").unwrap());
    let manager = Manager::new(root.clone()).unwrap();
    let s = provision(&manager, &pg(), port());
    assert!(
        manager.action(Some(&s.config.id), Action::Start).unwrap()[0]
            .error
            .is_none()
    );
    write(
        &root.join("parent-ready"),
        &serde_json::to_vec(&s.config).unwrap(),
    )
    .unwrap();
    loop {
        std::thread::park_timeout(std::time::Duration::from_secs(1));
    }
}
#[test]
#[ignore = "Real binaries; SIGKILL only the directly launched disposable parent fixture"]
fn native_forced_parent_exit_stops_owned_group() {
    native();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap().join("services");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "services::tests::parent_entry",
            "--ignored",
            "--nocapture",
        ])
        .env("KUBO_OWNED_PARENT_FIXTURE", "1")
        .env("KUBO_OWNED_TEST_ROOT", &root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(50);
    while !root.join("parent-ready").is_file() && std::time::Instant::now() < until {
        if child.try_wait().unwrap().is_some() {
            panic!("fixture exited before readiness")
        };
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !root.join("parent-ready").is_file() {
        child.kill().unwrap();
        child.wait().unwrap();
        panic!("fixture did not become ready")
    }
    let config: Config =
        serde_json::from_slice(&read(&root.join("parent-ready")).unwrap()).unwrap();
    assert!(std::net::TcpStream::connect(("127.0.0.1", config.port)).is_ok());
    child.kill().unwrap();
    child.wait().unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while std::net::TcpStream::connect(("127.0.0.1", config.port)).is_ok()
        && std::time::Instant::now() < until
    {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(std::net::TcpStream::connect(("127.0.0.1", config.port)).is_err());
    // Recovery reuses only this fixture's marked directory and retains committed data.
    let manager = Manager::new(root).unwrap();
    assert!(manager.action(Some(&config.id), Action::Start).unwrap()[0]
        .error
        .is_none());
    manager.shutdown();
}
#[test]
#[ignore = "Real initdb cancellation in a newly marked disposable directory"]
fn native_initialization_cancelled_is_not_startable() {
    native();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap().join("services");
    let manager = Manager::new(root.clone()).unwrap();
    drop(manager);
    let p = pg();
    let id = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let f = root.join(id);
    directory(&f).unwrap();
    write(&f.join("owner"), b"kubo-service-v1").unwrap();
    let c = Config {
        id: id.into(),
        name: "Cancelled preparation".into(),
        provider_id: p.id,
        kind: Kind::Postgres,
        port: port(),
        user: providers::username().unwrap(),
        major: p.major,
    };
    write(&f.join("config.json"), &serde_json::to_vec(&c).unwrap()).unwrap();
    let mut run =
        supervisor::Running::spawn(&root, id, true, "temporary-init-only-18".into()).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !f.join("data").is_dir() && std::time::Instant::now() < until {
        assert!(run.child.try_wait().unwrap().is_none());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        f.join("data").is_dir(),
        "observe real initdb work before cancelling"
    );
    run.stop();
    assert!(
        !f.join("ready").exists(),
        "cancelled initialization must not publish readiness"
    );
    write(
        &root.join("registry.json"),
        &serde_json::to_vec(&serde_json::json!({"version":1,"instances":[c.clone()]})).unwrap(),
    )
    .unwrap();
    let manager = Manager::new(root).unwrap();
    assert!(manager.action(Some(id), Action::Start).unwrap()[0]
        .error
        .is_some());
    manager.action(None, Action::Stop).unwrap();
    assert_eq!(manager.list().unwrap()[0].state, "error");
    assert!(std::net::TcpStream::connect(("127.0.0.1", c.port)).is_err());
}
#[test]
fn exclusive_registry_lease_prevents_multiple_owners() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("services");
    let first = Manager::new(root.clone()).unwrap();
    assert!(
        Manager::new(root.clone()).is_err(),
        "two app processes must not overwrite the same registry"
    );
    drop(first);
    let reopened = Manager::new(root).unwrap();
    assert!(reopened.open_site("../../outside").is_err());
}
