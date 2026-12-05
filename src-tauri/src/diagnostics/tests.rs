use super::*;
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

#[test]
fn windows_version_probes_allow_cold_start_without_changing_unix_budgets() {
    assert_eq!(version_timeout("PATH", "windows"), Duration::from_secs(8));
    assert_eq!(version_timeout("XAMPP", "windows"), Duration::from_secs(8));
    assert_eq!(
        version_timeout("PATH", "macos"),
        Duration::from_millis(1500)
    );
    assert_eq!(
        version_timeout("PATH", "linux"),
        Duration::from_millis(1500)
    );
    assert_eq!(version_timeout("XAMPP", "macos"), Duration::from_secs(12));
}

#[test]
fn windows_finds_exe_in_unicode_paths_without_accepting_batch_scripts() {
    let fixture = Fixture::new();
    let bin = fixture.0.join("Herramientas de José");
    std::fs::create_dir(&bin).unwrap();
    std::fs::write(bin.join("node.cmd"), "must never run").unwrap();
    std::fs::write(bin.join("node"), "not a Windows executable").unwrap();
    assert_eq!(
        find_binary_for(&["node"], std::slice::from_ref(&bin), "windows").0,
        BinaryStatus::NotFound
    );
    let exe = bin.join("node.exe");
    std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    assert_eq!(
        find_binary_for(&["node"], &[bin], "windows"),
        (
            BinaryStatus::Detected,
            Some(exe.to_string_lossy().into_owned())
        )
    );
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = env::temp_dir().join(format!(
            "kubo-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn missing_is_not_found_not_stopped() {
    let fixture = Fixture::new();
    assert_eq!(
        find_binary(&["mysqld"], std::slice::from_ref(&fixture.0)),
        (BinaryStatus::NotFound, None)
    );
}

#[test]
fn ignores_relative_directories() {
    assert_eq!(
        find_binary(&["node"], &[PathBuf::from("."), PathBuf::from("")]),
        (BinaryStatus::NotFound, None)
    );
}

#[test]
#[cfg(unix)]
fn detects_executable_without_running_it() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    let path = fixture.0.join("mysqld");
    std::fs::write(&path, "this is deliberately not a program").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        find_binary(&["mysqld"], std::slice::from_ref(&fixture.0)).0,
        BinaryStatus::NotFound
    );
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        find_binary(&["mysqld"], std::slice::from_ref(&fixture.0)),
        (
            BinaryStatus::Detected,
            Some(path.to_string_lossy().into_owned())
        )
    );
}

#[test]
fn directories_are_not_binaries() {
    let fixture = Fixture::new();
    std::fs::create_dir(fixture.0.join("httpd")).unwrap();
    assert_eq!(
        find_binary(&["httpd"], std::slice::from_ref(&fixture.0)).0,
        BinaryStatus::NotFound
    );
}

#[test]
fn detects_a_real_open_loopback_port() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    assert_eq!(
        probe_address(listener.local_addr().unwrap()),
        PortStatus::Open
    );
}

#[test]
fn detects_a_closed_loopback_port() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    #[cfg(unix)]
    assert_eq!(probe_address(address), PortStatus::Closed);
    #[cfg(windows)]
    {
        // A bounded Windows connect may time out before the stack confirms refusal.
        // Unknown is valid evidence; never fabricate Closed from a timeout.
        let started = std::time::Instant::now();
        assert!(matches!(
            probe_address(address),
            PortStatus::Closed | PortStatus::Unknown
        ));
        assert!(started.elapsed() < Duration::from_secs(2));
        eprintln!(
            "Windows closed-loopback socket result: {:?}",
            TcpStream::connect_timeout(&address, Duration::from_millis(180)).err()
        );
    }
}

#[test]
fn either_family_open_is_open_and_uncertain_is_not_closed() {
    assert_eq!(
        combine_ports(PortStatus::Closed, PortStatus::Open),
        PortStatus::Open
    );
    assert_eq!(
        combine_ports(PortStatus::Unknown, PortStatus::Closed),
        PortStatus::Unknown
    );
    assert_eq!(
        combine_ports(PortStatus::Closed, PortStatus::Closed),
        PortStatus::Closed
    );
}

#[test]
fn report_does_not_claim_process_ownership_from_version_or_port() {
    let report = inspect();
    assert_eq!(report.services.len(), 7);
    for service in report.services {
        assert_eq!(service.process_status, "unknown");
        assert_eq!(service.ownership, "external");
    }
}

#[test]
#[cfg(unix)]
fn deduplicates_symlinks_and_preserves_preferred_provider() {
    let fixture = Fixture::new();
    let binary = fixture.0.join("node");
    std::fs::write(&binary, "fixture").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let alias = fixture.0.join("alias");
    std::fs::create_dir(&alias).unwrap();
    std::os::unix::fs::symlink(&binary, alias.join("node")).unwrap();
    let dirs = [
        discovery::SearchDirectory {
            path: fixture.0.clone(),
            source: "NVM",
        },
        discovery::SearchDirectory {
            path: alias,
            source: "PATH",
        },
    ];
    let (status, found) = installations(&["node"], &dirs);
    assert_eq!(status, BinaryStatus::Detected);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].source, "NVM");
}

#[test]
#[cfg(unix)]
fn translated_xampp_startup_can_take_longer_than_native_probe() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new();
    let binary = fixture.0.join("php");
    std::fs::write(
        &binary,
        "#!/bin/sh\n/bin/sleep 2\nprintf 'PHP 8.2.4 (cli)\\n'\n",
    )
    .unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = probe::run(
        &binary,
        version_args("php"),
        version_timeout("XAMPP", "macos"),
    )
    .unwrap();
    assert_eq!(
        probe::version("php", &output.stdout).as_deref(),
        Some("8.2.4")
    );
}
