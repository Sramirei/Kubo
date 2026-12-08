//! Local Apache/PHP virtual hosts. No system configuration or external process ownership.
mod detect;
mod hosts;
mod php;
pub use php::PhpSettings;
mod supervisor;
mod target;
pub use detect::DetectionReport;
pub use hosts::HostsAction;
#[cfg(all(test, unix))]
use target::static_root;
use target::Lease;
pub use target::{DomainTarget, ProxyBinding, ProxyRuntimes};
pub(crate) fn run_supervisor_mode() -> Option<i32> {
    match std::env::args().nth(1).as_deref() {
        Some(supervisor::MODE) => Some(supervisor::run()),
        Some(hosts::MODE) => Some(hosts::run_helper(
            &std::env::args().skip(2).collect::<Vec<_>>(),
        )),
        _ => None,
    }
}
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
const MIME_TYPES: &str = "AddType text/html .html .htm\nAddType image/gif .gif\nAddType image/png .png\nAddType image/jpeg .jpg .jpeg\nAddType image/webp .webp\nAddType image/x-icon .ico\nAddType font/woff .woff\nAddType font/ttf .ttf\nAddType font/otf .otf\nAddType font/woff2 .woff2\nAddType text/css .css\nAddType application/javascript .js .mjs\nAddType application/json .json .map\nAddType image/svg+xml .svg\nAddType text/plain .txt\nAddType text/csv .csv\nAddType application/xml .xml\nAddType application/pdf .pdf\nAddType application/zip .zip\nAddType application/wasm .wasm\nAddType application/manifest+json .webmanifest\nAddType image/avif .avif\nAddType video/mp4 .mp4\nAddType video/webm .webm\nAddType audio/mpeg .mp3\n";
const PRIVATE_FILES: &str = r#"(?i)(^(\.|composer\.(json|lock)$|package(-lock)?\.json$)|(~|\.(sql(\.(gz|bz2|xz|zip))?|sqlite[0-9]*|db|bak|backup|old|orig|save|sw[op]|pem|key|p12|pfx))$)"#;
const MAX_DOMAINS: usize = 32;
/// Everything Kubo writes per domain, apart from the health and temp folders.
const OWNED_FILES: [&str; 8] = [
    "httpd.conf",
    "httpd.pid",
    "health/index.php",
    "health/kubo.txt",
    "php-fpm.conf",
    "php-fpm.pid",
    "fpm-socket-id",
    php::FILE,
];
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DomainInput {
    pub domain: String,
    pub project_path: String,
    pub port: u16,
    pub provider_id: String,
    #[serde(default)]
    pub target: DomainTarget,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DomainConfig {
    pub domain: String,
    pub project_path: String,
    pub document_root: String,
    pub port: u16,
    pub provider_id: String,
    #[serde(default, skip_serializing_if = "DomainTarget::is_php")]
    pub target: DomainTarget,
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
    /// "add" or "remove" when Kubo can apply the reviewed change with OS consent.
    pub action: Option<String>,
    /// SHA-256 of the reviewed hosts file; the helper refuses any other content.
    pub revision: String,
}
#[derive(Clone)]
struct Provider {
    id: String,
    label: String,
    apache: PathBuf,
    modules: PathBuf,
    php: PathBuf,
    ini: Option<PathBuf>,
    fpm: Option<PathBuf>,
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
            id: id.into(),
            label: label.into(),
            apache: Path::new(root).join(executable),
            modules: Path::new(root).join("modules"),
            php: Path::new(root).join("modules/libphp.so"),
            ini: Some(Path::new(root).join("etc")),
            fpm: None,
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
            id: id.into(),
            label: label.into(),
            apache: binary.into(),
            modules: modules.into(),
            php,
            ini: None,
            fpm: None,
        });
    }
    result
}
fn candidates_with_components(components: Option<&Path>) -> Vec<Provider> {
    let mut result = candidates();
    if let Some(root) = components {
        for (p, path) in crate::installer::store::installed_packages(root)
            .into_iter()
            .filter(|(p, _)| p.role == crate::installer::Role::Web)
        {
            let fpm = path.join("php/sbin/php-fpm");
            result.push(Provider {
                id: format!("kubo-{}", p.id),
                label: format!("{} · instalado por Kubo", p.version),
                apache: path.join("apache/bin/httpd"),
                modules: path.join("apache/modules"),
                php: fpm.clone(),
                ini: None,
                fpm: Some(fpm),
            });
        }
    }
    result
}
fn provider_with_components(id: &str, components: Option<&Path>) -> Result<Provider, String> {
    candidates_with_components(components)
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Proveedor Apache/PHP no reconocido o componente no disponible.".into())
}
/// Detection that does not need the domain registry (for example when it failed to load).
pub fn detect_unmanaged() -> DetectionReport {
    detect::scan(&detect::system_locations(), &[])
}
/// Carpeta que quedaría registrada para esta entrada, sin crear nada.
pub(crate) fn reviewed_folders(input: &DomainInput) -> Result<(String, String), String> {
    target::folders(&input.target, &input.project_path)
}
pub fn providers() -> Vec<DomainProvider> {
    providers_with_components(None)
}
pub(crate) fn providers_with_components(components: Option<&Path>) -> Vec<DomainProvider> {
    candidates_with_components(components).into_iter().filter(|p|p.apache.is_file()).map(|p|{
        let reason=(!p.php.is_file()).then(||"Falta PHP compatible. Selecciona otro proveedor o instala el stack desde Catálogo.".into());
        DomainProvider{id:p.id,label:p.label,apache_path:p.apache.to_string_lossy().into(),available:reason.is_none(),reason}
    }).collect()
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
    let has_entrypoint = |folder: &Path| {
        ["index.php", "index.html", "index.htm"]
            .iter()
            .any(|name| folder.join(name).is_file())
    };
    if (project.join("artisan").exists() || project.join("symfony.lock").exists())
        && !project.join("public/index.php").is_file()
    {
        return Err(
            "El framework necesita public/index.php. Prepara el proyecto antes de publicarlo."
                .into(),
        );
    }
    let root = if has_entrypoint(&project.join("public")) {
        fs::canonicalize(project.join("public")).map_err(|e| e.to_string())?
    } else {
        project.clone()
    };
    if !root.starts_with(&project) {
        return Err("La carpeta pública apunta fuera del proyecto.".into());
    }
    if !has_entrypoint(&root) {
        return Err(
            "No se encontró index.php, index.html ni index.htm en el proyecto ni en public/."
                .into(),
        );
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
    /// Se libera después de detener Apache (Drop de `Running` y luego sus campos).
    lease: Option<Lease>,
}
impl Running {
    fn stop(&mut self) {
        // EOF asks the supervisor to stop its own Apache group, including on app death.
        drop(self.child.stdin.take());
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(20));
        }
        // Only signal the group while its directly owned leader remains unreaped.
        if matches!(self.child.try_wait(), Ok(None)) {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(self.child.id() as i32), libc::SIGKILL);
            }
            let _ = self.child.kill();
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
    launch_epochs: HashMap<String, u64>,
    agent_epochs: HashMap<String, u64>,
    next_epoch: u64,
    configs: Vec<DomainConfig>,
    running: HashMap<String, Running>,
    errors: HashMap<String, String>,
    logs: HashMap<String, String>,
}
impl Inner {
    // La concesión de lectura sigue a la configuración. Una operación también
    // distingue arranques sucesivos de esa misma configuración.
    fn generation(&self, name: &str) -> Result<u64, String> {
        let config = self
            .agent_epochs
            .get(name)
            .ok_or("Dominio no registrado.")?;
        Ok((*config).max(self.launch_epochs.get(name).copied().unwrap_or_default()))
    }
    fn check(
        &self,
        name: &str,
        check: impl FnOnce(u64, bool) -> Result<(), String>,
    ) -> Result<(), String> {
        check(self.generation(name)?, self.running.contains_key(name))
    }
}
pub struct DomainManager {
    root: PathBuf,
    components: Option<PathBuf>,
    inner: Mutex<Inner>,
    runtimes: std::sync::OnceLock<Arc<dyn ProxyRuntimes>>,
}
impl DomainManager {
    pub fn set_runtimes(&self, runtimes: Arc<dyn ProxyRuntimes>) {
        let _ = self.runtimes.set(runtimes);
    }
    /// Detiene los proxies cuyo proyecto dejó de ser la instancia propia entregada.
    pub fn reconcile_proxies(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            reconcile(&mut inner);
        }
    }
    /// Caller supplies an exclusive directory within app.path().app_data_dir().
    #[cfg(all(test, unix))]
    pub fn new(root: PathBuf) -> Result<Self, String> {
        Self::new_with_components(root, None)
    }
    pub(crate) fn with_components(root: PathBuf, components: PathBuf) -> Result<Self, String> {
        Self::new_with_components(root, Some(components))
    }
    fn new_with_components(root: PathBuf, components: Option<PathBuf>) -> Result<Self, String> {
        if cfg!(windows) {
            return Err("Los dominios gestionados todavía no están disponibles en Windows.".into());
        }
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
            provider_with_components(&c.provider_id, components.as_deref())?;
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
            runtimes: Default::default(),
            root,
            components,
            inner: Mutex::new(Inner {
                agent_epochs: configs
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (c.domain.clone(), i as u64 + 1))
                    .collect(),
                next_epoch: configs.len() as u64 + 1,
                configs,
                ..Inner::default()
            }),
        })
    }
    pub fn provider_list(&self) -> Vec<DomainProvider> {
        providers_with_components(self.components.as_deref())
    }
    fn check_provider(&self, input: &DomainInput) -> Result<(), String> {
        let p = provider_with_components(&input.provider_id, self.components.as_deref())?;
        if input.target.is_php() && (!p.apache.is_file() || !p.php.is_file()) {
            return Err("No hay Apache/mod_php disponible para ese proveedor.".into());
        }
        if !p.apache.is_file() {
            return Err("No hay Apache disponible para ese proveedor.".into());
        }
        Ok(())
    }
    fn persist(&self, configs: &[DomainConfig]) -> Result<(), String> {
        atomic_write(
            &self.root.join("domains.json"),
            &serde_json::to_vec_pretty(configs).map_err(io_error)?,
        )
    }
    pub fn create(&self, input: DomainInput) -> Result<DomainStatus, String> {
        self.create_checked(input, |_| Ok(()))
            .map(|(status, _)| status)
    }
    pub(crate) fn create_checked(
        &self,
        input: DomainInput,
        check: impl FnOnce(&DomainConfig) -> Result<(), String>,
    ) -> Result<(DomainStatus, u64), String> {
        let domain = validate_domain(&input.domain)?;
        if input.port < 1024 {
            return Err("Usa un puerto entre 1024 y 65535; Kubo no solicita privilegios.".into());
        }
        self.check_provider(&input)?;
        let (project_path, document_root) = target::folders(&input.target, &input.project_path)?;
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
            target: input.target,
        };
        let mut next = inner.configs.clone();
        check(&c)?;
        next.push(c.clone());
        self.persist(&next)?;
        inner.configs = next;
        let epoch = inner.next_epoch;
        inner.next_epoch += 1;
        inner.agent_epochs.insert(c.domain.clone(), epoch);
        Ok((status(&c, "stopped", None), epoch))
    }
    /// Read-only scan of domains that already exist on this computer (hosts, Apache, Nginx, Valet/Herd).
    pub fn detect(&self) -> Result<DetectionReport, String> {
        let configs = self.inner.lock().map_err(io_error)?.configs.clone();
        Ok(detect::scan(&detect::system_locations(), &configs))
    }
    /// Edits the project, port or provider of a stopped domain. The name is its identity:
    /// to rename, create the new domain and remove this one.
    pub fn update(&self, domain: &str, input: DomainInput) -> Result<DomainStatus, String> {
        let domain = validate_domain(domain)?;
        if validate_domain(&input.domain)? != domain {
            return Err("El nombre no se puede cambiar. Crea otro dominio y elimina este.".into());
        }
        if input.port < 1024 {
            return Err("Usa un puerto entre 1024 y 65535; Kubo no solicita privilegios.".into());
        }
        self.check_provider(&input)?;
        let (project_path, document_root) = target::folders(&input.target, &input.project_path)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        if inner.running.contains_key(&domain) {
            return Err("Detén el dominio antes de editarlo.".into());
        }
        let index = inner
            .configs
            .iter()
            .position(|c| c.domain == domain)
            .ok_or("Dominio no registrado.")?;
        if inner
            .configs
            .iter()
            .any(|c| c.domain != domain && c.port == input.port)
        {
            return Err("Otro dominio de Kubo ya usa ese puerto.".into());
        }
        let updated = DomainConfig {
            domain: domain.clone(),
            project_path,
            document_root,
            port: input.port,
            provider_id: input.provider_id,
            target: input.target,
        };
        let mut next = inner.configs.clone();
        next[index] = updated.clone();
        self.persist(&next)?;
        inner.configs = next;
        inner.errors.remove(&domain);
        let epoch = inner.next_epoch;
        inner.next_epoch += 1;
        inner.agent_epochs.insert(domain, epoch);
        Ok(status(&updated, "stopped", None))
    }
    pub fn list(&self) -> Result<Vec<DomainStatus>, String> {
        let mut inner = self.inner.lock().map_err(io_error)?;
        reconcile(&mut inner);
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
                c.target.running_state()
            } else if error.is_some() {
                "error"
            } else {
                "stopped"
            };
            result.push(status(&c, state, error));
        }
        Ok(result)
    }
    pub fn agent_status(&self, domain: &str) -> Result<(u64, serde_json::Value), String> {
        // Refresh owned-child state through the existing lifecycle, never inspect logs.
        self.list()?;
        let inner = self.inner.lock().map_err(io_error)?;
        let c = inner
            .configs
            .iter()
            .find(|c| c.domain == domain)
            .ok_or("El dominio ya no existe.")?;
        let epoch = *inner
            .agent_epochs
            .get(domain)
            .ok_or("El dominio ya no está disponible.")?;
        let state = if inner.running.contains_key(domain) {
            c.target.running_state()
        } else if inner.errors.contains_key(domain) {
            "error"
        } else {
            "stopped"
        };
        Ok((
            epoch,
            serde_json::json!({"domain":c.domain,"port":c.port,"state":state}),
        ))
    }
    pub(crate) fn reviewed_site(&self, name: &str) -> Result<Option<(DomainStatus, u64)>, String> {
        self.list()?;
        let inner = self.inner.lock().map_err(io_error)?;
        let Some(c) = inner.configs.iter().find(|c| c.domain == name) else {
            return Ok(None);
        };
        let state = if inner.running.contains_key(name) {
            c.target.running_state()
        } else {
            "stopped"
        };
        Ok(Some((status(c, state, None), inner.generation(name)?)))
    }
    pub fn start(&self, domain: &str) -> Result<DomainStatus, String> {
        self.start_checked(domain, |_, _| Ok(())).map(|(s, _)| s)
    }
    pub(crate) fn start_checked(
        &self,
        domain: &str,
        check: impl FnOnce(u64, bool) -> Result<(), String>,
    ) -> Result<(DomainStatus, u64), String> {
        let domain = validate_domain(domain)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        inner.check(&domain, check)?;
        let c = inner
            .configs
            .iter()
            .find(|c| c.domain == domain)
            .cloned()
            .ok_or("Dominio no registrado.")?;
        if let Some(r) = inner.running.get_mut(&domain) {
            if r.child.try_wait().map_err(io_error)?.is_none() {
                return Ok((
                    status(&c, c.target.running_state(), None),
                    inner.generation(&domain)?,
                ));
            }
        }
        inner.running.remove(&domain);
        inner.errors.remove(&domain);
        match self.launch(&c) {
            Ok(r) => {
                let epoch = inner.next_epoch;
                inner.next_epoch += 1;
                inner.launch_epochs.insert(domain.clone(), epoch);
                inner.running.insert(domain, r);
                Ok((status(&c, c.target.running_state(), None), epoch))
            }
            Err(e) => {
                inner.errors.insert(domain.clone(), e.clone());
                Ok((status(&c, "error", Some(e)), inner.generation(&domain)?))
            }
        }
    }
    fn launch(&self, c: &DomainConfig) -> Result<Running, String> {
        #[cfg(unix)]
        if unsafe { libc::geteuid() } == 0 {
            return Err("Kubo no inicia Apache con privilegios de administrador.".into());
        }
        let (project, root) = target::folders(&c.target, &c.project_path)?;
        if root != c.document_root || project != c.project_path {
            return Err(
                "La carpeta pública cambió. Elimina la configuración y créala de nuevo.".into(),
            );
        }
        let _port =
            TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, c.port)).map_err(|_| {
                "Puerto ocupado. Elige otro puerto o detén su propietario desde su aplicación."
            })?;
        let p = provider_with_components(&c.provider_id, self.components.as_deref())?;
        // Cualquier error posterior libera la concesión al salir.
        let proxy = match &c.target {
            DomainTarget::Proxy { project_id } => {
                let runtimes = self
                    .runtimes
                    .get()
                    .ok_or("La ejecución de proyectos no está disponible.")?;
                let binding = runtimes.acquire(project_id, &c.domain, c.port)?;
                let lease = Lease {
                    runtimes: runtimes.clone(),
                    project_id: project_id.clone(),
                    domain: c.domain.clone(),
                    secret: binding.secret.clone(),
                };
                Some((binding, lease))
            }
            _ => None,
        };
        let folder = self.root.join(&c.domain);
        private_dir(&folder)?;
        reject_symlink(&folder.join("httpd.pid"))?;
        if c.target.is_php() {
            private_dir(&folder.join("php-temp"))?;
        }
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
        let health_route = if c.target.is_php() {
            atomic_write(
                &health.join("index.php"),
                format!("<?php header('Content-Type: text/plain'); echo '{token}';").as_bytes(),
            )?;
            "/__kubo_health/index.php"
        } else {
            atomic_write(&health.join("kubo.txt"), token.as_bytes())?;
            "/__kubo_health/kubo.txt"
        };
        if c.target.is_php() && p.fpm.is_some() {
            write_fpm_config(&folder, &read_php_settings(&folder)?)?;
        }
        let conf = folder.join("httpd.conf");
        // XAMPP macOS runs translated binaries; loading mod_php can exceed five
        // seconds on a cold start. Match the existing diagnostic's bounded budget.
        let xampp_macos = cfg!(target_os = "macos") && p.id == "xampp-macos";
        let compiled = crate::probe::run(
            &p.apache,
            &["-l"],
            Duration::from_secs(if xampp_macos { 12 } else { 3 }),
        )
        .map_err(|e| format!("No se pudieron comprobar los módulos de Apache: {e}"))?;
        if compiled.code != Some(0) {
            return Err(format!("Apache no se puede ejecutar: {}", compiled.stderr));
        }
        let config = if c.target.is_php() {
            apache_config(c, &p, &folder, &health, &compiled.stdout)?
        } else {
            let upstream = proxy.as_ref().map(|(binding, _)| binding.port);
            target::web_config(c, &p, &folder, &health, &compiled.stdout, upstream)?
        };
        // Roll back only Kubo's previous config if syntax checking rejects the candidate.
        reject_symlink(&conf)?;
        let previous = fs::read(&conf).ok();
        atomic_write(&conf, config.as_bytes())?;
        let conf_arg = safe_path(&conf)?;
        let check = crate::probe::run(
            &p.apache,
            &["-t", "-f", &conf_arg],
            Duration::from_secs(if xampp_macos { 12 } else { 5 }),
        )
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
                    Err(e) => format!("No se pudo validar la configuración de Apache: {e}"),
                });
            }
        }
        drop(_port);
        let child = supervisor::spawn_with_components(
            &c.provider_id,
            &folder,
            self.components.as_deref(),
            c.target.is_php(),
        )?;
        let (binding, lease) = proxy.unzip();
        let mut running = Running {
            child,
            logs: Arc::new(Mutex::new(VecDeque::new())),
            lease,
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
            let healthy = match &binding {
                Some(binding) => target::proxy_health(c, binding),
                None => health_check(c, health_route, &token),
            };
            if healthy {
                return Ok(running);
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        running.stop();
        Err(format!(
            "Apache no confirmó {} con el Host del dominio. {}",
            match c.target {
                DomainTarget::Php => "la ejecución PHP",
                DomainTarget::Static { .. } => "la carpeta estática",
                DomainTarget::Proxy { .. } => "la respuesta del proyecto",
            },
            running.text()
        ))
    }
    pub fn stop(&self, domain: &str) -> Result<DomainStatus, String> {
        self.stop_checked(domain, |_, _| Ok(()))
    }
    pub(crate) fn stop_checked(
        &self,
        domain: &str,
        check: impl FnOnce(u64, bool) -> Result<(), String>,
    ) -> Result<DomainStatus, String> {
        let domain = validate_domain(domain)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        inner.check(&domain, check)?;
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
        self.remove_checked(domain, |_, _| Ok(()))
    }
    pub(crate) fn remove_checked(
        &self,
        domain: &str,
        check: impl FnOnce(u64, bool) -> Result<(), String>,
    ) -> Result<(), String> {
        let domain = validate_domain(domain)?;
        let mut inner = self.inner.lock().map_err(io_error)?;
        inner.check(&domain, check)?;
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
        let owned = OWNED_FILES.map(|name| folder.join(name));
        for path in &owned {
            reject_symlink(path)?;
        }
        reject_symlink(&folder.join("health"))?;
        self.persist(&next)?;
        inner.configs = next;
        // Empty PHP-FPM socket folders are removed; anything unexpected stays.
        #[cfg(unix)]
        if let Ok(socket) = fpm_socket(&folder) {
            if let Some(parent) = socket.parent() {
                let _ = fs::remove_dir(parent);
            }
        }
        for path in owned {
            if path.exists() {
                fs::remove_file(path).map_err(io_error)?;
            }
        }
        let _ = fs::remove_dir(folder.join("health"));
        // Preserve non-empty PHP session/temp data; never recursively delete application data.
        let _ = fs::remove_dir(folder.join("php-temp"));
        let _ = fs::remove_dir(folder);
        inner.errors.remove(&domain);
        inner.launch_epochs.remove(&domain);
        inner.agent_epochs.remove(&domain);
        inner.logs.remove(&domain);
        Ok(())
    }
    /// Nonblocking liveness for the owned-service dashboard during startup/shutdown.
    pub(crate) fn try_process_alive(&self, domain: &str) -> Option<bool> {
        let mut inner = self.inner.try_lock().ok()?;
        Some(
            inner
                .running
                .get_mut(domain)
                .is_some_and(|r| matches!(r.child.try_wait(), Ok(None))),
        )
    }
    /// Saved PHP settings, or `None` while the provider defaults apply.
    pub fn php_settings(&self, domain: &str) -> Result<Option<PhpSettings>, String> {
        let domain = validate_domain(domain)?;
        let inner = self.inner.lock().map_err(io_error)?;
        if !inner.configs.iter().any(|c| c.domain == domain) {
            return Err("Dominio no registrado.".into());
        }
        read_php_settings(&self.root.join(domain))
    }
    pub fn save_php_settings(
        &self,
        domain: &str,
        settings: Option<PhpSettings>,
    ) -> Result<(), String> {
        let domain = validate_domain(domain)?;
        if let Some(settings) = &settings {
            settings.validate()?;
        }
        let mut inner = self.inner.lock().map_err(io_error)?;
        let registered = inner
            .configs
            .iter()
            .find(|c| c.domain == domain)
            .ok_or("Dominio no registrado.")?;
        if !registered.target.is_php() {
            return Err("Este dominio no ejecuta PHP.".into());
        }
        if inner.running.contains_key(&domain) {
            return Err("Detén el dominio antes de cambiar su configuración PHP.".into());
        }
        let epoch = inner.next_epoch;
        inner.next_epoch += 1;
        inner.launch_epochs.insert(domain.clone(), epoch);
        let folder = self.root.join(&domain);
        private_dir(&folder)?;
        let file = folder.join(php::FILE);
        reject_symlink(&file)?;
        match settings {
            Some(settings) => atomic_write(
                &file,
                &serde_json::to_vec_pretty(&settings).map_err(io_error)?,
            ),
            None if file.exists() => fs::remove_file(file).map_err(io_error),
            None => Ok(()),
        }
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
        let domain = self.registered(domain)?;
        plan_for(&domain, &hosts::read(Path::new(hosts::HOSTS))?)
    }
    fn registered(&self, domain: &str) -> Result<String, String> {
        let domain = validate_domain(domain)?;
        let inner = self.inner.lock().map_err(io_error)?;
        if !inner.configs.iter().any(|c| c.domain == domain) {
            return Err("Dominio no registrado.".into());
        }
        Ok(domain)
    }
    /// Applies or reverts Kubo's own hosts line after the OS authorizes it.
    pub fn apply_resolution(
        &self,
        domain: &str,
        action: HostsAction,
        revision: &str,
    ) -> Result<ResolutionPlan, String> {
        self.apply_resolution_with(
            domain,
            action,
            revision,
            Path::new(hosts::HOSTS),
            hosts::elevate,
        )
    }
    fn apply_resolution_with(
        &self,
        domain: &str,
        action: HostsAction,
        revision: &str,
        path: &Path,
        elevate: impl FnOnce(HostsAction, &str, &str) -> Result<(), String>,
    ) -> Result<ResolutionPlan, String> {
        // The registry lock is released before waiting on the authorization dialog.
        let domain = self.registered(domain)?;
        let reviewed = plan_for(&domain, &hosts::read(path)?)?;
        if reviewed.revision != revision {
            return Err("El archivo hosts cambió desde la revisión. Revisa de nuevo.".into());
        }
        if reviewed.action.as_deref() != Some(action.name()) {
            return Err("Ese cambio ya no corresponde al estado actual del dominio.".into());
        }
        elevate(action, &domain, revision)?;
        let result = plan_for(&domain, &hosts::read(path)?)?;
        if result.applied != (action == HostsAction::Add) {
            return Err("El sistema no confirmó el cambio en /etc/hosts.".into());
        }
        Ok(result)
    }
}
fn plan_for(domain: &str, bytes: &[u8]) -> Result<ResolutionPlan, String> {
    let text = String::from_utf8_lossy(bytes);
    let current = resolution_from_hosts(domain, &text);
    if current == "hosts_conflict" {
        return Err("El dominio ya tiene una entrada hosts que no apunta a 127.0.0.1. Revisa el conflicto antes de proponer cambios; Kubo no reemplaza entradas ajenas.".into());
    }
    let local = domain.ends_with(".localhost");
    let present = current == "hosts_entry_present";
    let owned = !local && hosts::has_owned_line(domain, &text);
    let line = hosts::owned_line(domain);
    let action = if local || !hosts::supported() {
        None
    } else if owned {
        Some(HostsAction::Remove)
    } else if present {
        None
    } else {
        Some(HostsAction::Add)
    };
    let diff = if local || (present && !owned) {
        String::new()
    } else if owned {
        format!("--- /etc/hosts\n+++ /etc/hosts\n@@ quitar solo la línea de Kubo @@\n-{line}\n")
    } else {
        format!("--- /etc/hosts\n+++ /etc/hosts\n@@ añadir sin reemplazar entradas existentes @@\n+{line}\n")
    };
    let instructions = if local {
        "Los navegadores compatibles resuelven .localhost a loopback. La prueba PHP usa Host directamente; no certifica el DNS del sistema."
    } else if owned {
        "La línea marcada por Kubo está aplicada. Puedes quitarla; el resto del archivo se conserva."
    } else if present {
        "Ya existe una entrada para este dominio en /etc/hosts. No se propone ningún cambio ni se atribuye su propiedad a Kubo."
    } else if action.is_some() {
        "Revisa la línea propuesta. Al aplicar, el sistema pedirá autorización de administrador; Kubo guarda una copia en /etc/hosts.kubo-backup."
    } else {
        "Añade la línea propuesta con un editor con permisos; en este sistema Kubo no la aplica."
    };
    Ok(ResolutionPlan {
        domain: domain.into(),
        target: if local {
            "Navegador (.localhost)".into()
        } else {
            hosts::HOSTS.into()
        },
        diff,
        rollback: if local {
            "No hay cambios del sistema que revertir.".into()
        } else {
            format!(
                "Eliminar únicamente la línea exacta:\n{line}\nConservar cualquier entrada ajena."
            )
        },
        requires_privilege: action.is_some(),
        applied: owned,
        instructions: instructions.into(),
        action: action.map(|a| a.name().into()),
        revision: hosts::revision(bytes),
    })
}
fn resolution(domain: &str) -> &'static str {
    let bytes = hosts::read(Path::new(hosts::HOSTS)).unwrap_or_default();
    resolution_from_hosts(domain, &String::from_utf8_lossy(&bytes))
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
    // Optional compatibility modules come only from the selected existing provider.
    // Missing modules are not installed; Apache reports unsupported project directives.
    for module in [
        "authn_core",
        "authz_user",
        "authn_file",
        "auth_basic",
        "access_compat",
        "setenvif",
        "env",
        "headers",
        "expires",
        "filter",
        "deflate",
        "negotiation",
    ] {
        if compiled
            .lines()
            .any(|line| line.trim() == format!("mod_{module}.c"))
        {
            continue;
        }
        let file = p.modules.join(format!("mod_{module}.so"));
        if file.is_file() {
            config.push_str(&format!(
                "LoadModule {module}_module \"{}\"\n",
                safe_path(&file)?
            ));
        }
    }
    let settings = read_php_settings(folder)?;
    // The proxy and the worker must outlive the longest allowed script.
    let timeout = settings
        .as_ref()
        .map_or(20, |s| s.max_execution_seconds.max(20));
    // mod_proxy_fcgi drops Authorization unless asked; Bearer/Basic APIs need it.
    let pass_auth = if p.fpm.is_some() {
        "CGIPassAuth On"
    } else {
        ""
    };
    let (php_admin, php_handler) = if p.fpm.is_some() {
        for module in ["proxy", "proxy_fcgi"] {
            if !compiled
                .lines()
                .any(|line| line.trim() == format!("mod_{module}.c"))
            {
                let file = p.modules.join(format!("mod_{module}.so"));
                if !file.is_file() {
                    return Err("Falta módulo FastCGI del paquete Apache.".into());
                }
                config.push_str(&format!(
                    "LoadModule {module}_module \"{}\"\n",
                    safe_path(&file)?
                ));
            }
        }
        config.push_str("ProxyRequests Off\n");
        let socket = fpm_socket(folder)?;
        (
            String::new(),
            format!(
                "SetHandler \"proxy:unix:{}|fcgi://localhost\"",
                safe_path(&socket)?
            ),
        )
    } else {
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
        let temp = safe_path(&folder.join("php-temp"))?;
        (format!("php_admin_flag log_errors On\n  php_admin_value error_log /dev/stderr\n  php_admin_value session.save_path \"{temp}\"\n  php_admin_value upload_tmp_dir \"{temp}\"\n  php_admin_value sys_temp_dir \"{temp}\""),"SetHandler application/x-httpd-php".into())
    };
    let php_admin = match &settings {
        Some(settings) if p.fpm.is_none() => format!("{php_admin}{}", settings.apache()),
        _ => php_admin,
    };
    config.push_str(&format!(
        r#"ErrorLog /dev/stderr
LogLevel warn
ServerTokens Prod
ServerSignature Off
TraceEnable Off
Timeout {timeout}
KeepAlive Off
StartServers 1
MinSpareServers 1
MaxSpareServers 2
MaxRequestWorkers 4
TypesConfig /dev/null
{MIME_TYPES}DirectoryIndex index.php index.html index.htm
<Directory />
  AllowOverride None
  Require all denied
</Directory>
<VirtualHost 127.0.0.1:{port}>
  ServerName {domain}
  DocumentRoot "{root}"
  {php_admin}
  <Directory "{root}">
    Options -Indexes +FollowSymLinks
    AllowOverride FileInfo Limit Options=All,MultiViews AuthConfig Indexes
    Require local
    {pass_auth}
  </Directory>
  <FilesMatch "(?i)\.(php[0-9]*|phtml|phar)$">
    {php_handler}
  </FilesMatch>
  <FilesMatch "{PRIVATE_FILES}">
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
        php_admin = php_admin,
        php_handler = php_handler,
        pass_auth = pass_auth,
        timeout = timeout,
        escaped = c.domain.replace('.', "\\.")
    ));
    Ok(config)
}
fn fetch(c: &DomainConfig, route: &str) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(
        &SocketAddrV4::new(Ipv4Addr::LOCALHOST, c.port).into(),
        Duration::from_millis(200),
    )
    .ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    write!(
        stream,
        "GET {route} HTTP/1.0\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
        c.domain, c.port
    )
    .ok()?;
    let mut response = String::new();
    let _ = stream.take(8192).read_to_string(&mut response);
    Some(response)
}
fn health_check(c: &DomainConfig, route: &str, token: &str) -> bool {
    fetch(c, route).is_some_and(|response| {
        (response.starts_with("HTTP/1.1 200 ") || response.starts_with("HTTP/1.0 200 "))
            && response
                .split_once("\r\n\r\n")
                .is_some_and(|(_, body)| body == token)
    })
}
fn reconcile(inner: &mut Inner) {
    let lost: Vec<String> = inner
        .running
        .iter()
        .filter(|(_, r)| r.lease.as_ref().is_some_and(|lease| !lease.alive()))
        .map(|(domain, _)| domain.clone())
        .collect();
    for domain in lost {
        if let Some(mut running) = inner.running.remove(&domain) {
            running.stop();
            inner.logs.insert(domain.clone(), running.text());
        }
        inner.errors.insert(
            domain,
            "El proyecto asociado dejó de estar disponible; se detuvo el proxy.".into(),
        );
    }
}

fn read_php_settings(folder: &Path) -> Result<Option<PhpSettings>, String> {
    let file = folder.join(php::FILE);
    reject_symlink(&file)?;
    if !file.exists() {
        return Ok(None);
    }
    if fs::metadata(&file).map_err(io_error)?.len() > 4096 {
        return Err("La configuración PHP guardada no es válida.".into());
    }
    let settings: PhpSettings =
        serde_json::from_slice(&fs::read(file).map_err(io_error)?).map_err(io_error)?;
    settings.validate()?;
    Ok(Some(settings))
}

#[cfg(all(test, unix))]
mod tests;

#[cfg(unix)]
fn stored_socket_id(folder: &Path) -> Option<String> {
    let id = fs::read_to_string(folder.join("fpm-socket-id")).ok()?;
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}
#[cfg(unix)]
fn fpm_socket(folder: &Path) -> Result<PathBuf, String> {
    let id = stored_socket_id(folder).ok_or("Identificador PHP-FPM inválido.")?;
    let base = Path::new("/tmp")
        .canonicalize()
        .map_err(io_error)?
        .join(format!("kubo-fpm-{}", unsafe { libc::geteuid() }));
    crate::services::storage::private_existing(&base)?;
    let dir = base.join(id);
    crate::services::storage::private_existing(&dir)?;
    Ok(dir.join("php.sock"))
}
#[cfg(windows)]
fn fpm_socket(_folder: &Path) -> Result<PathBuf, String> {
    Err("PHP-FPM no está disponible en Windows.".into())
}
#[cfg(windows)]
fn write_fpm_config(_folder: &Path, _settings: &Option<PhpSettings>) -> Result<(), String> {
    Err("PHP-FPM no está disponible en Windows.".into())
}
#[cfg(unix)]
fn write_fpm_config(folder: &Path, settings: &Option<PhpSettings>) -> Result<(), String> {
    // Reuse this domain's identifier so restarts don't accumulate folders in /tmp.
    reject_symlink(&folder.join("fpm-socket-id"))?;
    let id = match stored_socket_id(folder) {
        Some(id) => id,
        None => {
            let mut random = [0; 16];
            getrandom::fill(&mut random).map_err(io_error)?;
            random.iter().map(|b| format!("{b:02x}")).collect()
        }
    };
    let base = Path::new("/tmp")
        .canonicalize()
        .map_err(io_error)?
        .join(format!("kubo-fpm-{}", unsafe { libc::geteuid() }));
    crate::services::storage::directory(&base)?;
    crate::services::storage::directory(&base.join(&id))?;
    atomic_write(&folder.join("fpm-socket-id"), id.as_bytes())?;
    let socket = safe_path(&fpm_socket(folder)?)?;
    let temp = safe_path(&folder.join("php-temp"))?;
    reject_symlink(&folder.join("php-fpm.pid"))?;
    let pid = safe_path(&folder.join("php-fpm.pid"))?;
    let ca_file = if cfg!(target_os = "linux") {
        "/etc/ssl/certs/ca-certificates.crt"
    } else {
        "/etc/ssl/cert.pem"
    };
    let config=format!("[global]\ndaemonize = no\nerror_log = /dev/stderr\npid = \"{pid}\"\n[www]\nlisten = {socket}\nlisten.mode = 0600\npm = ondemand\npm.max_children = 4\npm.process_idle_timeout = 10s\nclear_env = yes\nsecurity.limit_extensions = .php .php8 .phtml .phar\nphp_admin_flag[log_errors] = on\nphp_admin_value[openssl.cafile] = {ca_file}\nphp_admin_value[error_log] = /dev/stderr\nphp_admin_value[session.save_path] = \"{temp}\"\nphp_admin_value[upload_tmp_dir] = \"{temp}\"\nphp_admin_value[sys_temp_dir] = \"{temp}\"\n");
    // Later lines win in a PHP-FPM pool, so saved settings follow the defaults.
    let config = match settings {
        Some(settings) => format!("{config}{}", settings.fpm()),
        None => config,
    };
    atomic_write(&folder.join("php-fpm.conf"), config.as_bytes())
}
