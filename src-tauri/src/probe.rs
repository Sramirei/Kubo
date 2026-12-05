use std::io::Read;
#[cfg(not(windows))]
use std::{
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

#[cfg(windows)]
mod windows;

pub struct Output {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[cfg(not(windows))]
struct Process(Child);
#[cfg(not(windows))]
impl Drop for Process {
    fn drop(&mut self) {
        #[cfg(unix)]
        // Each probe owns a new process group, so descendants cannot keep pipes open.
        unsafe {
            libc::kill(-(self.0.id() as i32), libc::SIGKILL);
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn bounded_read(reader: impl Read) -> String {
    let mut bytes = Vec::new();
    let _ = reader.take(16384).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(not(windows))]
pub fn run(path: &Path, args: &[&str], timeout: Duration) -> Result<Output, &'static str> {
    if !path.is_absolute() {
        return Err("La ruta del ejecutable debe ser absoluta.");
    }
    let mut command = Command::new(path);
    command
        .args(args)
        .current_dir("/")
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut process = Process(
        command
            .spawn()
            .map_err(|_| "No se pudo ejecutar la sonda. Comprueba permisos y arquitectura.")?,
    );
    let stdout = process.0.stdout.take().ok_or("No se pudo leer la sonda.")?;
    let stderr = process.0.stderr.take().ok_or("No se pudo leer la sonda.")?;
    let stdout = std::thread::spawn(move || bounded_read(stdout));
    let stderr = std::thread::spawn(move || bounded_read(stderr));
    let start = Instant::now();
    let result = loop {
        match process.0.try_wait() {
            Ok(Some(status)) => break Ok(status.code()),
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                break Err("La sonda superó el tiempo permitido. Vuelve a revisar la instalación.")
            }
            Err(_) => break Err("No se pudo comprobar el resultado de la sonda."),
        }
    };
    drop(process);
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    let output = Output {
        code: result?,
        stdout,
        stderr,
    };
    Ok(output)
}

#[cfg(windows)]
pub use windows::run;

pub fn version(service: &str, output: &str) -> Option<String> {
    let text = match service {
        "node" => output.trim().strip_prefix('v')?,
        "php" => output.strip_prefix("PHP ")?,
        "apache" => output.split_once("Apache/")?.1,
        "mysql" => {
            output
                .split_once("Distrib ")
                .or_else(|| output.split_once("Ver "))?
                .1
        }
        "postgresql" => output.split_once("(PostgreSQL) ")?.1,
        "python" => output.strip_prefix("Python ")?,
        "mongodb" => output.split_once("db version v")?.1,
        _ => return None,
    };
    let token: String = text
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || ".-_".contains(*character))
        .take(100)
        .collect();
    (token.starts_with(|character: char| character.is_ascii_digit()) && token.contains('.'))
        .then_some(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_installed_vendor_versions_without_inventing_output() {
        for (id, text, expected) in [
            ("node", "v22.23.2\n", "22.23.2"),
            ("php", "PHP 8.2.4 (cli)", "8.2.4"),
            ("apache", "Server version: Apache/2.4.56 (Unix)", "2.4.56"),
            (
                "mysql",
                "/opt/lampp/sbin/mysqld  Ver 10.4.28-MariaDB for osx",
                "10.4.28-MariaDB",
            ),
            ("postgresql", "postgres (PostgreSQL) 18.6", "18.6"),
        ] {
            assert_eq!(version(id, text).as_deref(), Some(expected));
        }
        assert!(version("node", "error: cannot execute").is_none());
        assert!(version("node", "vnot-a-version").is_none());
    }

    #[test]
    #[cfg(unix)]
    fn kills_a_hanging_process_group_and_bounds_output() {
        let start = std::time::Instant::now();
        assert!(run(Path::new("/bin/sleep"), &["20"], Duration::from_millis(60)).is_err());
        assert!(start.elapsed() < Duration::from_secs(3));
        let output = run(Path::new("/usr/bin/yes"), &["kubo"], Duration::from_secs(1)).unwrap();
        assert!(output.stdout.len() <= 16384);
    }

    #[test]
    #[cfg(unix)]
    fn does_not_inherit_environment_or_shell_cwd() {
        let output = run(Path::new("/usr/bin/env"), &[], Duration::from_secs(1)).unwrap();
        assert_eq!(output.code, Some(0));
        assert!(!output.stdout.contains("HOME="));
        assert!(!output.stdout.contains("NODE_OPTIONS="));
        assert!(!output.stdout.contains("PGPASSWORD="));
        let pwd = run(Path::new("/bin/pwd"), &[], Duration::from_secs(1)).unwrap();
        assert_eq!(pwd.stdout.trim(), "/");
    }
}
