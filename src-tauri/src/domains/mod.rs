//! Local Apache/PHP virtual hosts. No system configuration or external process ownership.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LOG_LIMIT: usize = 16384;
const MAX_DOMAINS: usize = 32;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DomainInput {
    pub domain: String,
    pub project_path: String,
    pub port: u16,
    pub provider_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DomainConfig {
    pub domain: String,
    pub project_path: String,
    pub document_root: String,
    pub port: u16,
    pub provider_id: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainStatus {
    pub config: DomainConfig,
    pub state: String,
    pub url: String,
    pub resolution: String,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainProvider {
    pub id: String,
    pub label: String,
    pub apache_path: String,
    pub available: bool,
    pub reason: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionPlan {
    pub domain: String,
    pub target: String,
    pub diff: String,
    pub rollback: String,
    pub requires_privilege: bool,
    pub applied: bool,
    pub instructions: String,
}
#[derive(Clone)]
struct Provider {
    id: &'static str,
    label: &'static str,
    apache: PathBuf,
    modules: PathBuf,
    php: PathBuf,
    ini: Option<PathBuf>,
}
fn candidates() -> Vec<Provider> {
    let mut result = Vec::new();
    for (id, label, root, executable) in [
        (
            "xampp-macos",
            "XAMPP · Apache/PHP",
            "/Applications/XAMPP/xamppfiles",
            "bin/httpd",
        ),
        (
            "xampp-linux",
            "XAMPP · Apache/PHP",
            "/opt/lampp",
            "bin/httpd",
        ),
    ] {
        result.push(Provider {
            id,
            label,
            apache: Path::new(root).join(executable),
            modules: Path::new(root).join("modules"),
            php: Path::new(root).join("modules/libphp.so"),
            ini: Some(Path::new(root).join("etc")),
        });
    }
    // System/Homebrew installs only qualify when an actual compatible mod_php exists.
    for (id, label, binary, modules, phpdirs) in [
        (
            "system-linux",
            "Apache/PHP del sistema",
            "/usr/sbin/apache2",
            "/usr/lib/apache2/modules",
            vec!["/usr/lib/apache2/modules"],
        ),
        (
            "system-fedora",
            "Apache/PHP del sistema",
            "/usr/sbin/httpd",
            "/usr/lib64/httpd/modules",
            vec!["/usr/lib64/httpd/modules"],
        ),
        (
            "homebrew-arm",
            "Homebrew · Apache/PHP",
            "/opt/homebrew/bin/httpd",
            "/opt/homebrew/opt/httpd/lib/httpd/modules",
            vec!["/opt/homebrew/opt/php/lib/httpd/modules"],
        ),
        (
            "homebrew-intel",
            "Homebrew · Apache/PHP",
            "/usr/local/bin/httpd",
            "/usr/local/opt/httpd/lib/httpd/modules",
            vec!["/usr/local/opt/php/lib/httpd/modules"],
        ),
    ] {
        let php = phpdirs
            .iter()
            .flat_map(|dir| {
                [
                    "libphp.so",
                    "libphp8.5.so",
                    "libphp8.4.so",
                    "libphp8.3.so",
                    "libphp8.2.so",
                    "libphp8.1.so",
                    "libphp8.0.so",
                ]
                .map(|name| Path::new(dir).join(name))
            })
            .find(|p| p.is_file())
            .unwrap_or_else(|| Path::new(phpdirs[0]).join("libphp.so"));
        result.push(Provider {
            id,
            label,
            apache: binary.into(),
            modules: modules.into(),
            php,
            ini: None,
        });
    }
    result
}
fn provider(id: &str) -> Result<Provider, String> {
    candidates()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Proveedor Apache/PHP no reconocido.".into())
}
pub fn providers() -> Vec<DomainProvider> {
    candidates()
        .into_iter()
        .filter(|p| p.apache.is_file())
        .map(|p| {
            let reason = (!p.php.is_file()).then(|| {
                "Falta mod_php compatible. Kubo no instala ni modifica Apache del sistema.".into()
            });
            DomainProvider {
                id: p.id.into(),
                label: p.label.into(),
                apache_path: p.apache.to_string_lossy().into(),
                available: reason.is_none(),
                reason,
            }
        })
        .collect()
}

pub fn validate_domain(value: &str) -> Result<String, String> {
    let name = value.trim().to_ascii_lowercase();
    if name.len() > 253
        || !(name.ends_with(".test") || name.ends_with(".localhost"))
        || name.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return Err(
            "Usa un dominio como mi-app.localhost o mi-app.test, sin protocolo, puerto ni ruta."
                .into(),
        );
    }
    Ok(name)
}
fn safe_path(path: &Path) -> Result<String, String> {
    let value = path.to_str().ok_or("La ruta debe ser UTF-8.")?;
    if !path.is_absolute()
        || value.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '"' | '\\' | '$' | '<' | '>' | '|' | '*' | '?' | '[' | ']'
                )
        })
    {
        return Err(
            "La ruta debe ser absoluta y no contener caracteres de configuración Apache.".into(),
        );
    }
    Ok(value.into())
}
fn document_root(path: &str) -> Result<(String, String), String> {
    let project = fs::canonicalize(path)
        .map_err(|_| "La carpeta del proyecto no existe o no se puede leer.")?;
    if !project.is_dir() || project.parent().is_none() {
        return Err("Selecciona una carpeta de proyecto; no la raíz del sistema.".into());
    }
    let root = if project.join("public/index.php").is_file() {
        fs::canonicalize(project.join("public")).map_err(|e| e.to_string())?
    } else {
        if project.join("artisan").exists() || project.join("symfony.lock").exists() {
            return Err(
                "El framework necesita public/index.php. Prepara el proyecto antes de publicarlo."
                    .into(),
            );
        }
        project.clone()
    };
    if !root.starts_with(&project) {
        return Err("La carpeta pública apunta fuera del proyecto.".into());
    }
    if !root.join("index.php").is_file() {
        return Err("No se encontró index.php en el proyecto ni en public/.".into());
    }
    Ok((safe_path(&project)?, safe_path(&root)?))
}
fn io_error(e: impl std::fmt::Display) -> String {
    format!("No se pudo guardar la configuración de dominios: {e}")
}
fn reject_symlink(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("La configuración propia de Kubo no puede ser un enlace simbólico.".into());
    }
    Ok(())
}
fn private_dir(path: &Path) -> Result<(), String> {
    // Inspect every existing component, including parent directories (app data is trusted by caller).
    for ancestor in path.ancestors() {
        reject_symlink(ancestor)?;
    }
    fs::create_dir_all(path).map_err(io_error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(io_error)?;
    }
    safe_path(path)?;
    Ok(())
}
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    reject_symlink(path)?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("Ruta sin carpeta.")?)
        .map_err(io_error)?;
    file.write_all(bytes).map_err(io_error)?;
    file.as_file().sync_all().map_err(io_error)?;
    file.persist(path).map_err(io_error)?;
    Ok(())
}

struct Running {
    child: Child,
    logs: Arc<Mutex<VecDeque<u8>>>,
}
impl Running {
    fn stop(&mut self) {
        // Never signal persisted PIDs or a reaped child's reused group.
        if matches!(self.child.try_wait(), Ok(None)) {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(self.child.id() as i32), libc::SIGTERM);
            }
            let until = Instant::now() + Duration::from_secs(2);
            while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(20));
            }
            if matches!(self.child.try_wait(), Ok(None)) {
                #[cfg(unix)]
                unsafe {
                    libc::kill(-(self.child.id() as i32), libc::SIGKILL);
                }
                let _ = self.child.kill();
            }
        }
        let _ = self.child.wait();
    }
    fn text(&self) -> String {
        self.logs
            .lock()
            .map(|b| String::from_utf8_lossy(&b.iter().copied().collect::<Vec<_>>()).into_owned())
            .unwrap_or_default()
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}
fn drain(reader: impl Read + Send + 'static, ring: Arc<Mutex<VecDeque<u8>>>) {
    std::thread::spawn(move || {
        let mut reader = reader;
        let mut chunk = [0; 2048];
        while let Ok(n) = reader.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if let Ok(mut bytes) = ring.lock() {
                bytes.extend(&chunk[..n]);
                while bytes.len() > LOG_LIMIT {
                    bytes.pop_front();
                }
            }
        }
    });
}
#[derive(Default)]
struct Inner {
    configs: Vec<DomainConfig>,
    running: HashMap<String, Running>,
    errors: HashMap<String, String>,
    logs: HashMap<String, String>,
}
pub struct DomainManager {
    root: PathBuf,
    inner: Mutex<Inner>,
}
impl DomainManager {
    /// Caller supplies an exclusive directory within app.path().app_data_dir().
    pub fn new(root: PathBuf) -> Result<Self, String> {
        private_dir(&root)?;
        let path = root.join("domains.json");
        reject_symlink(&path)?;
        let configs: Vec<DomainConfig> = if path.exists() {
            if fs::metadata(&path).map_err(io_error)?.len() > 131072 {
                return Err("El registro de dominios excede el límite permitido.".into());
            }
            serde_json::from_slice(&fs::read(&path).map_err(io_error)?).map_err(io_error)?
        } else {
            Vec::new()
        };
        if configs.len() > MAX_DOMAINS {
            return Err("Demasiados dominios guardados.".into());
        }
        for (i, c) in configs.iter().enumerate() {
            if validate_domain(&c.domain)? != c.domain || c.port < 1024 {
                return Err("Registro de dominios inválido.".into());
            }
            provider(&c.provider_id)?;
            safe_path(Path::new(&c.project_path))?;
            safe_path(Path::new(&c.document_root))?;
            if configs[..i]
                .iter()
                .any(|p| p.domain == c.domain || p.port == c.port)
            {
                return Err("El registro contiene dominios o puertos duplicados.".into());
            }
        }
        Ok(Self {
            root,
            inner: Mutex::new(Inner {
                configs,
                ..Inner::default()
            }),
        })
    }
    fn persist(&self, configs: &[DomainConfig]) -> Result<(), String> {
        atomic_write(
            &self.root.join("domains.json"),
            &serde_json::to_vec_pretty(configs).map_err(io_error)?,
        )
    }
    pub fn create(&self, input: DomainInput) -> Result<DomainStatus, String> {
        let domain = validate_domain(&input.domain)?;
        if input.port < 1024 {
            return Err("Usa un puerto entre 1024 y 65535; Kubo no solicita privilegios.".into());
        }
        let p = provider(&input.provider_id)?;
        if !p.apache.is_file() || !p.php.is_file() {
            return Err("No hay Apache/mod_php disponible para ese proveedor.".into());
        }
        let (project_path, document_root) = document_root(&input.project_path)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        if inner.configs.len() >= MAX_DOMAINS {
            return Err("Se permiten hasta 32 dominios locales.".into());
        }
        if inner
            .configs
            .iter()
            .any(|c| c.domain == domain || c.port == input.port)
        {
            return Err("Ya hay un dominio con ese nombre o puerto en Kubo.".into());
        }
        let c = DomainConfig {
            domain,
            project_path,
            document_root,
            port: input.port,
            provider_id: input.provider_id,
        };
        let mut next = inner.configs.clone();
        next.push(c.clone());
        self.persist(&next)?;
        inner.configs = next;
        Ok(status(&c, "stopped", None))
    }
    pub fn list(&self) -> Result<Vec<DomainStatus>, String> {
        let mut inner = self.inner.lock().map_err(io_error)?;
        let configs = inner.configs.clone();
        let mut result = Vec::new();
        for c in configs {
            let exited = if let Some(r) = inner.running.get_mut(&c.domain) {
                r.child.try_wait().map_err(io_error)?.is_some()
            } else {
                false
            };
            if exited {
                if let Some(r) = inner.running.remove(&c.domain) {
                    inner.logs.insert(c.domain.clone(), r.text());
                }
                inner.errors.insert(
                    c.domain.clone(),
                    "Apache se cerró. Revisa los logs y vuelve a iniciar.".into(),
                );
            }
            let error = inner.errors.get(&c.domain).cloned();
            let state = if inner.running.contains_key(&c.domain) {
                "php_ready"
            } else if error.is_some() {
                "error"
            } else {
                "stopped"
            };
            result.push(status(&c, state, error));
        }
        Ok(result)
    }
    pub fn start(&self, domain: &str) -> Result<DomainStatus, String> {
        let domain = validate_domain(domain)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        let c = inner
            .configs
            .iter()
            .find(|c| c.domain == domain)
            .cloned()
            .ok_or("Dominio no registrado.")?;
        if let Some(r) = inner.running.get_mut(&domain) {
            if r.child.try_wait().map_err(io_error)?.is_none() {
                return Ok(status(&c, "php_ready", None));
            }
        }
        inner.running.remove(&domain);
        inner.errors.remove(&domain);
        match self.launch(&c) {
            Ok(r) => {
                inner.running.insert(domain, r);
                Ok(status(&c, "php_ready", None))
            }
            Err(e) => {
                inner.errors.insert(domain.clone(), e.clone());
                Ok(status(&c, "error", Some(e)))
            }
        }
    }
    fn launch(&self, c: &DomainConfig) -> Result<Running, String> {
        #[cfg(unix)]
        if unsafe { libc::geteuid() } == 0 {
            return Err("Kubo no inicia Apache con privilegios de administrador.".into());
        }
        let (project, root) = document_root(&c.project_path)?;
        if root != c.document_root || project != c.project_path {
            return Err(
                "La carpeta pública cambió. Elimina la configuración y créala de nuevo.".into(),
            );
        }
        let _port =
            TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, c.port)).map_err(|_| {
                "Puerto ocupado. Elige otro puerto o detén su propietario desde su aplicación."
            })?;
        let p = provider(&c.provider_id)?;
        let folder = self.root.join(&c.domain);
        private_dir(&folder)?;
        reject_symlink(&folder.join("httpd.pid"))?;
        private_dir(&folder.join("php-temp"))?;
        let health = folder.join("health");
        private_dir(&health)?;
        let token = format!(
            "kubo-{}-{}",
            c.domain,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(io_error)?
                .as_nanos()
        );
        atomic_write(
            &health.join("index.php"),
            format!("<?php header('Content-Type: text/plain'); echo '{token}';").as_bytes(),
        )?;
        let conf = folder.join("httpd.conf");
        let compiled = crate::probe::run(&p.apache, &["-l"], Duration::from_secs(3))
            .map_err(str::to_string)?;
        if compiled.code != Some(0) {
            return Err(format!("Apache no se puede ejecutar: {}", compiled.stderr));
        }
        let config = apache_config(c, &p, &folder, &health, &compiled.stdout)?;
        // Roll back only Kubo's previous config if syntax checking rejects the candidate.
        reject_symlink(&conf)?;
        let previous = fs::read(&conf).ok();
        atomic_write(&conf, config.as_bytes())?;
        let conf_arg = safe_path(&conf)?;
        let check = crate::probe::run(&p.apache, &["-t", "-f", &conf_arg], Duration::from_secs(5))
            .map_err(str::to_string);
        match check {
            Ok(output) if output.code == Some(0) => (),
            other => {
                if let Some(bytes) = previous {
                    atomic_write(&conf, &bytes)?;
                } else {
                    fs::remove_file(&conf).map_err(io_error)?;
                }
                return Err(match other {
                    Ok(o) => format!("Apache rechazó la configuración: {} {}", o.stderr, o.stdout),
                    Err(e) => e,
                });
            }
        }
        let mut command = Command::new(&p.apache);
        command
            .args(["-f", &conf_arg, "-DFOREGROUND"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("LC_ALL", "C")
            .current_dir(&folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        drop(_port);
        let child = command
            .spawn()
            .map_err(|e| format!("No se pudo iniciar Apache: {e}"))?;
        let mut running = Running {
            child,
            logs: Arc::new(Mutex::new(VecDeque::new())),
        };
        if let Some(stdout) = running.child.stdout.take() {
            drain(stdout, running.logs.clone());
        }
        if let Some(stderr) = running.child.stderr.take() {
            drain(stderr, running.logs.clone());
        }
        let until = Instant::now() + Duration::from_secs(6);
        while Instant::now() < until {
            if running.child.try_wait().map_err(io_error)?.is_some() {
                return Err(format!("Apache se cerró al iniciar: {}", running.text()));
            }
            if health_check(c, &token) {
                return Ok(running);
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        running.stop();
        Err(format!(
            "Apache no confirmó la ejecución PHP con el Host del dominio. {}",
            running.text()
        ))
    }
    pub fn stop(&self, domain: &str) -> Result<DomainStatus, String> {
        let domain = validate_domain(domain)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        let c = inner
            .configs
            .iter()
            .find(|c| c.domain == domain)
            .cloned()
            .ok_or("Dominio no registrado.")?;
        if let Some(mut r) = inner.running.remove(&domain) {
            r.stop();
            inner.logs.insert(domain.clone(), r.text());
        }
        inner.errors.remove(&domain);
        Ok(status(&c, "stopped", None))
    }
    pub fn remove(&self, domain: &str) -> Result<(), String> {
        let domain = validate_domain(domain)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        if inner.running.contains_key(&domain) {
            return Err("Detén el dominio antes de eliminar su configuración.".into());
        }
        if !inner.configs.iter().any(|c| c.domain == domain) {
            return Err("Dominio no registrado.".into());
        }
        let next: Vec<_> = inner
            .configs
            .iter()
            .filter(|c| c.domain != domain)
            .cloned()
            .collect();
        // Do not recursively delete: project folders and unexpected files are never touched.
        let folder = self.root.join(&domain);
        reject_symlink(&folder)?;
        for path in [
            folder.join("httpd.conf"),
            folder.join("httpd.pid"),
            folder.join("health/index.php"),
        ] {
            reject_symlink(&path)?;
        }
        reject_symlink(&folder.join("health"))?;
        self.persist(&next)?;
        inner.configs = next;
        for path in [
            folder.join("httpd.conf"),
            folder.join("httpd.pid"),
            folder.join("health/index.php"),
        ] {
            if path.exists() {
                fs::remove_file(path).map_err(io_error)?;
            }
        }
        let _ = fs::remove_dir(folder.join("health"));
        // Preserve non-empty PHP session/temp data; never recursively delete application data.
        let _ = fs::remove_dir(folder.join("php-temp"));
        let _ = fs::remove_dir(folder);
        inner.errors.remove(&domain);
        inner.logs.remove(&domain);
        Ok(())
    }
    pub fn logs(&self, domain: &str) -> Result<String, String> {
        let domain = validate_domain(domain)?;
        let inner = self.inner.lock().map_err(io_error)?;
        if !inner.configs.iter().any(|c| c.domain == domain) {
            return Err("Dominio no registrado.".into());
        }
        Ok(inner
            .running
            .get(&domain)
            .map(Running::text)
            .or_else(|| inner.logs.get(&domain).cloned())
            .unwrap_or_default())
    }
    /// Call from the desktop exit handler: don't rely on OS process exit running Drop.
    pub fn shutdown(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.running.clear();
        }
    }
    pub fn resolution_plan(&self, domain: &str) -> Result<ResolutionPlan, String> {
        let domain = validate_domain(domain)?;
        let inner = self.inner.lock().map_err(io_error)?;
        if !inner.configs.iter().any(|c| c.domain == domain) {
            return Err("Dominio no registrado.".into());
        }
        let current_resolution = resolution(&domain);
        if current_resolution == "hosts_conflict" {
            return Err("El dominio ya tiene una entrada hosts que no apunta a 127.0.0.1. Revisa el conflicto antes de proponer cambios; Kubo no reemplaza entradas ajenas.".into());
        }
        let local = domain.ends_with(".localhost");
        let already_present = current_resolution == "hosts_entry_present";
        let line = format!("127.0.0.1 {domain} # kubo-domain:{domain}");
        Ok(ResolutionPlan {
            domain: domain.clone(),
            target: if local {
                "Navegador (.localhost)".into()
            } else {
                "/etc/hosts".into()
            },
            diff: if local || already_present {
                String::new()
            } else {
                format!("--- /etc/hosts\n+++ /etc/hosts (propuesta; no aplicada)\n@@ añadir sin reemplazar entradas existentes @@\n+{line}\n")
            },
            rollback: if local {
                "No hay cambios del sistema que revertir.".into()
            } else {
                format!("Eliminar únicamente la línea exacta:\n{line}\nConservar cualquier entrada ajena; si cambió desde la revisión, cancelar.")
            },
            requires_privilege: !local && !already_present,
            applied: false,
            instructions: if already_present {
                "Ya existe una entrada para este dominio en /etc/hosts. No se propone ningún cambio ni se atribuye su propiedad a Kubo.".into()
            } else if local {
                "Los navegadores compatibles resuelven .localhost a loopback. La prueba PHP usa Host directamente; no certifica el DNS del sistema.".into()
            } else {
                "Propuesta pendiente. Revisa conflictos y el archivo actual antes de consentir la adición en un editor con permisos. Kubo no aplica cambios privilegiados en esta entrega; puedes recrearlo como .localhost para usarlo sin editar el sistema.".into()
            },
        })
    }
}
fn resolution(domain: &str) -> &'static str {
    let hosts = fs::File::open("/etc/hosts")
        .ok()
        .map(|f| {
            let mut s = String::new();
            let _ = f.take(131072).read_to_string(&mut s);
            s
        })
        .unwrap_or_default();
    resolution_from_hosts(domain, &hosts)
}
fn resolution_from_hosts(domain: &str, hosts: &str) -> &'static str {
    let mut matched = false;
    for line in hosts.lines() {
        let mut fields = line.split('#').next().unwrap_or("").split_whitespace();
        let address = fields.next().unwrap_or("");
        if fields.any(|host| host.eq_ignore_ascii_case(domain)) {
            if address != "127.0.0.1" {
                return "hosts_conflict";
            }
            matched = true;
        }
    }
    if domain.ends_with(".localhost") {
        "browser_localhost"
    } else if matched {
        "hosts_entry_present"
    } else {
        "hosts_entry_required"
    }
}
fn status(c: &DomainConfig, state: &str, error: Option<String>) -> DomainStatus {
    DomainStatus {
        config: c.clone(),
        state: state.into(),
        url: format!("http://{}:{}/", c.domain, c.port),
        resolution: resolution(&c.domain).into(),
        error,
    }
}
fn apache_config(
    c: &DomainConfig,
    p: &Provider,
    folder: &Path,
    health: &Path,
    compiled: &str,
) -> Result<String, String> {
    let mut config = format!("# Kubo: archivo propio, no incluye la configuración del proveedor.\nServerRoot \"{}\"\nDefaultRuntimeDir \"{}\"\nPidFile \"{}/httpd.pid\"\nListen 127.0.0.1:{}\nServerName {}\n", safe_path(folder)?, safe_path(folder)?, safe_path(folder)?, c.port, c.domain);
    for (module, static_name) in [
        ("mpm_prefork", "prefork.c"),
        ("unixd", "unixd.c"),
        ("authz_core", "mod_authz_core.c"),
        ("authz_host", "mod_authz_host.c"),
        ("dir", "mod_dir.c"),
        ("mime", "mod_mime.c"),
        ("rewrite", "mod_rewrite.c"),
        ("alias", "mod_alias.c"),
    ] {
        if compiled
            .lines()
            .any(|l| l.trim() == static_name || l.trim() == format!("mod_{module}.c"))
        {
            continue;
        }
        let file = p.modules.join(format!("mod_{module}.so"));
        if !file.is_file() {
            return Err(format!("El proveedor no tiene {module}. Selecciona una instalación Apache/mod_php compatible."));
        }
        config.push_str(&format!(
            "LoadModule {module}_module \"{}\"\n",
            safe_path(&file)?
        ));
    }
    if !p.php.is_file() {
        return Err("El proveedor no tiene mod_php.".into());
    }
    config.push_str(&format!(
        "LoadModule php_module \"{}\"\n",
        safe_path(&p.php)?
    ));
    if let Some(ini) = &p.ini {
        config.push_str(&format!("PHPIniDir \"{}\"\n", safe_path(ini)?));
    }
    config.push_str(&format!(
        r#"ErrorLog /dev/stderr
LogLevel warn
ServerTokens Prod
ServerSignature Off
TraceEnable Off
Timeout 20
KeepAlive Off
StartServers 1
MinSpareServers 1
MaxSpareServers 2
MaxRequestWorkers 4
TypesConfig /dev/null
AddType text/html .html .htm
AddType image/png .png
AddType image/jpeg .jpg .jpeg
AddType image/webp .webp
AddType image/x-icon .ico
AddType font/woff2 .woff2
AddType text/css .css
AddType application/javascript .js
AddType application/json .json
AddType image/svg+xml .svg
DirectoryIndex index.php index.html
<Directory />
  AllowOverride None
  Require all denied
</Directory>
<VirtualHost 127.0.0.1:{port}>
  ServerName {domain}
  DocumentRoot "{root}"
  php_admin_flag log_errors On
  php_admin_value error_log /dev/stderr
  php_admin_value session.save_path "{temp}"
  php_admin_value upload_tmp_dir "{temp}"
  php_admin_value sys_temp_dir "{temp}"
  <Directory "{root}">
    Options -Indexes +FollowSymLinks
    AllowOverride FileInfo Limit Options
    Require local
  </Directory>
  <FilesMatch "(?i)\.(php[0-9]*|phtml|phar)$">
    SetHandler application/x-httpd-php
  </FilesMatch>
  <FilesMatch "(?i)^(\.|composer\.(json|lock)$|package(-lock)?\.json$)">
    Require all denied
  </FilesMatch>
  <DirectoryMatch "(?i)/(vendor|node_modules|\.git)(/|$)">
    Require all denied
  </DirectoryMatch>
  Alias /__kubo_health/ "{health}/"
  <Directory "{health}">
    AllowOverride None
    Options -Indexes
    Require local
  </Directory>
  RewriteEngine On
  RewriteCond %{{HTTP_HOST}} !^{escaped}(:{port})?$ [NC]
  RewriteRule ^ - [R=421,L]
</VirtualHost>
"#,
        port = c.port,
        domain = c.domain,
        root = c.document_root,
        health = safe_path(health)?,
        temp = safe_path(&folder.join("php-temp"))?,
        escaped = c.domain.replace('.', "\\.")
    ));
    Ok(config)
}
fn health_check(c: &DomainConfig, token: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(
        &SocketAddrV4::new(Ipv4Addr::LOCALHOST, c.port).into(),
        Duration::from_millis(200),
    ) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    if write!(
        stream,
        "GET /__kubo_health/index.php HTTP/1.0\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
        c.domain, c.port
    )
    .is_err()
    {
        return false;
    }
    let mut response = String::new();
    let _ = stream.take(8192).read_to_string(&mut response);
    (response.starts_with("HTTP/1.1 200 ") || response.starts_with("HTTP/1.0 200 "))
        && response
            .split_once("\r\n\r\n")
            .is_some_and(|(_, body)| body == token)
}

#[cfg(test)]
mod tests;
