use super::*;
fn manager() -> (tempfile::TempDir, DomainManager) {
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap().join("kubo");
    let manager = DomainManager::new(root).unwrap();
    (temp, manager)
}
fn project(temp: &tempfile::TempDir) -> String {
    let p = temp.path().join("project/public");
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("index.php"), "<?php echo 'REAL-PHP-' . (6*7);").unwrap();
    fs::canonicalize(p.parent().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}
fn available() -> Option<DomainProvider> {
    providers().into_iter().find(|p| p.available)
}
fn input(path: String, id: String, port: u16) -> DomainInput {
    DomainInput {
        domain: "kubo-smoke.localhost".into(),
        project_path: path,
        provider_id: id,
        port,
        target: DomainTarget::Php,
    }
}
#[test]
fn validates_names_ports_and_injection() {
    assert_eq!(
        validate_domain(" My-App.Localhost ").unwrap(),
        "my-app.localhost"
    );
    for name in [
        "localhost",
        "app.local",
        "app.com",
        "app.test:80",
        "http://app.test",
        "*.app.test",
        "-bad.test",
        "bad-.test",
        "app..test",
        "app.test\nInclude bad",
        "a_b.test",
        "á.test",
    ] {
        assert!(validate_domain(name).is_err(), "{name}");
    }
    for path in [
        "/tmp/evil\nInclude foo",
        "/tmp/${ENV}",
        "/tmp/\"quoted",
        "/tmp/pipe|cmd",
        "relative",
    ] {
        assert!(safe_path(Path::new(path)).is_err());
    }
    let (_temp, m) = manager();
    assert!(m
        .create(input("/missing".into(), "unknown".into(), 8080))
        .is_err());
    assert!(m
        .create(input("/missing".into(), "xampp-macos".into(), 80))
        .is_err());
}
#[test]
fn public_root_and_missing_index() {
    let temp = tempfile::tempdir().unwrap();
    assert!(document_root(temp.path().to_str().unwrap()).is_err());
    let project = project(&temp);
    assert_eq!(
        document_root(&project).unwrap().1,
        format!("{project}/public")
    );
    fs::remove_file(Path::new(&project).join("public/index.php")).unwrap();
    fs::write(Path::new(&project).join("artisan"), "").unwrap();
    fs::write(Path::new(&project).join("index.php"), "").unwrap();
    assert!(document_root(&project).is_err());
}
#[test]
#[cfg(unix)]
fn rejects_public_escape_and_owned_symlinks() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    fs::write(external.path().join("index.php"), "<?php").unwrap();
    symlink(external.path(), temp.path().join("public")).unwrap();
    assert!(document_root(temp.path().to_str().unwrap()).is_err());
    let (_temp, m) = manager();
    symlink(
        external.path().join("index.php"),
        m.root.join("domains.json"),
    )
    .unwrap();
    assert!(DomainManager::new(m.root.clone()).is_err());
}
#[test]
fn persistence_does_not_recover_pid_ownership() {
    let (_temp, m) = manager();
    let Some(p) = available() else {
        return;
    };
    let path = project(&_temp);
    let c = m.create(input(path.clone(), p.id.clone(), 18083)).unwrap();
    assert_eq!(c.state, "stopped");
    assert_eq!(c.config.document_root, format!("{path}/public"));
    assert!(m.create(input(path.clone(), p.id.clone(), 18084)).is_err());
    let reloaded = DomainManager::new(m.root.clone()).unwrap();
    assert_eq!(reloaded.list().unwrap()[0].state, "stopped");
    let plan = reloaded.resolution_plan(&c.config.domain).unwrap();
    assert!(!plan.applied);
    assert!(!plan.requires_privilege);
    reloaded.remove(&c.config.domain).unwrap();
    assert!(Path::new(&path).join("public/index.php").is_file());
}
#[test]
fn health_requires_status_and_executed_php_body() {
    for (response, expected) in [
        ("HTTP/1.1 200 OK\r\n\r\n<?php echo 'TOKEN';", false),
        ("HTTP/1.1 500 Error\r\n\r\nTOKEN", false),
        ("HTTP/1.1 200 OK\r\n\r\nTOKEN", true),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let worker = std::thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0; 1];
            while !request.ends_with(b"\r\n\r\n") {
                conn.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            assert!(String::from_utf8_lossy(&request).contains("Host: health.localhost:"));
            conn.write_all(response.as_bytes()).unwrap();
        });
        let c = DomainConfig {
            domain: "health.localhost".into(),
            project_path: "/tmp".into(),
            document_root: "/tmp".into(),
            port,
            provider_id: "unused".into(),
            target: DomainTarget::Php,
        };
        assert_eq!(
            health_check(&c, "/__kubo_health/index.php", "TOKEN"),
            expected
        );
        worker.join().unwrap();
    }
}
#[test]
#[ignore = "Starts only an owned Apache/mod_php against a temporary project. Run explicitly on a compatible installation."]
fn real_apache_php_lifecycle() {
    let (temp, m) = manager();
    let p = available().expect("Apache/mod_php installation required");
    let project = project(&temp);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let c = m.create(input(project.clone(), p.id, port)).unwrap();
    let started = m.start(&c.config.domain).unwrap();
    assert_eq!(started.state, "php_ready", "{:?}", started.error);
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    write!(
        conn,
        "GET / HTTP/1.0\r\nHost: {}:{}\r\n\r\n",
        c.config.domain, port
    )
    .unwrap();
    let mut body = String::new();
    conn.read_to_string(&mut body).unwrap();
    assert!(body.contains("REAL-PHP-42"), "{body}");
    assert!(!body.contains("<?php"));
    assert!(m.remove(&c.config.domain).is_err());
    assert_eq!(m.list().unwrap()[0].state, "php_ready");
    let log = m.logs(&c.config.domain).unwrap();
    assert!(log.len() <= LOG_LIMIT + 4);
    m.stop(&c.config.domain).unwrap();
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
    // Occupied external port is detected without taking ownership or stopping it.
    let external = TcpListener::bind(("127.0.0.1", port)).unwrap();
    assert_eq!(m.start(&c.config.domain).unwrap().state, "error");
    m.stop(&c.config.domain).unwrap();
    assert!(external.local_addr().is_ok());
    drop(external);
    m.remove(&c.config.domain).unwrap();
    assert!(Path::new(&project).join("public/index.php").is_file());
    assert!(m.list().unwrap().is_empty());
}
#[test]
fn resolution_detects_foreign_and_ipv6_conflicts() {
    assert_eq!(
        resolution_from_hosts("app.test", "127.0.0.1 localhost app.test # comment"),
        "hosts_entry_present"
    );
    assert_eq!(
        resolution_from_hosts("app.test", "127.0.0.1 app.test\n192.0.2.1 app.test"),
        "hosts_conflict"
    );
    assert_eq!(
        resolution_from_hosts("app.test", "::1 app.test"),
        "hosts_conflict"
    );
    assert_eq!(
        resolution_from_hosts("app.test", "# 127.0.0.1 app.test"),
        "hosts_entry_required"
    );
    assert_eq!(
        resolution_from_hosts("app.localhost", ""),
        "browser_localhost"
    );
}
#[test]
fn ring_logs_stay_bounded_without_writing_disk() {
    let ring = Arc::new(Mutex::new(VecDeque::new()));
    drain(
        std::io::Cursor::new(vec![b'x'; LOG_LIMIT * 4]),
        ring.clone(),
    );
    let until = Instant::now() + Duration::from_secs(2);
    while ring.lock().unwrap().len() < LOG_LIMIT && Instant::now() < until {
        std::thread::yield_now();
    }
    assert_eq!(ring.lock().unwrap().len(), LOG_LIMIT);
}
#[test]
fn test_resolution_is_only_a_reviewable_plan() {
    let (temp, m) = manager();
    let Some(p) = available() else {
        return;
    };
    let path = project(&temp);
    let mut request = input(path, p.id, 18085);
    request.domain = "kubo-plan-fixture.test".into();
    let c = m.create(request).unwrap();
    let plan = m.resolution_plan(&c.config.domain).unwrap();
    assert!(plan.requires_privilege);
    assert!(!plan.applied);
    assert!(plan
        .diff
        .contains("+127.0.0.1 kubo-plan-fixture.test # kubo-domain:kubo-plan-fixture.test"));
    assert!(plan.rollback.contains("Eliminar únicamente"));
}
#[test]
#[ignore = "Real Apache/PHP security and front-controller smoke; temporary fixture only."]
fn real_virtualhost_framework_routes_and_access_guards() {
    let (temp, m) = manager();
    let p = available().expect("Apache/mod_php required");
    let path = project(&temp);
    fs::write(Path::new(&path).join("public/index.php"), "<?php session_start(); trigger_error('KUBO-OWNED-LOG-FIXTURE', E_USER_WARNING); echo 'REAL-PHP-' . (6*7);").unwrap();
    fs::write(Path::new(&path).join("public/.htaccess"), "RewriteEngine On\nRewriteCond %{REQUEST_FILENAME} !-f\nRewriteCond %{REQUEST_FILENAME} !-d\nRewriteRule ^ index.php [L]\n").unwrap();
    fs::write(Path::new(&path).join("public/.env"), "PRIVATE_FIXTURE").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let c = m.create(input(path.clone(), p.id, port)).unwrap();
    let started = m.start(&c.config.domain).unwrap();
    assert_eq!(started.state, "php_ready", "{:?}", started.error);
    let request = |route: &str, host: &str| {
        let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        write!(conn, "GET {route} HTTP/1.0\r\nHost: {host}:{port}\r\n\r\n").unwrap();
        let mut body = String::new();
        conn.read_to_string(&mut body).unwrap();
        body
    };
    assert!(request("/framework/route", &c.config.domain).contains("REAL-PHP-42"));
    let hidden = request("/.env", &c.config.domain);
    assert!(hidden.starts_with("HTTP/1.1 403"), "{hidden}");
    assert!(!hidden.contains("PRIVATE_FIXTURE"));
    let foreign = request("/", "foreign.localhost");
    assert!(foreign.starts_with("HTTP/1.1 421"), "{foreign}");
    let until = Instant::now() + Duration::from_secs(2);
    while !m
        .logs(&c.config.domain)
        .unwrap()
        .contains("KUBO-OWNED-LOG-FIXTURE")
        && Instant::now() < until
    {
        std::thread::yield_now();
    }
    assert!(m
        .logs(&c.config.domain)
        .unwrap()
        .contains("KUBO-OWNED-LOG-FIXTURE"));
    assert!(
        fs::read_dir(m.root.join(&c.config.domain).join("php-temp"))
            .unwrap()
            .count()
            > 0
    );
    m.shutdown();
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn accepts_static_entrypoints_without_exposing_framework_roots() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("index.html"), "<p>Static fixture</p>").unwrap();
    assert_eq!(
        document_root(temp.path().to_str().unwrap()).unwrap().1,
        safe_path(&fs::canonicalize(temp.path()).unwrap()).unwrap()
    );
    fs::write(temp.path().join("artisan"), "").unwrap();
    assert!(document_root(temp.path().to_str().unwrap()).is_err());
}

fn audit_request(port: u16, host: &str, route: &str) -> String {
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(conn, "GET {route} HTTP/1.0\r\nHost: {host}:{port}\r\n\r\n").unwrap();
    let mut response = String::new();
    conn.read_to_string(&mut response).unwrap();
    response
}

#[test]
#[ignore = "Owned Apache audit regression: deny backups and support common htaccess directives."]
fn real_domains_audit_access_and_htaccess() {
    let (temp, m) = manager();
    let p = available().expect("Existing Apache/mod_php required");
    let path = project(&temp);
    let root = Path::new(&path).join("public");
    for name in [
        "backup.sql",
        "backup.sql.gz",
        "database.sqlite",
        "site.bak",
        "private.pem",
        "index.php~",
    ] {
        fs::write(root.join(name), "PRIVATE_AUDIT_FIXTURE").unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let c = m.create(input(path, p.id, port)).unwrap();
    let started = m.start(&c.config.domain).unwrap();
    assert_eq!(started.state, "php_ready", "{:?}", started.error);
    for name in [
        "backup.sql",
        "backup.sql.gz",
        "database.sqlite",
        "site.bak",
        "private.pem",
        "index.php~",
    ] {
        let response = audit_request(port, &c.config.domain, &format!("/{name}"));
        assert!(response.starts_with("HTTP/1.1 403"), "{name}: {response}");
        assert!(!response.contains("PRIVATE_AUDIT_FIXTURE"));
    }
    fs::write(root.join(".htaccess"), "Require local\nDirectoryIndex index.php\nOptions -MultiViews\nAuthType Basic\nAuthName audit\nSetEnvIf Request_URI .* KUBO_FIXTURE=present\nOrder allow,deny\nAllow from all\nHeader set X-Kubo-Fixture present\nExpiresActive On\nExpiresByType text/html \"access plus 1 minute\"\nAddOutputFilterByType DEFLATE text/html\n").unwrap();
    let response = audit_request(port, &c.config.domain, "/");
    assert!(
        response.starts_with("HTTP/1.1 200"),
        "{response}\n{}",
        m.logs(&c.config.domain).unwrap()
    );
    assert!(response.contains("REAL-PHP-42"));
    assert!(response.to_lowercase().contains("x-kubo-fixture: present"));
    // AuthConfig in the project's .htaccess must not remove the file guards.
    let protected = audit_request(port, &c.config.domain, "/backup.sql.gz");
    assert!(protected.starts_with("HTTP/1.1 403"), "{protected}");
    assert!(!protected.contains("PRIVATE_AUDIT_FIXTURE"));
    fs::create_dir(root.join("restricted")).unwrap();
    fs::write(
        root.join("restricted/index.php"),
        "<?php echo 'DENIED_FIXTURE';",
    )
    .unwrap();
    fs::write(root.join("restricted/.htaccess"), "Require all denied\n").unwrap();
    let response = audit_request(port, &c.config.domain, "/restricted/");
    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(!response.contains("DENIED_FIXTURE"));
    m.shutdown();
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
#[ignore = "Owned Apache audit regression: static HTML and browser asset MIME types."]
fn real_domains_static_asset_types() {
    let (temp, m) = manager();
    let p = available().expect("Existing Apache/mod_php required");
    let root = temp.path().join("static");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("index.html"), "STATIC_AUDIT_FIXTURE").unwrap();
    for name in ["asset.gif", "asset.mjs", "asset.ttf"] {
        fs::write(root.join(name), "ASSET_FIXTURE").unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let c = m
        .create(input(root.to_str().unwrap().into(), p.id, port))
        .unwrap();
    assert_eq!(m.start(&c.config.domain).unwrap().state, "php_ready");
    assert!(audit_request(port, &c.config.domain, "/").contains("STATIC_AUDIT_FIXTURE"));
    for (name, mime) in [
        ("asset.gif", "image/gif"),
        ("asset.mjs", "application/javascript"),
        ("asset.ttf", "font/ttf"),
    ] {
        let response = audit_request(port, &c.config.domain, &format!("/{name}"));
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(
            response
                .to_lowercase()
                .contains(&format!("content-type: {mime}")),
            "{response}"
        );
    }
    m.shutdown();
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
#[ignore = "Owned Apache must stop when the app's private ownership pipe closes."]
fn real_domains_owner_pipe_closes_apache() {
    let (temp, m) = manager();
    let p = available().expect("Existing Apache/mod_php required");
    let project = project(&temp);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let c = m.create(input(project, p.id, port)).unwrap();
    let started = m.start(&c.config.domain).unwrap();
    assert_eq!(started.state, "php_ready", "{:?}", started.error);
    let owner = m
        .inner
        .lock()
        .unwrap()
        .running
        .get_mut(&c.config.domain)
        .unwrap()
        .child
        .stdin
        .take();
    assert!(
        owner.is_some(),
        "Apache has no ownership pipe; abrupt app exit cannot notify cleanup"
    );
    drop(owner);
    let until = Instant::now() + Duration::from_secs(6);
    while Instant::now() < until && TcpStream::connect(("127.0.0.1", port)).is_ok() {
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
#[ignore = "Internal parent-process entry for the abrupt-exit integration fixture."]
fn domain_parent_entry() {
    let Ok(payload) = std::env::var("KUBO_DOMAIN_PARENT_FIXTURE") else {
        return;
    };
    let (root, request): (PathBuf, DomainInput) = serde_json::from_str(&payload).unwrap();
    let manager = DomainManager::new(root).unwrap();
    let c = manager.create(request).unwrap();
    let started = manager.start(&c.config.domain).unwrap();
    assert_eq!(started.state, "php_ready", "{:?}", started.error);
    println!("KUBO_PARENT_READY");
    std::io::stdout().flush().unwrap();
    loop {
        std::thread::park();
    }
}

#[test]
#[ignore = "Kills only an owned app fixture; Apache must release its port and active worker."]
fn real_domains_forced_parent_exit_stops_apache() {
    use std::io::BufRead;
    let temp = tempfile::tempdir().unwrap();
    let p = available().expect("Existing Apache/mod_php required");
    let path = project(&temp);
    fs::write(Path::new(&path).join("public/slow.php"), "<?php file_put_contents(__DIR__ . '/worker.started', 'ready'); sleep(30); echo 'WORKER_SURVIVED';").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let foreign = TcpListener::bind("127.0.0.1:0").unwrap();
    let foreign_port = foreign.local_addr().unwrap().port();
    let root = fs::canonicalize(temp.path()).unwrap().join("kubo");
    let payload = serde_json::to_string(&(root, input(path.clone(), p.id, port))).unwrap();
    struct Parent(Child);
    impl Drop for Parent {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut parent = Parent(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "domains::tests::domain_parent_entry",
                "--ignored",
                "--nocapture",
            ])
            .env("KUBO_DOMAIN_PARENT_FIXTURE", payload)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    let stdout = parent.0.stdout.take().unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines() {
            if line.is_ok_and(|text| text.contains("KUBO_PARENT_READY")) {
                let _ = send.send(());
                break;
            }
        }
    });
    receive
        .recv_timeout(Duration::from_secs(15))
        .expect("owned app fixture failed to start");
    assert!(audit_request(port, "kubo-smoke.localhost", "/").contains("REAL-PHP-42"));
    let worker =
        std::thread::spawn(move || audit_request(port, "kubo-smoke.localhost", "/slow.php"));
    let until = Instant::now() + Duration::from_secs(2);
    while !Path::new(&path).join("public/worker.started").exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(Path::new(&path).join("public/worker.started").exists());
    parent.0.kill().unwrap(); // SIGKILL: no Drop, shutdown callback or exit event in the app.
    parent.0.wait().unwrap();
    let until = Instant::now() + Duration::from_secs(6);
    while TcpStream::connect(("127.0.0.1", port)).is_ok() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
    assert!(!worker.join().unwrap().contains("WORKER_SURVIVED"));
    assert!(TcpStream::connect(("127.0.0.1", foreign_port)).is_ok());
    assert!(Path::new(&path).join("public/index.php").is_file());
}

#[test]
fn hosts_transform_touches_only_the_owned_line() {
    assert_eq!(
        hosts::transform("", HostsAction::Add, "app.test").unwrap(),
        "127.0.0.1 app.test # kubo-domain:app.test\n"
    );
    let original = "127.0.0.1 localhost\n10.0.0.2 nas # mine";
    let added = hosts::transform(original, HostsAction::Add, "app.test").unwrap();
    assert_eq!(
        added,
        "127.0.0.1 localhost\n10.0.0.2 nas # mine\n127.0.0.1 app.test # kubo-domain:app.test\n"
    );
    assert_eq!(
        hosts::transform(&added, HostsAction::Remove, "app.test").unwrap(),
        format!("{original}\n")
    );
    let windows = "127.0.0.1 localhost\r\n";
    let added = hosts::transform(windows, HostsAction::Add, "app.test").unwrap();
    assert!(added.ends_with("kubo-domain:app.test\r\n"));
    assert_eq!(
        hosts::transform(&added, HostsAction::Remove, "app.test").unwrap(),
        windows
    );
    for (hosts_file, action, domain) in [
        ("127.0.0.1 app.test\n", HostsAction::Add, "app.test"),
        ("10.0.0.1 app.test\n", HostsAction::Add, "app.test"),
        ("127.0.0.1 app.test\n", HostsAction::Remove, "app.test"),
        ("", HostsAction::Add, "app.localhost"),
        ("", HostsAction::Add, "bank.example.com"),
        ("", HostsAction::Add, "APP.test"),
        ("", HostsAction::Add, "a.test\n1.2.3.4 bank.test"),
    ] {
        assert!(
            hosts::transform(hosts_file, action, domain).is_err(),
            "{domain}"
        );
    }
}

#[test]
fn hosts_entries_are_found_beyond_128_kib() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("hosts");
    let mut content = "0.0.0.0 ads.example\n".repeat(20_000);
    content.push_str("127.0.0.1 app.test\n");
    fs::write(&path, &content).unwrap();
    let text = String::from_utf8(hosts::read(&path).unwrap()).unwrap();
    assert_eq!(
        resolution_from_hosts("app.test", &text),
        "hosts_entry_present"
    );
}

#[test]
fn hosts_edit_requires_the_reviewed_revision_and_keeps_a_backup() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("hosts");
    fs::write(&path, "127.0.0.1 localhost\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    let reviewed = hosts::revision(&fs::read(&path).unwrap());
    assert!(hosts::edit_file(&path, HostsAction::Add, "app.test", "stale").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "127.0.0.1 localhost\n");
    hosts::edit_file(&path, HostsAction::Add, "app.test", &reviewed).unwrap();
    assert!(fs::read_to_string(&path)
        .unwrap()
        .contains("kubo-domain:app.test"));
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("hosts.kubo-backup")).unwrap(),
        "127.0.0.1 localhost\n"
    );
    let link = temp.path().join("link");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let reviewed = hosts::revision(&fs::read(&path).unwrap());
    assert!(hosts::edit_file(&link, HostsAction::Remove, "app.test", &reviewed).is_err());
}

#[test]
fn resolution_apply_checks_consent_state_and_confirms_the_result() {
    let temp = tempfile::tempdir().unwrap();
    let manager = DomainManager::new(temp.path().canonicalize().unwrap().join("kubo")).unwrap();
    manager.inner.lock().unwrap().configs.push(DomainConfig {
        domain: "app.test".into(),
        project_path: "/tmp/app".into(),
        document_root: "/tmp/app".into(),
        port: 8088,
        provider_id: "system-linux".into(),
        target: DomainTarget::Php,
    });
    let path = temp.path().join("hosts");
    fs::write(&path, "127.0.0.1 localhost\n").unwrap();
    let revision = hosts::revision(&fs::read(&path).unwrap());
    let never =
        |_: HostsAction, _: &str, _: &str| -> Result<(), String> { panic!("not consented") };
    assert!(manager
        .apply_resolution_with("app.test", HostsAction::Add, "stale", &path, never)
        .is_err());
    assert!(manager
        .apply_resolution_with("app.test", HostsAction::Remove, &revision, &path, never)
        .is_err());
    assert!(manager
        .apply_resolution_with("other.test", HostsAction::Add, &revision, &path, never)
        .is_err());
    // A dialog that reports success without writing must not be shown as applied.
    assert!(manager
        .apply_resolution_with(
            "app.test",
            HostsAction::Add,
            &revision,
            &path,
            |_, _, _| Ok(())
        )
        .is_err());
    let plan = manager
        .apply_resolution_with("app.test", HostsAction::Add, &revision, &path, |a, d, r| {
            hosts::edit_file(&path, a, d, r)
        })
        .unwrap();
    assert!(plan.applied);
    assert_eq!(plan.action.as_deref(), Some("remove"));
}

#[test]
fn fpm_provider_forwards_authorization_and_reuses_its_socket_folder() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().canonicalize().unwrap();
    write_fpm_config(&folder, &None).unwrap();
    let first = fpm_socket(&folder).unwrap();
    write_fpm_config(&folder, &None).unwrap();
    assert_eq!(fpm_socket(&folder).unwrap(), first);
    let config = apache_config(
        &DomainConfig {
            domain: "app.localhost".into(),
            project_path: "/tmp/app".into(),
            document_root: "/tmp/app".into(),
            port: 8088,
            provider_id: "kubo-test".into(),
            target: DomainTarget::Php,
        },
        &Provider {
            id: "kubo-test".into(),
            label: "test".into(),
            apache: "/unused".into(),
            modules: "/unused".into(),
            php: "/unused".into(),
            ini: None,
            fpm: Some("/unused".into()),
        },
        &folder,
        &folder,
        "prefork.c\nunixd.c\nmod_authz_core.c\nmod_authz_host.c\nmod_dir.c\nmod_mime.c\nmod_rewrite.c\nmod_alias.c\nmod_proxy.c\nmod_proxy_fcgi.c\n",
    )
    .unwrap();
    assert!(config.contains("CGIPassAuth On"));
    assert!(config.contains("application/pdf .pdf"));
    let _ = fs::remove_dir(first.parent().unwrap());
}

#[test]
fn php_settings_are_validated_stored_and_removed_with_the_domain() {
    let (temp, manager) = manager();
    let Some(provider) = available() else {
        return;
    };
    let path = project(&temp);
    manager.create(input(path, provider.id, 18471)).unwrap();
    let domain = manager.list().unwrap()[0].config.domain.clone();
    assert_eq!(manager.php_settings(&domain).unwrap(), None);
    let mut settings = PhpSettings {
        memory_limit_mb: 256,
        upload_max_mb: 64,
        timezone: "America/Bogota".into(),
        ..PhpSettings::default()
    };
    manager
        .save_php_settings(&domain, Some(settings.clone()))
        .unwrap();
    assert_eq!(
        manager.php_settings(&domain).unwrap(),
        Some(settings.clone())
    );
    settings.timezone = "x\"\nLoadModule".into();
    assert!(manager.save_php_settings(&domain, Some(settings)).is_err());
    manager.remove(&domain).unwrap();
    assert!(!manager.root.join(domain).exists());
}

#[test]
#[ignore = "Starts only an owned Apache/mod_php against a temporary project. Run explicitly on a compatible installation."]
fn real_php_settings_reach_the_running_site() {
    let (temp, manager) = manager();
    let provider = available().expect("Apache and PHP are required");
    let path = project(&temp);
    std::fs::write(
        std::path::Path::new(&path).join("public/index.php"),
        "<?php echo ini_get('memory_limit'),'|',ini_get('upload_max_filesize'),'|',ini_get('post_max_size'),'|',ini_get('max_execution_time'),'|',ini_get('date.timezone'),'|',ini_get('display_errors');",
    )
    .unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    manager.create(input(path, provider.id, port)).unwrap();
    let domain = manager.list().unwrap()[0].config.domain.clone();
    manager
        .save_php_settings(
            &domain,
            Some(PhpSettings {
                memory_limit_mb: 300,
                upload_max_mb: 40,
                max_execution_seconds: 90,
                display_errors: true,
                timezone: "America/Bogota".into(),
            }),
        )
        .unwrap();
    let started = manager.start(&domain).unwrap();
    assert_eq!(started.error, None);
    assert!(manager.save_php_settings(&domain, None).is_err());
    let response = audit_request(port, &domain, "/index.php");
    manager.stop(&domain).unwrap();
    assert!(
        response.contains("300M|40M|48M|90|America/Bogota|1"),
        "{response}"
    );
}
#[test]
fn update_changes_a_stopped_domain_but_never_its_name() {
    let (temp, m) = manager();
    let Some(p) = available() else {
        return;
    };
    let path = project(&temp);
    let created = m.create(input(path.clone(), p.id.clone(), 18090)).unwrap();
    let change = input(path.clone(), p.id.clone(), 18091);
    let updated = m.update(&created.config.domain, change.clone()).unwrap();
    assert_eq!(updated.config.port, 18091);
    assert_eq!(updated.state, "stopped");
    assert!(m
        .update(
            &created.config.domain,
            input(path.clone(), "unknown".into(), 18091)
        )
        .is_err());
    let mut renamed = change;
    renamed.domain = "otro.localhost".into();
    assert!(m.update(&created.config.domain, renamed).is_err());
    assert!(m
        .update("no-existe.localhost", input(path, p.id, 18092))
        .is_err());
    let reloaded = DomainManager::new(m.root.clone()).unwrap();
    assert_eq!(reloaded.list().unwrap()[0].config.port, 18091);
    assert!(reloaded.detect().is_ok());
}

mod targets;
