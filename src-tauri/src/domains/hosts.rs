//! Consented edits of the single hosts line Kubo owns for a `.test` domain.
//! The desktop app never runs as root: it asks the OS to run this binary in a
//! narrow helper mode that accepts only an action, a domain and a revision.
use super::*;
use sha2::{Digest, Sha256};

pub(super) const MODE: &str = "--kubo-hosts-helper";
pub(super) const HOSTS: &str = "/etc/hosts";
pub(super) const HOSTS_LIMIT: u64 = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostsAction {
    Add,
    Remove,
}
impl HostsAction {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
        }
    }
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "add" => Ok(Self::Add),
            "remove" => Ok(Self::Remove),
            _ => Err("Acción de resolución no reconocida.".into()),
        }
    }
}

pub(super) fn owned_line(domain: &str) -> String {
    format!("127.0.0.1 {domain} # kubo-domain:{domain}")
}
pub(super) fn has_owned_line(domain: &str, hosts: &str) -> bool {
    let line = owned_line(domain);
    hosts.lines().any(|candidate| candidate == line)
}
pub(super) fn revision(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
/// Reads at most `HOSTS_LIMIT` bytes. Large ad-blocking hosts files are common.
pub(super) fn read(path: &Path) -> Result<Vec<u8>, String> {
    let failed = |_| "No se pudo leer el archivo hosts.".to_string();
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(failed)?
        .take(HOSTS_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > HOSTS_LIMIT {
        return Err("El archivo hosts supera el límite de 8 MiB que Kubo revisa.".into());
    }
    Ok(bytes)
}
/// Pure transformation: every byte that is not Kubo's own line is preserved.
#[cfg(unix)]
pub(super) fn transform(hosts: &str, action: HostsAction, domain: &str) -> Result<String, String> {
    if validate_domain(domain)? != domain || !domain.ends_with(".test") {
        return Err("Solo se editan dominios .test registrados en minúsculas.".into());
    }
    match action {
        HostsAction::Add => {
            if resolution_from_hosts(domain, hosts) != "hosts_entry_required" {
                return Err("El archivo hosts ya menciona este dominio; no se modifica.".into());
            }
            let newline = if hosts.contains("\r\n") { "\r\n" } else { "\n" };
            let mut next = hosts.to_owned();
            if !next.is_empty() && !next.ends_with('\n') {
                next.push_str(newline);
            }
            next.push_str(&owned_line(domain));
            next.push_str(newline);
            Ok(next)
        }
        HostsAction::Remove => {
            let line = owned_line(domain);
            let next: String = hosts
                .split_inclusive('\n')
                .filter(|part| part.trim_end_matches(['\r', '\n']) != line)
                .collect();
            if next.len() == hosts.len() {
                return Err("No existe la línea marcada por Kubo; no se modifica nada.".into());
            }
            Ok(next)
        }
    }
}
/// Applies one reviewed change. Fails if the file differs from the reviewed one.
#[cfg(unix)]
pub(super) fn edit_file(
    path: &Path,
    action: HostsAction,
    domain: &str,
    reviewed: &str,
) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    reject_symlink(path)?;
    let metadata = fs::metadata(path).map_err(|_| "No se pudo leer el archivo hosts.")?;
    if !metadata.is_file() {
        return Err("El archivo hosts no es un archivo regular.".into());
    }
    let bytes = read(path)?;
    if revision(&bytes) != reviewed {
        return Err("El archivo hosts cambió desde la revisión. Revisa de nuevo.".into());
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "El archivo hosts no es UTF-8; edítalo manualmente.")?;
    let next = transform(text, action, domain)?;
    let parent = path.parent().ok_or("Ruta sin carpeta.")?;
    let publish = |target: &Path, content: &[u8]| -> Result<(), String> {
        reject_symlink(target)?;
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(hosts_error)?;
        file.write_all(content).map_err(hosts_error)?;
        std::os::unix::fs::fchown(file.as_file(), Some(metadata.uid()), Some(metadata.gid()))
            .map_err(hosts_error)?;
        file.as_file()
            .set_permissions(metadata.permissions())
            .map_err(hosts_error)?;
        file.as_file().sync_all().map_err(hosts_error)?;
        file.persist(target).map_err(hosts_error)?;
        Ok(())
    };
    publish(&parent.join("hosts.kubo-backup"), &bytes)?;
    publish(path, next.as_bytes())
}
#[cfg(unix)]
fn hosts_error(error: impl std::fmt::Display) -> String {
    format!("No se pudo actualizar el archivo hosts: {error}")
}

/// Entry point of the elevated process. The target path is fixed on purpose.
#[cfg(unix)]
pub(super) fn run_helper(args: &[String]) -> i32 {
    let outcome = (|| {
        if unsafe { libc::geteuid() } != 0 {
            return Err("El ayudante de hosts requiere autorización de administrador.".into());
        }
        let [action, domain, reviewed] = args else {
            return Err("Argumentos del ayudante inválidos.".to_string());
        };
        edit_file(
            Path::new(HOSTS),
            HostsAction::parse(action)?,
            domain,
            reviewed,
        )
    })();
    match outcome {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            1
        }
    }
}
#[cfg(not(unix))]
pub(super) fn run_helper(_args: &[String]) -> i32 {
    1
}

pub(super) const fn supported() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux"))
}

/// Shows the operating system's own authorization dialog. No password reaches Kubo.
pub(super) fn elevate(action: HostsAction, domain: &str, reviewed: &str) -> Result<(), String> {
    if !supported() {
        return Err("La resolución automática solo está disponible en macOS y Linux.".into());
    }
    if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
        return Err("Desde AppImage no se puede elevar el ayudante. Usa el paquete DEB/RPM o aplica el cambio manualmente.".into());
    }
    let executable =
        std::env::current_exe().map_err(|_| "No se localizó el ejecutable de Kubo.")?;
    let mut command = if cfg!(target_os = "macos") {
        let mut command = Command::new("/usr/bin/osascript");
        // Every value travels as argv and is quoted by AppleScript itself.
        for line in [
            "on run argv",
            "set parts to {}",
            "repeat with value in argv",
            "set end of parts to quoted form of (value as text)",
            "end repeat",
            "set AppleScript's text item delimiters to \" \"",
            "do shell script (parts as text) with prompt \"Kubo necesita permiso para cambiar solo la línea de tu dominio .test en /etc/hosts.\" with administrator privileges",
            "end run",
        ] {
            command.args(["-e", line]);
        }
        command
    } else {
        Command::new("/usr/bin/pkexec")
    };
    let output = command
        .arg(executable)
        .args([MODE, action.name(), domain, reviewed])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| {
            "No se pudo abrir el diálogo de autorización del sistema (osascript o pkexec)."
        })?;
    if output.status.success() {
        return Ok(());
    }
    let detail: String = String::from_utf8_lossy(&output.stderr)
        .chars()
        .take(400)
        .collect();
    if detail.contains("-128") || matches!(output.status.code(), Some(126 | 127)) {
        return Err("No se concedió la autorización; /etc/hosts no cambió.".into());
    }
    Err(format!("No se aplicó el cambio en /etc/hosts: {detail}"))
}
