//! A private stdin pipe ties an owned Apache group to the lifetime of Kubo.
use super::*;
#[cfg(unix)]
use std::{
    io::{BufRead, BufReader},
    sync::mpsc,
};

pub(super) const MODE: &str = "--kubo-domain-supervisor";
const HEADER_LIMIT: u64 = 8192;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    provider_id: String,
    folder: PathBuf,
    #[serde(default)]
    components: Option<PathBuf>,
    /// Estáticos y proxy no arrancan PHP-FPM aunque el paquete lo incluya.
    php: bool,
}

pub(super) fn spawn_with_components(
    provider_id: &str,
    folder: &Path,
    components: Option<&Path>,
    php: bool,
) -> Result<Child, String> {
    let launch = Launch {
        provider_id: provider_id.into(),
        folder: fs::canonicalize(folder).map_err(io_error)?,
        components: components.map(Path::to_path_buf),
        php,
    };
    let mut header = serde_json::to_vec(&launch).map_err(io_error)?;
    header.push(b'\n');
    if header.len() as u64 > HEADER_LIMIT {
        return Err("La ruta de configuración es demasiado larga.".into());
    }
    #[cfg(not(test))]
    let executable = std::env::current_exe().map_err(io_error)?;
    #[cfg(test)]
    let executable = std::env::var_os("KUBO_TEST_SERVICE_BINARY")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_exe().map_err(io_error)?);
    let mut command = Command::new(executable);
    command.env_clear();
    #[cfg(not(test))]
    command.arg(MODE);
    #[cfg(test)]
    if std::env::var_os("KUBO_TEST_SERVICE_BINARY").is_some() {
        command.arg(MODE);
    } else {
        command
            .args([
                "--exact",
                "domains::supervisor::tests::supervisor_entry",
                "--ignored",
                "--nocapture",
            ])
            .env("KUBO_DOMAIN_SUPERVISOR_FIXTURE", "1");
    }
    command
        .env_remove("KUBO_DOMAIN_PARENT_FIXTURE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // No shell, inherited app environment or external helper installation.
    command
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("LC_ALL", "C");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(io_error)?;
    let written = child
        .stdin
        .as_mut()
        .ok_or_else(|| "No se pudo crear la tubería de propiedad.".to_owned())
        .and_then(|pipe| pipe.write_all(&header).map_err(io_error));
    if let Err(error) = written {
        drop(child.stdin.take());
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok(child)
}

pub(super) fn run() -> i32 {
    match supervise() {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "No se pudo supervisar Apache: {error}");
            1
        }
    }
}

// FPM calls setsid even in foreground mode. Give it an anchored private group
// before exec and retain its unreaped Child until all group signals are sent.
#[cfg(unix)]
struct FpmChild(Child);
#[cfg(unix)]
impl FpmChild {
    fn terminate(&self) {
        unsafe {
            libc::kill(-(self.0.id() as libc::pid_t), libc::SIGTERM);
        }
    }
    fn alive(&self) -> bool {
        let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::zeroed();
        let result = unsafe {
            libc::waitid(
                libc::P_PID,
                self.0.id(),
                info.as_mut_ptr(),
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        result == 0 && unsafe { info.assume_init().si_pid() } == 0
    }
}
#[cfg(unix)]
impl Drop for FpmChild {
    fn drop(&mut self) {
        let group = self.0.id() as libc::pid_t;
        self.terminate();
        let until = Instant::now() + Duration::from_millis(250);
        while self.alive() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        // The master is deliberately not reaped yet: its ID cannot be reused here.
        unsafe {
            libc::kill(-group, libc::SIGKILL);
        }
        let until = Instant::now() + Duration::from_millis(250);
        while matches!(self.0.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(not(unix))]
fn supervise() -> Result<(), String> {
    Err("El supervisor de dominios requiere macOS o Linux.".into())
}

#[cfg(unix)]
fn supervise() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    // Never signal the terminal's group when this internal mode is called directly.
    if unsafe { libc::getpgrp() != libc::getpid() } {
        return Err("El supervisor necesita un grupo de proceso privado.".into());
    }
    let mut reader = BufReader::new(std::io::stdin());
    let mut header = Vec::new();
    reader
        .by_ref()
        .take(HEADER_LIMIT)
        .read_until(b'\n', &mut header)
        .map_err(io_error)?;
    if header.last() != Some(&b'\n') {
        return Err("El mensaje de inicio está incompleto o supera el límite.".into());
    }
    let launch: Launch =
        serde_json::from_slice(&header).map_err(|_| "Mensaje de inicio inválido.")?;
    let folder = fs::canonicalize(&launch.folder).map_err(io_error)?;
    if folder != launch.folder {
        return Err("La carpeta del supervisor cambió.".into());
    }
    let config = folder.join("httpd.conf");
    reject_symlink(&config)?;
    if !config.is_file() {
        return Err("No existe la configuración propia de Apache.".into());
    }
    let p = provider_with_components(&launch.provider_id, launch.components.as_deref())?;
    let apache_config = safe_path(&config)?;
    let fpm_binary = p.fpm.as_ref().filter(|_| launch.php);
    let mut fpm = if let Some(binary) = fpm_binary {
        let config = folder.join("php-fpm.conf");
        reject_symlink(&config)?;
        fpm_socket(&folder)?;
        Some(FpmChild(
            Command::new(binary)
                .process_group(0)
                .args(["-n", "--nodaemonize", "--fpm-config"])
                .arg(config)
                .env_clear()
                .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
                .env("LC_ALL", "C")
                .current_dir(&folder)
                .stdin(Stdio::null())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()
                .map_err(io_error)?,
        ))
    } else {
        None
    };
    // Apache inherits the supervisor's private group, never stdin's ownership pipe.
    let child = Command::new(&p.apache)
        .args(["-f", &apache_config, "-DFOREGROUND"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("LC_ALL", "C")
        .current_dir(&folder)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "No se pudo iniciar Apache: {error}");
            unsafe {
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
                libc::kill(0, libc::SIGTERM);
            }
            drop(fpm.take());
            unsafe {
                libc::kill(0, libc::SIGKILL);
            }
            return Err(io_error(error));
        }
    };
    // Installed after spawning: Apache/PHP retain their normal SIGTERM disposition.
    // This process must survive the TERM it sends to its own private group.
    unsafe {
        libc::signal(libc::SIGTERM, libc::SIG_IGN);
    }
    let (closed, owner) = mpsc::channel();
    let watch = std::thread::Builder::new()
        .name("kubo-domain-owner".into())
        .spawn(move || {
            let mut byte = [0];
            let _ = reader.read(&mut byte);
            let _ = closed.send(());
        });
    let result = match watch {
        Err(error) => Err(io_error(error)),
        Ok(_) => loop {
            if fpm.as_mut().is_some_and(|child| !child.alive()) {
                break Err("PHP-FPM se cerró inesperadamente.".into());
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    break if status.success() {
                        Ok(())
                    } else {
                        Err("Apache se cerró inesperadamente.".into())
                    }
                }
                Err(error) => break Err(io_error(error)),
                Ok(None) => {}
            }
            match owner.recv_timeout(Duration::from_millis(50)) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break Ok(()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        },
    };
    // This supervisor is still a live group leader, anchoring the group's identity
    // even when the Apache master has already exited. Never read a persisted PID.
    unsafe {
        libc::kill(0, libc::SIGTERM);
    }
    if let Some(fpm) = &fpm {
        fpm.terminate();
    }
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until
        && (!matches!(child.try_wait(), Ok(Some(_))) || fpm.as_ref().is_some_and(FpmChild::alive))
    {
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(fpm.take());
    if let Err(error) = result {
        let _ = writeln!(std::io::stderr(), "{error}");
    }
    if fpm_binary.is_some() {
        if let Ok(socket) = fpm_socket(&folder) {
            let _ = fs::remove_file(&socket);
            if let Some(parent) = socket.parent() {
                let _ = fs::remove_dir(parent);
            }
        }
    }
    // Always tear down the anchored group, including any workers that outlived
    // the master. This also ends the supervisor; normal parent cleanup expects it.
    unsafe {
        libc::kill(0, libc::SIGKILL);
    }
    Err("No se confirmó la parada del grupo Apache.".into())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn fpm_group_is_stopped_even_after_its_master_exits() {
        use std::os::unix::process::CommandExt;
        let child = Command::new("/bin/sh")
            .args(["-c", "sleep 60 & exit 0"])
            .process_group(0)
            .spawn()
            .unwrap();
        let group = child.id() as libc::pid_t;
        let fpm = FpmChild(child);
        let until = Instant::now() + Duration::from_secs(2);
        while fpm.alive() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!fpm.alive());
        drop(fpm);
        let until = Instant::now() + Duration::from_secs(2);
        while unsafe { libc::kill(-group, 0) } == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            unsafe { libc::kill(-group, 0) },
            -1,
            "FPM descendants must not survive their owned group"
        );
    }
    #[test]
    #[ignore = "Internal entry for a separate owned supervisor process, not a standalone test."]
    fn supervisor_entry() {
        if std::env::var("KUBO_DOMAIN_SUPERVISOR_FIXTURE").as_deref() == Ok("1") {
            std::process::exit(run());
        }
    }
}
