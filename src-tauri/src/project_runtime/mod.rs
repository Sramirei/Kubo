//! Recetas revisadas de proyectos locales. Nunca se interpreta start_command.
use crate::projects::Project;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Child,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
mod manifest;
mod proxy;
mod supervisor;
pub use supervisor::run_mode;
#[cfg(all(test, unix))]
mod tests;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeInput {
    pub script: String,
    pub provider_id: String,
    pub port: u16,
    pub proxy: Option<ProxyEndpoint>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProxyEndpoint {
    pub domain: String,
    pub port: u16,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub project_id: String,
    pub input: RuntimeInput,
    pub revision: String,
    pub argv: Vec<String>,
    pub node: String,
    pub npm: String,
    pub reviewed_files: Vec<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub project_id: String,
    pub scripts: Vec<ScriptView>,
    pub providers: Vec<ProviderView>,
    pub reason: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct ScriptView {
    pub name: String,
    pub command: String,
    pub supported: bool,
    pub reason: Option<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,
    pub node: String,
    pub npm: String,
    pub node_version: String,
    pub npm_version: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub project_id: String,
    pub state: String,
    pub url: Option<String>,
    pub error: Option<String>,
    pub recipe: Option<Plan>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn digest(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn string(path: &Path) -> Result<String, String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| "Ruta no UTF-8.".into())
}
fn private_dir(path: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(path).map_err(err)?;
    if fs::symlink_metadata(path).map_err(err)?.is_symlink() {
        return Err("Directorio de ejecución enlazado.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(err)?;
    }
    path.canonicalize().map_err(err)
}
// Exclusión estable entre procesos para publicar o liberar una ejecución.
// El marcador active se elimina al parar, por lo que su inode no sirve para este bloqueo.
fn registry_lock(dir: &Path) -> Result<fs::File, String> {
    let mut options = fs::OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(dir.join("registry.lock")).map_err(err)?;
    if !file.metadata().map_err(err)?.is_file() {
        return Err("Bloqueo de entorno inválido.".into());
    }
    file.try_lock()
        .map_err(|_| "Otro proceso está preparando o liberando este entorno.")?;
    Ok(file)
}
#[cfg(unix)]
fn store(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tmp =
        tempfile::NamedTempFile::new_in(file.parent().ok_or("Ruta inválida.")?).map_err(err)?;
    tmp.write_all(bytes).map_err(err)?;
    tmp.persist(file).map_err(err)?;
    Ok(())
}
#[cfg(unix)]
const LOG_LIMIT: usize = 16384;
type Logs = Arc<Mutex<VecDeque<u8>>>;
struct Running {
    child: Child,
    started: Instant,
    secret: String,
    stopping: Option<Instant>,
    ready_once: bool,
}
struct Entry {
    status: Status,
    run: Option<Running>,
    logs: Logs,
    dir: PathBuf,
    /// Dominios que están usando esta instancia como destino.
    consumers: BTreeSet<String>,
}
impl Entry {
    fn load(root: &Path, id: &str) -> Result<Self, String> {
        if id.is_empty() || id.len() > 256 {
            return Err("Identificador de proyecto inválido.".into());
        }
        let dir = root.join(digest(id));
        let recipe = manifest::read(&dir.join("recipe.json"), 1 << 20)?
            .map(|bytes| serde_json::from_slice::<Plan>(&bytes).map_err(err))
            .transpose()?;
        if recipe.as_ref().is_some_and(|p| p.project_id != id) {
            return Err("Receta de otro proyecto.".into());
        }
        Ok(Self {
            status: Status {
                project_id: id.into(),
                state: "stopped".into(),
                url: None,
                error: None,
                recipe,
            },
            run: None,
            logs: Logs::default(),
            dir,
            consumers: BTreeSet::new(),
        })
    }
    fn state(&mut self, state: &str, error: Option<&str>) -> Status {
        self.status.state = state.into();
        self.status.error = error.map(str::to_owned);
        self.status.url = None;
        self.status.clone()
    }
    fn refresh(&mut self) -> Result<Status, String> {
        if let Some(run) = self.run.as_mut() {
            if run.child.try_wait().map_err(err)?.is_some() {
                let stopping = run.stopping.is_some();
                self.run = None;
                if stopping {
                    self.state("stopped", None);
                } else {
                    self.state("error", Some("El proceso terminó. Revisa los registros."));
                }
            } else if let Some(since) = run.stopping {
                if since.elapsed() >= Duration::from_secs(16) {
                    return Ok(self.state(
                        "uncertain",
                        Some("No se pudo confirmar el cierre del grupo."),
                    ));
                }
                return Ok(self.state("stopping", None));
            } else {
                let port = self
                    .status
                    .recipe
                    .as_ref()
                    .ok_or("Falta la receta activa.")?
                    .input
                    .port;
                if supervisor::healthy(port, &run.secret)
                    && run.child.try_wait().map_err(err)?.is_none()
                {
                    run.ready_once = true;
                    self.state("ready", None);
                    self.status.url = Some(format!("http://127.0.0.1:{port}/"));
                } else if run.ready_once || run.started.elapsed() >= Duration::from_secs(60) {
                    return Ok(self.state("uncertain",Some("No se pudo verificar la respuesta propia de Vite. Detén el entorno y revisa los registros.")));
                }
                return Ok(self.status.clone());
            }
        }
        if self.dir.join("active").try_exists().map_err(err)? {
            return Ok(self.state("uncertain",Some("No se ha confirmado la salida del grupo anterior. Kubo no adoptará procesos externos.")));
        }
        if self.status.state == "uncertain" {
            self.state("stopped", None);
        }
        Ok(self.status.clone())
    }
    fn request_stop(&mut self) {
        if let Some(run) = self.run.as_mut() {
            run.stopping.get_or_insert_with(Instant::now);
            drop(run.child.stdin.take());
        }
    }
}
pub struct Manager {
    root: PathBuf,
    entries: Mutex<HashMap<String, Arc<Mutex<Entry>>>>,
    closing: AtomicBool,
}
impl Manager {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        if !cfg!(any(target_os = "macos", target_os = "linux")) {
            return Err("La ejecución de proyectos requiere macOS o Linux.".into());
        }
        Ok(Self {
            root: private_dir(&root)?,
            entries: Mutex::default(),
            closing: AtomicBool::new(false),
        })
    }
    fn entry(&self, id: &str) -> Result<Arc<Mutex<Entry>>, String> {
        let mut map = self.entries.lock().map_err(err)?;
        if let Some(e) = map.get(id) {
            return Ok(e.clone());
        }
        let entry = Arc::new(Mutex::new(Entry::load(&self.root, id)?));
        map.insert(id.into(), entry.clone());
        Ok(entry)
    }
    pub fn inspect(&self, p: &Project) -> Result<Inspection, String> {
        manifest::inspect(p)
    }
    pub fn preview(&self, p: &Project, input: RuntimeInput) -> Result<Plan, String> {
        manifest::plan(
            &self.root.join(digest(&p.id)),
            &p.id,
            &manifest::folder(p)?,
            input,
        )
    }
    pub fn start(
        &self,
        p: &Project,
        input: RuntimeInput,
        reviewed: &str,
    ) -> Result<Status, String> {
        let entry = self.entry(&p.id)?;
        let mut e = entry.lock().map_err(err)?;
        if self.closing.load(Ordering::Acquire) {
            return Err("Kubo se está cerrando.".into());
        }
        e.refresh()?;
        if e.run.is_some() || e.status.state == "uncertain" {
            return Err("Detén primero el entorno activo o verifica su cierre.".into());
        }
        let folder = manifest::folder(p)?;
        let plan = manifest::plan(&e.dir, &p.id, &folder, input)?;
        if plan.revision != reviewed {
            return Err("La receta cambió. Revísala y autoriza el inicio de nuevo.".into());
        }
        TcpListener::bind(("127.0.0.1", plan.input.port))
            .map_err(|_| "Puerto ocupado o no disponible. Elige otro puerto.")?;
        private_dir(&e.dir)?;
        // Solo el supervisor que obtenga la exclusión puede persistir la receta.
        e.status.recipe = Some(plan.clone());
        e.logs = Logs::default();
        e.run = Some(supervisor::launch(&e.dir, &folder, plan, &e.logs)?);
        Ok(e.state("starting", None))
    }
    pub fn status(&self, id: &str) -> Result<Status, String> {
        self.entry(id)?.lock().map_err(err)?.refresh()
    }
    /// Identificador opaco de la ejecución, incluso si su HTTP está sin confirmar.
    pub fn generation(&self, id: &str) -> Result<Option<String>, String> {
        let entry = self.entry(id)?;
        let mut e = entry.lock().map_err(err)?;
        e.refresh()?;
        Ok(e.run
            .as_ref()
            .map(|run| digest(format!("generation:{}", run.secret))))
    }
    pub fn logs(&self, id: &str) -> Result<String, String> {
        let logs = self.entry(id)?.lock().map_err(err)?.logs.clone();
        let mut bytes = logs.lock().map_err(err)?;
        Ok(String::from_utf8_lossy(bytes.make_contiguous()).into_owned())
    }
    pub fn stop(&self, id: &str) -> Result<Status, String> {
        let entry = self.entry(id)?;
        {
            let mut e = entry.lock().map_err(err)?;
            if e.run.is_some() && !e.consumers.is_empty() {
                let domains: Vec<_> = e.consumers.iter().cloned().collect();
                return Err(format!(
                    "Detén primero el dominio que usa este proyecto: {}.",
                    domains.join(", ")
                ));
            }
            e.request_stop();
        }
        self.wait_stopped(&entry)
    }
    fn wait_stopped(&self, entry: &Mutex<Entry>) -> Result<Status, String> {
        loop {
            let status = entry.lock().map_err(err)?.refresh()?;
            if status.state != "stopping" {
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    /// Salida manual de "uncertain": el usuario confirma que no quedan procesos.
    /// No señala PIDs; exige supervisor terminado y puerto libre.
    pub fn release(&self, id: &str) -> Result<Status, String> {
        let entry = self.entry(id)?;
        let mut e = entry.lock().map_err(err)?;
        e.refresh()?;
        if e.run.is_some() {
            return Err("El entorno sigue activo. Usa Detener.".into());
        }
        let marker = e.dir.join("active");
        if marker.try_exists().map_err(err)? {
            let _guard = registry_lock(&e.dir)?;
            let file = fs::File::open(&marker).map_err(err)?;
            file.try_lock()
                .map_err(|_| "El supervisor anterior sigue en marcha. Espera unos segundos.")?;
            let fresh = Entry::load(&self.root, id)?.status.recipe;
            let bytes = manifest::read(&marker, 32)?.ok_or("Falta el marcador activo.")?;
            let port = if bytes.is_empty() {
                // Compatibilidad con los marcadores vacíos de la versión anterior.
                fresh
                    .as_ref()
                    .ok_or("Falta la receta para comprobar el puerto.")?
                    .input
                    .port
            } else {
                serde_json::from_slice::<u16>(&bytes).map_err(err)?
            };
            if port < 1024 {
                return Err("Puerto del marcador inválido.".into());
            }
            TcpListener::bind(("127.0.0.1", port)).map_err(|_| {
                format!("El puerto {port} sigue ocupado. Cierra ese proceso antes de liberar.")
            })?;
            e.status.recipe = fresh;
            fs::remove_file(marker).map_err(err)?;
        }
        e.refresh()
    }
    pub fn shutdown(&self) {
        self.closing.store(true, Ordering::Release);
        let Ok(entries) = self.entries.lock().map(|m| m.clone()) else {
            return;
        };
        for e in entries.values() {
            if let Ok(mut e) = e.lock() {
                e.request_stop()
            }
        }
        // Al cerrar Kubo se detiene todo, haya o no dominios consumiendo.
        for e in entries.values() {
            let _ = self.wait_stopped(e);
        }
    }
}
