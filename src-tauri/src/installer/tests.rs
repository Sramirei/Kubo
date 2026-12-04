use super::*;
#[test]
fn archive_validation_rejects_escape_and_absolute_paths() {
    assert!(archive::relative_path(std::path::Path::new("../../foreign"), "").is_err());
    assert!(archive::relative_path(std::path::Path::new("/etc/hosts"), "").is_err());
    assert_eq!(
        archive::relative_path(std::path::Path::new("package/bin/server"), "package").unwrap(),
        std::path::PathBuf::from("bin/server")
    );
    assert!(archive::relative_path(std::path::Path::new("other/bin/server"), "package").is_err());
}
#[test]
fn failed_integrity_never_extracts_or_changes_an_external_directory() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("archive.tar.gz");
    std::fs::write(&archive, b"not a gzip").unwrap();
    assert!(archive::verify(&archive, 10, &"a".repeat(64)).is_err());
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}
fn fixture_archive(temp: &Path, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = temp.join("fixture.tar.gz");
    let encoder = flate2::write::GzEncoder::new(
        std::fs::File::create(&path).unwrap(),
        flate2::Compression::default(),
    );
    let mut builder = tar::Builder::new(encoder);
    for (name, bytes) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_path(name).unwrap();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        builder.append(&header, *bytes).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
    path
}
#[test]
fn archive_rejects_duplicate_files_expansion_and_cancel() {
    use std::sync::atomic::AtomicBool;
    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("dest");
    directory(&dest).unwrap();
    let file = fixture_archive(temp.path(), &[("file", b"first"), ("file", b"second")]);
    assert!(archive::extract(&file, &dest, "", 100, &AtomicBool::new(false)).is_err());
    assert_eq!(std::fs::read(dest.join("file")).unwrap(), b"first");
    let file = fixture_archive(temp.path(), &[("oversize", b"large")]);
    assert!(archive::extract(&file, &dest, "", 1, &AtomicBool::new(false)).is_err());
    assert!(!dest.join("oversize").exists());
    assert!(archive::extract(&file, &dest, "", 100, &AtomicBool::new(true)).is_err());
}
#[test]
fn archive_never_follows_external_symlinks() {
    use std::sync::atomic::AtomicBool;
    let temp = tempfile::tempdir().unwrap();
    let external = temp.path().join("external");
    std::fs::write(&external, b"keep").unwrap();
    let dest = temp.path().join("dest");
    directory(&dest).unwrap();
    let file = temp.path().join("symlink.tar.gz");
    let encoder = flate2::write::GzEncoder::new(
        std::fs::File::create(&file).unwrap(),
        flate2::Compression::default(),
    );
    let mut builder = tar::Builder::new(encoder);
    let mut h = tar::Header::new_gnu();
    h.set_path("escape").unwrap();
    h.set_entry_type(tar::EntryType::Symlink);
    h.set_link_name("../external").unwrap();
    h.set_mode(0o777);
    h.set_size(0);
    h.set_cksum();
    builder.append(&h, &[][..]).unwrap();
    builder.into_inner().unwrap().finish().unwrap();
    assert!(archive::extract(&file, &dest, "", 100, &AtomicBool::new(false)).is_err());
    assert_eq!(std::fs::read(external).unwrap(), b"keep");
    assert!(!dest.join("escape").exists());
}
#[test]
fn store_failure_cleans_only_staging_and_lease_rejects_second_owner() {
    use std::sync::atomic::AtomicBool;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("components");
    let store = Store::new(root.clone()).unwrap();
    assert!(Store::new(root.clone()).is_err());
    let artifact = fixture_archive(temp.path(), &[("file", b"data")]);
    let package = Package {
        id: "test-private".into(),
        role: Role::Mysql,
        version: "0".into(),
        platform: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        url: "fixture.tar.gz".into(),
        size: std::fs::metadata(artifact).unwrap().len(),
        sha256: "0".repeat(64),
        strip_prefix: String::new(),
        license: "fixture".into(),
        source: String::new(),
        max_expanded: 100,
        bundled: true,
    };
    assert!(store
        .install_package(
            &package,
            Some(temp.path()),
            &AtomicBool::new(false),
            &mut |_, _, _| {}
        )
        .is_err());
    assert!(!root.join("test-private").exists());
    assert_eq!(std::fs::read_dir(root.join("staging")).unwrap().count(), 0);
    let foreign = root.join("staging/install-foreign");
    directory(&foreign).unwrap();
    write(&foreign.join("keep"), b"keep").unwrap();
    drop(store);
    let store = Store::new(root).unwrap();
    assert_eq!(std::fs::read(foreign.join("keep")).unwrap(), b"keep");
    drop(store);
}
#[test]
#[ignore = "Real package downloads into a fresh disposable root only"]
fn native_install_and_verify_packages() {
    assert_eq!(std::env::var("KUBO_TEST_INSTALLER").as_deref(), Ok("1"));
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().canonicalize().unwrap().join("App data");
    directory(&app).unwrap();
    let store = Store::new(app.join("components")).unwrap();
    let bundle = std::env::var_os("KUBO_TEST_INSTALLER_BUNDLE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/stack"));
    let packages = store.packages();
    assert!(
        packages.iter().any(|p| p.role == Role::Web),
        "Build the actual bundled Apache/PHP package before native acceptance"
    );
    for p in packages {
        let path = store
            .install(
                &p.id,
                Some(&bundle),
                &std::sync::atomic::AtomicBool::new(false),
                |_, _, _| {},
            )
            .unwrap();
        assert_eq!(
            store.installed(&p.id).unwrap().as_deref(),
            Some(path.as_path())
        );
        assert_eq!(
            store
                .install(
                    &p.id,
                    Some(&bundle),
                    &std::sync::atomic::AtomicBool::new(false),
                    |_, _, _| {}
                )
                .unwrap(),
            path
        );
    }
}
#[test]
#[ignore = "Installed packages, supervised services and disposable SQL/HTTP acceptance"]
fn native_installed_stack_roundtrip() {
    assert_eq!(std::env::var("KUBO_TEST_INSTALLER").as_deref(), Ok("1"));
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().canonicalize().unwrap().join("App data");
    directory(&app).unwrap();
    let store = Store::new(app.join("components")).unwrap();
    let bundle = std::env::var_os("KUBO_TEST_INSTALLER_BUNDLE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/stack"));
    for p in store.packages() {
        if !p.bundled {
            if let Some(cache) = std::env::var_os("KUBO_TEST_INSTALLER_CACHE") {
                let mut cached = p.clone();
                cached.bundled = true;
                cached.url = match p.role {
                    Role::Mysql => "mysql.tar.gz",
                    Role::Postgres => "postgres.tar.gz",
                    _ => unreachable!(),
                }
                .into();
                store
                    .install_package(
                        &cached,
                        Some(Path::new(&cache)),
                        &std::sync::atomic::AtomicBool::new(false),
                        &mut |_, _, _| {},
                    )
                    .unwrap();
                continue;
            }
        }
        store
            .install(
                &p.id,
                Some(&bundle),
                &std::sync::atomic::AtomicBool::new(false),
                |_, _, _| {},
            )
            .unwrap();
    }
    let services =
        std::sync::Arc::new(crate::services::Manager::new(app.join("services")).unwrap());
    let controller = std::sync::Arc::new(
        Controller::new(std::sync::Arc::new(store), services.clone(), Some(bundle)).unwrap(),
    );
    let ports: Vec<_> = (0..3)
        .map(|_| std::net::TcpListener::bind("127.0.0.1:0").unwrap())
        .collect();
    let values: Vec<_> = ports
        .iter()
        .map(|p| p.local_addr().unwrap().port())
        .collect();
    assert!(!values.contains(&5432));
    drop(ports);
    let input = || InstallInput {
        components: controller
            .snapshot()
            .unwrap()
            .packages
            .iter()
            .map(|p| p.package.id.clone())
            .collect(),
        web_port: values[0],
        mysql_port: values[1],
        postgres_port: values[2],
        password: "Installer-QA-only-'password\\9".into(),
        consent: true,
    };
    let wait = || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
        loop {
            let view = controller.snapshot().unwrap();
            if view
                .job
                .as_ref()
                .is_some_and(|j| j.status != "running" && j.status != "cancelling")
            {
                return view;
            }
            assert!(std::time::Instant::now() < deadline, "installer timeout");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    };
    // Cancelled preparation keeps its files and registry entry; the wizard explains recovery.
    let mysql_id = controller
        .snapshot()
        .unwrap()
        .packages
        .into_iter()
        .find(|p| p.package.role == Role::Mysql)
        .unwrap()
        .package
        .id;
    let failed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert_ne!(failed_port, 5432);
    assert!(services
        .provision_cancellable(
            crate::services::Input {
                name: "Cancelled installer preparation".into(),
                provider_id: format!("kubo-{mysql_id}"),
                port: failed_port,
                password: input().password
            },
            &std::sync::atomic::AtomicBool::new(true)
        )
        .is_err());
    let failed = services
        .list()
        .unwrap()
        .into_iter()
        .find(|s| s.config.port == failed_port)
        .unwrap();
    let preserved = app.join("services").join(&failed.config.id).join("owner");
    let owner = std::fs::read(&preserved).unwrap();
    let mut blocked = input();
    blocked.components = vec![mysql_id];
    blocked.mysql_port = failed_port;
    controller.start(blocked).unwrap();
    let failure = wait();
    assert_eq!(failure.job.as_ref().unwrap().status, "error");
    assert!(failure.job.unwrap().steps[0]
        .error
        .as_ref()
        .unwrap()
        .contains(&format!("puerto {failed_port} sigue reservado")));
    controller.start(input()).unwrap();
    let done = wait();
    assert_eq!(
        serde_json::to_value(&done.job).unwrap()["status"],
        "complete",
        "{}",
        serde_json::to_string(&done).unwrap()
    );
    assert!(!done.needs_setup);
    assert_eq!(std::fs::read(&preserved).unwrap(), owner);
    let before: Vec<_> = services
        .list()
        .unwrap()
        .into_iter()
        .filter(|s| s.config.id != failed.config.id)
        .collect();
    assert_eq!(before.len(), 3);
    for service in &before {
        assert!(service.healthy, "{:?}", service.error);
        if service.config.kind != crate::services::Kind::Apache {
            services
                .verify_credentials(&service.config.id, &input().password)
                .unwrap();
            assert!(services
                .verify_credentials(&service.config.id, "incorrect-password")
                .is_err());
        }
        if service.config.kind == crate::services::Kind::Mysql {
            native_mysql_data(service.config.port, &input().password, true);
        }
        if service.config.kind == crate::services::Kind::Apache {
            use std::io::{Read, Write};
            let mut http =
                std::net::TcpStream::connect(("127.0.0.1", service.config.port)).unwrap();
            http.set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            write!(
                http,
                "GET / HTTP/1.0\r\nHost: kubo-{}.localhost\r\nConnection: close\r\n\r\n",
                service.config.id
            )
            .unwrap();
            let mut body = String::new();
            http.read_to_string(&mut body).unwrap();
            assert!(body.contains("Kubo: Apache/PHP listo"), "{body}");
            assert!(!body.contains("<?php"));
        }
        let fpm = if service.config.kind == crate::services::Kind::Apache {
            Some(native_fpm_pid(&app, &service.config.id))
        } else {
            None
        };
        assert!(services
            .action(Some(&service.config.id), crate::services::Action::Restart)
            .unwrap()[0]
            .error
            .is_none());
        if let Some(pid) = fpm {
            native_assert_process_stopped(pid);
        }
        if service.config.kind == crate::services::Kind::Mysql {
            native_mysql_data(service.config.port, &input().password, false);
        }
    }
    // Repeating setup retains the exact instances, ports, data and credentials.
    controller.start(input()).unwrap();
    assert_eq!(wait().job.unwrap().status, "complete");
    let after: Vec<_> = services
        .list()
        .unwrap()
        .into_iter()
        .filter(|s| s.config.id != failed.config.id)
        .collect();
    assert_eq!(after.len(), 3);
    assert_eq!(
        before.iter().map(|s| &s.config.id).collect::<Vec<_>>(),
        after.iter().map(|s| &s.config.id).collect::<Vec<_>>()
    );
    let preferences = std::fs::read_to_string(app.join("components/preferences.json")).unwrap();
    assert!(!preferences.contains("password"));
    let fpm = after
        .iter()
        .find(|s| s.config.kind == crate::services::Kind::Apache)
        .map(|s| native_fpm_pid(&app, &s.config.id))
        .unwrap();
    controller.shutdown();
    native_assert_process_stopped(fpm);
}
#[cfg(unix)]
#[test]
fn archive_accepts_an_internal_chain_of_file_symlinks() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("chain.tar.gz");
    let dest = temp.path().join("dest");
    directory(&dest).unwrap();
    let encoder = flate2::write::GzEncoder::new(
        std::fs::File::create(&file).unwrap(),
        flate2::Compression::default(),
    );
    let mut builder = tar::Builder::new(encoder);
    let mut h = tar::Header::new_gnu();
    h.set_path("actual").unwrap();
    h.set_mode(0o600);
    h.set_size(4);
    h.set_cksum();
    builder.append(&h, &b"data"[..]).unwrap();
    for (name, target) in [("alias", "second"), ("second", "actual")] {
        let mut h = tar::Header::new_gnu();
        h.set_path(name).unwrap();
        h.set_entry_type(tar::EntryType::Symlink);
        h.set_link_name(target).unwrap();
        h.set_mode(0o777);
        h.set_size(0);
        h.set_cksum();
        builder.append(&h, &[][..]).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
    archive::extract(
        &file,
        &dest,
        "",
        100,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(std::fs::read(dest.join("alias")).unwrap(), b"data");
}
#[test]
fn controller_requires_consent_and_persists_only_preferences() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let store = std::sync::Arc::new(Store::new(root.join("components")).unwrap());
    let services =
        std::sync::Arc::new(crate::services::Manager::new(root.join("services")).unwrap());
    let controller = std::sync::Arc::new(
        Controller::new(
            store.clone(),
            services.clone(),
            Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/stack")),
        )
        .unwrap(),
    );
    assert!(controller.snapshot().unwrap().needs_setup);
    let input = InstallInput {
        components: vec!["file:///foreign".into()],
        web_port: 8088,
        mysql_port: 53306,
        postgres_port: 55432,
        password: "QA-only-never-save".into(),
        consent: false,
    };
    assert!(controller.start(input).is_err());
    let input = InstallInput {
        components: vec!["file:///foreign".into()],
        web_port: 8088,
        mysql_port: 53306,
        postgres_port: 55432,
        password: "QA-only-never-save".into(),
        consent: true,
    };
    assert!(controller.start(input).is_err());
    assert!(!controller.dismiss().unwrap().needs_setup);
    let prefs = std::fs::read_to_string(store.root().join("preferences.json")).unwrap();
    assert!(!prefs.contains("QA-only-never-save"));
    assert!(services.list().unwrap().is_empty());
    controller.shutdown();
    drop(controller);
    drop(services);
    drop(store);
    let store = std::sync::Arc::new(Store::new(root.join("components")).unwrap());
    let services =
        std::sync::Arc::new(crate::services::Manager::new(root.join("services")).unwrap());
    let controller = Controller::new(store, services, None).unwrap();
    assert!(!controller.snapshot().unwrap().needs_setup);
    controller.shutdown();
}
#[cfg(unix)]
#[test]
fn archive_materializes_internal_hardlinks_without_sharing_inodes() {
    use std::os::unix::fs::MetadataExt;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("links.tar.gz");
    let dest = temp.path().join("output");
    directory(&dest).unwrap();
    let encoder = flate2::write::GzEncoder::new(
        std::fs::File::create(&path).unwrap(),
        flate2::Compression::default(),
    );
    let mut tar = tar::Builder::new(encoder);
    let mut header = tar::Header::new_gnu();
    header.set_path("package/actual").unwrap();
    header.set_size(4);
    header.set_mode(0o600);
    header.set_cksum();
    tar.append(&header, &b"data"[..]).unwrap();
    let mut header = tar::Header::new_gnu();
    header.set_path("package/copy").unwrap();
    header.set_link_name("package/actual").unwrap();
    header.set_entry_type(tar::EntryType::Link);
    header.set_size(0);
    header.set_mode(0o600);
    header.set_cksum();
    tar.append(&header, &[][..]).unwrap();
    tar.into_inner().unwrap().finish().unwrap();
    archive::extract(
        &path,
        &dest,
        "package",
        100,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(std::fs::read(dest.join("copy")).unwrap(), b"data");
    assert_ne!(
        std::fs::metadata(dest.join("actual")).unwrap().ino(),
        std::fs::metadata(dest.join("copy")).unwrap().ino()
    );
}
#[test]
fn installer_rejects_older_or_unknown_macos_versions() {
    assert!(!jobs::supported_macos_version("14.7.4"));
    assert!(!jobs::supported_macos_version("unknown"));
    assert!(jobs::supported_macos_version("15.0"));
    assert!(jobs::supported_macos_version("26.4.1"));
}

fn native_mysql_data(port: u16, password: &str, create: bool) {
    use mysql_async::{prelude::Queryable, OptsBuilder, Pool};
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async{
  let pool=Pool::new(OptsBuilder::default().ip_or_hostname("127.0.0.1").tcp_port(port).prefer_socket(false).user(Some("root")).pass(Some(password)));let mut conn=pool.get_conn().await.unwrap();
  if create {conn.query_drop("CREATE DATABASE kubo_installer_qa").await.unwrap();conn.query_drop("CREATE TABLE kubo_installer_qa.persisted(id INT PRIMARY KEY, value VARCHAR(100))").await.unwrap();conn.query_drop("INSERT INTO kubo_installer_qa.persisted VALUES (1,'disposable fixture')").await.unwrap();}
  let value:Option<String>=conn.query_first("SELECT value FROM kubo_installer_qa.persisted WHERE id=1").await.unwrap();assert_eq!(value.as_deref(),Some("disposable fixture"));drop(conn);pool.disconnect().await.unwrap();
 });
}

fn native_fpm_pid(app: &Path, id: &str) -> libc::pid_t {
    std::fs::read_to_string(
        app.join("services")
            .join(id)
            .join("apache")
            .join(format!("kubo-{id}.localhost"))
            .join("php-fpm.pid"),
    )
    .unwrap()
    .trim()
    .parse()
    .unwrap()
}
fn native_assert_process_stopped(pid: libc::pid_t) {
    assert!(pid > 1);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while unsafe { libc::kill(pid, 0) } == 0 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        unsafe { libc::kill(pid, 0) },
        -1,
        "owned FPM must stop with its Apache supervisor"
    );
}

#[test]
fn generated_platform_catalog_is_readable_and_complete() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "resources/stack/{}-{}/catalog.generated.json",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    if !file.exists() {
        return;
    }
    let packages = catalog::packages()
        .into_iter()
        .filter(|p| p.platform == std::env::consts::OS && p.arch == std::env::consts::ARCH)
        .collect::<Vec<_>>();
    if cfg!(target_os = "linux") {
        assert_eq!(packages.len(), 3);
        assert!(packages.iter().all(|p| p.bundled));
    }
    assert!(packages.iter().any(|p| p.role == Role::Web));
}
