use super::*;
use crate::services::{Action, Input as ServiceInput, Kind, Manager};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u8,
    dismissed: bool,
    services: BTreeMap<String, String>,
    verified: BTreeSet<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstallInput {
    pub components: Vec<String>,
    pub web_port: u16,
    pub mysql_port: u16,
    pub postgres_port: u16,
    #[serde(default)]
    pub password: String,
    pub consent: bool,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub component_id: String,
    pub phase: String,
    pub bytes: u64,
    pub total: u64,
    pub service_id: Option<String>,
    pub error: Option<String>,
    pub note: Option<String>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub status: String,
    pub steps: Vec<Step>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageView {
    pub package: Package,
    pub installed: bool,
    pub available: bool,
    pub needs_password: bool,
    pub service_id: Option<String>,
    pub service_port: Option<u16>,
    pub error: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub needs_setup: bool,
    pub destination: String,
    pub packages: Vec<PackageView>,
    pub job: Option<Job>,
    pub unavailable: Option<String>,
}
struct Inner {
    prefs: Preferences,
    job: Option<Job>,
    cancel: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
pub struct Controller {
    store: Arc<Store>,
    services: Arc<Manager>,
    bundle: Option<PathBuf>,
    inner: Mutex<Inner>,
    closing: AtomicBool,
}
fn key(role: Role) -> &'static str {
    match role {
        Role::Web => "web",
        Role::Mysql => "mysql",
        Role::Postgres => "postgres",
    }
}
fn kind(role: Role) -> Kind {
    match role {
        Role::Web => Kind::Apache,
        Role::Mysql => Kind::Mysql,
        Role::Postgres => Kind::Postgres,
    }
}
impl Controller {
    pub fn new(
        store: Arc<Store>,
        services: Arc<Manager>,
        bundle: Option<PathBuf>,
    ) -> Result<Self, String> {
        let path = store.root().join("preferences.json");
        let prefs = if std::fs::symlink_metadata(&path).is_ok() {
            let prefs: Preferences = serde_json::from_slice(&read(&path)?).map_err(io_error)?;
            if prefs.version != 1
                || prefs.services.len() > 3
                || prefs.services.iter().any(|(k, v)| {
                    !matches!(k.as_str(), "web" | "mysql" | "postgres")
                        || v.len() != 32
                        || !v.bytes().all(|b| b.is_ascii_hexdigit())
                })
            {
                return Err(
                    "Preferencias de instalación incompatibles; se conservaron los datos.".into(),
                );
            }
            prefs
        } else {
            Preferences {
                version: 1,
                ..Default::default()
            }
        };
        Ok(Self {
            store,
            services,
            bundle,
            inner: Mutex::new(Inner {
                prefs,
                job: None,
                cancel: Arc::new(AtomicBool::new(false)),
                worker: None,
            }),
            closing: AtomicBool::new(false),
        })
    }
    fn save(&self, prefs: &Preferences) -> Result<(), String> {
        write(
            &self.store.root().join("preferences.json"),
            &serde_json::to_vec(prefs).map_err(io_error)?,
        )
    }
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        let (prefs, job) = {
            let inner = self.inner.lock().unwrap();
            (inner.prefs.clone(), inner.job.clone())
        };
        let services = self.services.list()?;
        let packages = self
            .store
            .packages()
            .into_iter()
            .map(|p| {
                let installed = self.store.installed(&p.id);
                let error = installed.as_ref().err().cloned().or_else(platform_error);
                let installed = installed.ok().flatten().is_some();
                let available = error.is_none()
                    && (!p.bundled
                        || installed
                        || self
                            .bundle
                            .as_ref()
                            .is_some_and(|b| b.join(&p.url).is_file()));
                let service = prefs
                    .services
                    .get(key(p.role))
                    .and_then(|id| {
                        services
                            .iter()
                            .find(|s| s.config.id == *id && s.config.kind == kind(p.role))
                    })
                    .map(|s| (s.config.id.clone(), s.config.port));
                let needs_password = p.role != Role::Web
                    && (!prefs.verified.contains(key(p.role)) || service.is_none());
                PackageView {
                    package: p,
                    installed,
                    available,
                    needs_password,
                    service_port: service.as_ref().map(|s| s.1),
                    service_id: service.map(|s| s.0),
                    error,
                }
            })
            .collect::<Vec<_>>();
        let unavailable=(!packages.iter().any(|p|p.package.role==Role::Web&&p.available)).then(||"Este ejecutable no incluye el stack Apache/PHP verificado para esta plataforma. Utiliza el paquete completo de Kubo para tu equipo.".into());
        Ok(Snapshot {
            needs_setup: !prefs.dismissed,
            destination: self.store.root().to_string_lossy().into_owned(),
            packages,
            job,
            unavailable,
        })
    }
    pub fn dismiss(&self) -> Result<Snapshot, String> {
        let mut inner = self.inner.lock().unwrap();
        inner.prefs.dismissed = true;
        self.save(&inner.prefs)?;
        drop(inner);
        self.snapshot()
    }
    pub fn start(self: &Arc<Self>, input: InstallInput) -> Result<Snapshot, String> {
        if self.closing.load(Ordering::SeqCst) {
            return Err("Kubo está cerrando la instalación.".into());
        }
        if !input.consent {
            return Err("Confirma el destino y las licencias antes de instalar.".into());
        }
        let view = self.snapshot()?;
        if input.components.is_empty() || input.components.len() > 3 {
            return Err("Selecciona entre uno y tres componentes.".into());
        }
        let mut selected = Vec::new();
        let mut roles = BTreeSet::new();
        let mut ports = BTreeSet::new();
        for id in &input.components {
            let p = view
                .packages
                .iter()
                .find(|p| p.package.id == *id && p.available)
                .ok_or("Componente no disponible para esta instalación.")?;
            if !roles.insert(key(p.package.role)) {
                return Err("No se puede seleccionar dos veces el mismo motor.".into());
            }
            let port = match p.package.role {
                Role::Web => input.web_port,
                Role::Mysql => input.mysql_port,
                Role::Postgres => input.postgres_port,
            };
            if port < 1024 || port == 5432 || !ports.insert(port) {
                return Err("Usa puertos diferentes entre 1024 y 65535, evitando 5432.".into());
            }
            if p.needs_password
                && (input.password.len() < 8
                    || input.password.len() > 1024
                    || input.password.contains(['\r', '\n', '\0']))
            {
                return Err("Indica una contraseña de 8–1024 bytes para las bases nuevas o pendientes de verificar.".into());
            }
            selected.push(p.package.clone());
        }
        selected.sort_by_key(|p| match p.role {
            Role::Web => 0,
            Role::Mysql => 1,
            Role::Postgres => 2,
        });
        let mut inner = self.inner.lock().unwrap();
        if inner.worker.as_ref().is_some_and(|h| !h.is_finished()) {
            return Err("Ya hay una instalación en curso.".into());
        }
        if let Some(worker) = inner.worker.take() {
            let _ = worker.join();
        }
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(io_error)?;
        inner.cancel = Arc::new(AtomicBool::new(false));
        let cancel = inner.cancel.clone();
        inner.job = Some(Job {
            id: random.iter().map(|b| format!("{b:02x}")).collect(),
            status: "running".into(),
            steps: selected
                .iter()
                .map(|p| Step {
                    component_id: p.id.clone(),
                    phase: "waiting".into(),
                    bytes: 0,
                    total: p.size,
                    service_id: None,
                    error: None,
                    note: None,
                })
                .collect(),
        });
        let controller = self.clone();
        inner.worker = Some(
            std::thread::Builder::new()
                .name("kubo-installer".into())
                .spawn(move || controller.execute(selected, input, cancel))
                .map_err(io_error)?,
        );
        drop(inner);
        self.snapshot()
    }
    fn phase(&self, id: &str, phase: &str, bytes: u64, total: u64) {
        let mut inner = self.inner.lock().unwrap();
        if inner.cancel.load(Ordering::SeqCst) {
            return;
        }
        if let Some(step) = inner
            .job
            .as_mut()
            .and_then(|j| j.steps.iter_mut().find(|s| s.component_id == id))
        {
            step.phase = phase.into();
            step.bytes = bytes;
            step.total = total;
        }
    }
    fn execute(&self, selected: Vec<Package>, input: InstallInput, cancel: Arc<AtomicBool>) {
        for p in selected {
            if cancel.load(Ordering::SeqCst) || self.closing.load(Ordering::SeqCst) {
                break;
            }
            let result = (|| {
                self.store.install(
                    &p.id,
                    self.bundle.as_deref(),
                    &cancel,
                    |phase, bytes, total| self.phase(&p.id, phase, bytes, total),
                )?;
                if cancel.load(Ordering::SeqCst) {
                    return Err("Instalación cancelada.".into());
                }
                self.phase(&p.id, "preparing", 0, 0);
                let existing = {
                    let inner = self.inner.lock().unwrap();
                    inner.prefs.services.get(key(p.role)).cloned()
                };
                let statuses = self.services.list()?;
                let existing = existing.and_then(|id| {
                    statuses
                        .iter()
                        .find(|s| s.config.id == id && s.config.kind == kind(p.role))
                        .cloned()
                });
                let (service, was_running) = if let Some(s) = existing {
                    let active = s.state == "running";
                    (s, active)
                } else {
                    let port = match p.role {
                        Role::Web => input.web_port,
                        Role::Mysql => input.mysql_port,
                        Role::Postgres => input.postgres_port,
                    };
                    let provisioned = self.services.provision_cancellable(
                        ServiceInput {
                            name: match p.role {
                                Role::Web => "Apache/PHP de Kubo",
                                Role::Mysql => "MySQL de Kubo",
                                Role::Postgres => "PostgreSQL de Kubo",
                            }
                            .into(),
                            provider_id: format!("kubo-{}", p.id),
                            port,
                            password: input.password.clone(),
                        },
                        &cancel,
                    );
                    let service=provisioned.map_err(|e|format!("{e} Si se creó una instancia fallida, sus archivos se conservaron y el puerto {port} sigue reservado. Revisa Inicio y elige otro puerto para reintentar; no se reinicializan datos existentes."))?;
                    let mut inner = self.inner.lock().unwrap();
                    inner
                        .prefs
                        .services
                        .insert(key(p.role).into(), service.config.id.clone());
                    inner.prefs.verified.remove(key(p.role));
                    self.save(&inner.prefs)?;
                    (service, false)
                };
                {
                    let mut inner = self.inner.lock().unwrap();
                    if let Some(step) = inner
                        .job
                        .as_mut()
                        .and_then(|j| j.steps.iter_mut().find(|s| s.component_id == p.id))
                    {
                        step.service_id = Some(service.config.id.clone());
                        if service.config.provider_id != format!("kubo-{}", p.id) {
                            step.note=Some("Se conservó la instancia anterior y sus datos; no se migró su versión.".into());
                        }
                    }
                }
                if cancel.load(Ordering::SeqCst) {
                    return Err(
                        "Instalación cancelada; la instancia preparada se conservó detenida."
                            .into(),
                    );
                }
                self.phase(&p.id, "starting", 0, 0);
                let result = self
                    .services
                    .action(Some(&service.config.id), Action::Start)?;
                if let Some(error) = result.into_iter().find_map(|r| r.error) {
                    return Err(error);
                }
                let result = (|| {
                    if cancel.load(Ordering::SeqCst) {
                        return Err("Instalación cancelada.".into());
                    }
                    let needs_verification = !self
                        .inner
                        .lock()
                        .unwrap()
                        .prefs
                        .verified
                        .contains(key(p.role));
                    if needs_verification && p.role != Role::Web {
                        self.phase(&p.id, "verifyingService", 0, 0);
                        self.services
                            .verify_credentials(&service.config.id, &input.password)?;
                    }
                    if cancel.load(Ordering::SeqCst) {
                        return Err("Instalación cancelada.".into());
                    }
                    let mut inner = self.inner.lock().unwrap();
                    inner.prefs.verified.insert(key(p.role).into());
                    self.save(&inner.prefs)?;
                    Ok::<_, String>(())
                })();
                if result.is_err() && !was_running {
                    let _ = self.services.action(Some(&service.config.id), Action::Stop);
                }
                result
            })();
            let mut inner = self.inner.lock().unwrap();
            let cancelled = cancel.load(Ordering::SeqCst);
            if let Some(step) = inner
                .job
                .as_mut()
                .and_then(|j| j.steps.iter_mut().find(|s| s.component_id == p.id))
            {
                match result {
                    Ok(()) => {
                        step.phase = if cancelled { "cancelled" } else { "complete" }.into();
                    }
                    Err(e) => {
                        step.phase = if cancelled { "cancelled" } else { "error" }.into();
                        step.error = Some(e);
                    }
                }
            }
        }
        let mut inner = self.inner.lock().unwrap();
        let cancelled = cancel.load(Ordering::SeqCst);
        let mut success = inner
            .job
            .as_ref()
            .is_some_and(|j| j.steps.iter().all(|s| s.phase == "complete"));
        if success && !cancelled {
            inner.prefs.dismissed = true;
            if let Err(e) = self.save(&inner.prefs) {
                success = false;
                if let Some(step) = inner.job.as_mut().and_then(|j| j.steps.last_mut()) {
                    step.phase = "error".into();
                    step.error = Some(format!(
                        "Los servicios se prepararon, pero no se guardó la configuración: {e}"
                    ));
                }
            }
        }
        if let Some(job) = inner.job.as_mut() {
            job.status = if cancelled {
                "cancelled"
            } else if success {
                "complete"
            } else {
                "error"
            }
            .into();
            if cancelled {
                for step in &mut job.steps {
                    if step.phase != "complete" && step.phase != "error" {
                        step.phase = "cancelled".into();
                    }
                }
            }
        }
    }
    pub fn cancel(&self, id: &str) -> Result<Snapshot, String> {
        let mut inner = self.inner.lock().unwrap();
        if inner
            .job
            .as_ref()
            .is_none_or(|j| j.id != id || j.status != "running")
        {
            return Err("No hay un trabajo activo con ese ID.".into());
        }
        inner.cancel.store(true, Ordering::SeqCst);
        if let Some(job) = inner.job.as_mut() {
            job.status = "cancelling".into();
        }
        drop(inner);
        self.snapshot()
    }
    pub fn shutdown(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let worker = {
            let mut inner = self.inner.lock().unwrap();
            inner.cancel.store(true, Ordering::SeqCst);
            inner.worker.take()
        };
        self.services.shutdown();
        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }
}

fn platform_error() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*SUPPORTED.get_or_init(|| {
            crate::probe::run(
                Path::new("/usr/bin/sw_vers"),
                &["-productVersion"],
                std::time::Duration::from_secs(2),
            )
            .ok()
            .filter(|r| r.code == Some(0))
            .is_some_and(|r| supported_macos_version(&r.stdout))
        }) {
            return Some("El instalador verificado requiere macOS 15 o posterior.".into());
        }
    }
    None
}

#[cfg(any(target_os = "macos", all(test, unix)))]
pub(super) fn supported_macos_version(version: &str) -> bool {
    version
        .trim()
        .split('.')
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|v| v >= 15)
}
