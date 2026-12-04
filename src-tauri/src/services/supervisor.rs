//! An owned group plus a private stdin lease survives abrupt parent termination.
use super::*;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
pub(super) const MODE: &str = "--kubo-service-supervisor";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    root: PathBuf,
    id: String,
    initialize: bool,
    password: String,
    #[serde(default)]
    bootstrap: bool,
}
pub(super) struct Running {
    pub child: Child,
    pub logs: Arc<Mutex<VecDeque<u8>>>,
}
impl Running {
    pub fn spawn(
        root: &Path,
        id: &str,
        initialize: bool,
        password: String,
    ) -> Result<Self, String> {
        Self::spawn_inner(root, id, initialize, password, false)
    }
    pub fn bootstrap(root: &Path, id: &str) -> Result<Self, String> {
        Self::spawn_inner(root, id, false, String::new(), true)
    }
    fn spawn_inner(
        root: &Path,
        id: &str,
        initialize: bool,
        password: String,
        bootstrap: bool,
    ) -> Result<Self, String> {
        let launch = Launch {
            root: root.to_owned(),
            id: id.into(),
            initialize,
            password,
            bootstrap,
        };
        let mut header = serde_json::to_vec(&launch).map_err(error)?;
        header.push(b'\n');
        if header.len() > 8192 {
            return Err("Mensaje de inicio demasiado largo.".into());
        }
        #[cfg(not(test))]
        let executable = std::env::current_exe().map_err(error)?;
        #[cfg(test)]
        let executable = std::env::var_os("KUBO_TEST_SERVICE_BINARY")
            .map(PathBuf::from)
            .unwrap_or(std::env::current_exe().map_err(error)?);
        let mut cmd = Command::new(executable);
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("LC_ALL", "C");
        #[cfg(not(test))]
        cmd.arg(MODE);
        #[cfg(test)]
        if std::env::var_os("KUBO_TEST_SERVICE_BINARY").is_some() {
            cmd.arg(MODE);
        } else {
            cmd.args([
                "--exact",
                "services::supervisor::tests::entry",
                "--ignored",
                "--nocapture",
            ])
            .env("KUBO_SERVICE_FIXTURE", "1");
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(error)?;
        if child
            .stdin
            .as_mut()
            .ok_or("No se creó la tubería privada.")?
            .write_all(&header)
            .is_err()
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("No se pudo enviar el inicio privado.".into());
        }
        let logs = Arc::new(Mutex::new(VecDeque::new()));
        for mut pipe in [
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let target = logs.clone();
            std::thread::spawn(move || {
                let mut bytes = [0; 1024];
                while let Ok(n) = pipe.read(&mut bytes) {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut q) = target.lock() {
                        q.extend(&bytes[..n]);
                        while q.len() > 16384 {
                            q.pop_front();
                        }
                    }
                }
            });
        }
        Ok(Self { child, logs })
    }
    pub fn stop(&mut self) {
        drop(self.child.stdin.take());
        let until = Instant::now() + Duration::from_secs(12);
        while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(25));
        }
        if matches!(self.child.try_wait(), Ok(None)) {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(self.child.id() as i32), libc::SIGKILL);
            }
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}
pub(super) fn run() -> i32 {
    if supervise().is_err() {
        eprintln!("No se pudo iniciar o preparar la instancia PostgreSQL propia.");
        return 1;
    }
    0
}
fn supervise() -> Result<(), String> {
    #[cfg(unix)]
    if unsafe { libc::getpgrp() != libc::getpid() } {
        return Err("Se requiere grupo propio.".into());
    }
    let mut reader = BufReader::new(std::io::stdin());
    let mut header = Vec::new();
    reader
        .by_ref()
        .take(8192)
        .read_until(b'\n', &mut header)
        .map_err(error)?;
    if header.last() != Some(&b'\n') {
        return Err("Inicio inválido.".into());
    }
    let launch: Launch = serde_json::from_slice(&header).map_err(error)?;
    private_existing(&launch.root)?;
    if read(&launch.root.join("owner"))? != b"kubo-services-v1" {
        return Err("Raíz ajena.".into());
    }
    let config = config(&launch.root, &launch.id)?;
    if config.kind == Kind::Apache {
        return Err("Proveedor inválido.".into());
    }
    let provider = providers::resolve_for(&launch.root, &config.provider_id)?;
    if provider.kind != config.kind || provider.major != config.major {
        return Err("La versión o tipo del proveedor cambió.".into());
    }
    let f = folder(&launch.root, &launch.id)?;
    let data = f.join("data");
    if launch.bootstrap && (launch.initialize || config.kind != Kind::Mysql) {
        return Err("Fase de preparación inválida.".into());
    }
    let mut cmd;
    if config.kind == Kind::Mysql {
        if !launch.password.is_empty() {
            return Err("MySQL no recibe contraseñas por el lanzador.".into());
        }
        let base = provider.bin.parent().ok_or("Proveedor MySQL inválido.")?;
        cmd = Command::new(provider.bin.join("mysqld"));
        cmd.arg("--no-defaults")
            .arg(format!("--basedir={}", base.display()))
            .arg(format!("--datadir={}", data.display()));
        if launch.initialize {
            if data.exists() {
                return Err("No se inicializa un datadir existente.".into());
            }
            directory(&data)?;
            cmd.args([
                "--initialize-insecure",
                "--innodb-buffer-pool-size=32M",
                "--innodb-log-buffer-size=8M",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        } else {
            private_existing(&data)?;
            regular(&f.join(if launch.bootstrap {
                "initialized"
            } else {
                "ready"
            }))?;
            if read(&data.join("KUBO_VERSION"))? != config.major.as_bytes() {
                return Err("Datos MySQL de otra versión.".into());
            }
            let sock = socket(&launch.root, &config.id)?.join("mysql.sock");
            cmd.arg(format!("--socket={}", sock.display()))
                .arg(format!("--pid-file={}", f.join("mysql.pid").display()))
                .arg(format!("--port={}", config.port))
                .args([
                    "--bind-address=127.0.0.1",
                    "--skip-name-resolve",
                    "--mysqlx=0",
                    "--skip-log-bin",
                    "--general-log=0",
                    "--slow-query-log=0",
                    "--log-error-verbosity=2",
                    "--innodb-buffer-pool-size=32M",
                    "--innodb-redo-log-capacity=32M",
                    "--innodb-log-buffer-size=8M",
                    "--max-connections=20",
                    "--local-infile=0",
                    "--secure-file-priv=NULL",
                ]);
            if launch.bootstrap {
                cmd.arg("--skip-networking");
            }
            cmd.stdin(Stdio::null());
            if launch.bootstrap {
                cmd.stdout(Stdio::null()).stderr(Stdio::null());
            } else {
                cmd.stdout(Stdio::inherit()).stderr(Stdio::inherit());
            }
        }
    } else if launch.initialize {
        if data.exists()
            || launch.password.len() < 8
            || launch.password.len() > 1024
            || launch.password.contains(['\r', '\n', '\0'])
        {
            return Err("Preparación inválida.".into());
        }
        cmd = Command::new(provider.bin.join("initdb"));
        cmd.arg("-D")
            .arg(&data)
            .args([
                "--encoding=UTF8",
                "--no-locale",
                "--auth-local=peer",
                "--auth-host=scram-sha-256",
                "--pwfile=/dev/stdin",
                "-U",
                &config.user,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    } else {
        if !launch.password.is_empty() {
            return Err("Inicio inválido.".into());
        }
        regular(&f.join("ready"))?;
        private_existing(&data)?;
        if String::from_utf8(read(&data.join("PG_VERSION"))?)
            .map_err(error)?
            .trim()
            != config.major
        {
            return Err("Datos de otra versión.".into());
        }
        regular(&f.join("postgresql.conf"))?;
        regular(&f.join("pg_hba.conf"))?;
        let sock = socket(&launch.root, &config.id)?;
        cmd = Command::new(provider.bin.join("postgres"));
        cmd.arg("-D")
            .arg(&data)
            .args(["-h", "127.0.0.1", "-p", &config.port.to_string(), "-k"])
            .arg(sock)
            .arg("-c")
            .arg(format!(
                "config_file={}",
                f.join("postgresql.conf").display()
            ))
            .arg("-c")
            .arg(format!("hba_file={}", f.join("pg_hba.conf").display()))
            .args([
                "-c",
                "logging_collector=off",
                "-c",
                "log_statement=none",
                "-c",
                "log_min_error_statement=panic",
                "-c",
                "unix_socket_permissions=0700",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
    }
    let mut child = cmd
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("LC_ALL", "C")
        .current_dir(&f)
        .spawn()
        .map_err(error)?;
    if launch.initialize && config.kind == Kind::Postgres {
        if let Some(mut input) = child.stdin.take() {
            let _ = writeln!(input, "{}", launch.password);
        }
    }
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGTERM, libc::SIG_IGN);
    }
    let (closed, owner) = std::sync::mpsc::channel();
    let watcher = std::thread::Builder::new()
        .name("kubo-service-owner".into())
        .spawn(move || {
            let mut byte = [0];
            let _ = reader.read(&mut byte);
            let _ = closed.send(());
        });
    let mut success = false;
    if watcher.is_ok() {
        loop {
            // Prefer cancellation to publishing the completion marker.
            if !matches!(owner.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
                break;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    success = status.success();
                    break;
                }
                Err(_) => break,
                Ok(None) => {}
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    if launch.initialize && success {
        if config.kind == Kind::Mysql {
            write(&data.join("KUBO_VERSION"), config.major.as_bytes())?;
            write(&f.join("initialized"), b"initialized-v1")?;
        } else {
            write(&f.join("ready"), b"initialized-v1")?;
        }
    }
    // The supervisor is the live group anchor; never read PID files or kill a port owner.
    #[cfg(unix)]
    unsafe {
        libc::kill(
            0,
            if config.kind == Kind::Postgres {
                libc::SIGINT
            } else {
                libc::SIGTERM
            },
        );
    }
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(25));
    }
    #[cfg(unix)]
    unsafe {
        libc::kill(0, libc::SIGKILL);
    }
    Err("El grupo debe terminar con su supervisor.".into())
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "Internal process entry"]
    fn entry() {
        if std::env::var("KUBO_SERVICE_FIXTURE").as_deref() == Ok("1") {
            std::process::exit(super::run());
        }
    }
}
