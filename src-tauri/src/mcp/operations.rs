//! Planes de entorno propuestos por un agente (M2). El plan que se ejecuta es el
//! guardado aquí; solo la interfaz local puede aprobarlo.
use super::state::random_hex;
use super::*;
use crate::domains::DomainInput;
use crate::project_runtime::Plan as Recipe;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

const PENDING_PER_CLIENT: usize = 20;
const RECORDS: usize = 200;
const TTL: Duration = Duration::from_secs(1800);
const START_WAIT: Duration = Duration::from_secs(70);
const DENIED: &str = "Acceso MCP no autorizado o recurso caducado. Revisa los permisos en Kubo.";
const CHANGED: &str = "El entorno cambió desde que se aprobó. Prepara un plan nuevo.";

#[derive(Clone, Debug)]
pub struct Prepared {
    pub runtime: Option<RuntimeStep>,
    pub domain: Option<DomainStep>,
}
#[derive(Clone, Debug)]
pub struct RuntimeStep {
    pub recipe: Recipe,
    pub starts: bool,
    pub generation: Option<String>,
}
#[derive(Clone, Debug)]
pub struct DomainStep {
    pub input: DomainInput,
    pub creates: bool,
    pub root: String,
    pub generation: Option<u64>,
    pub running: bool,
}
pub struct Observed {
    pub generation: Option<String>,
    pub state: String,
    pub revision: Option<String>,
    pub url: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct Site {
    pub generation: u64,
    pub input: DomainInput,
    pub running: bool,
    pub url: String,
}
pub type Check<'a> = dyn Fn() -> Result<(), String> + 'a;
/// Operaciones propias de Kubo. No incluye instalaciones, hosts, certificados ni SQL.
pub trait Environment: Send + Sync {
    fn identity(&self, project_id: &str) -> Result<String, String>;
    /// Metadatos para el agente: sin rutas, comandos ni registros.
    fn inspect(&self, project_id: &str) -> Result<Value, String>;
    fn prepare(&self, project_id: &str, request: &EnvironmentRequest) -> Result<Prepared, String>;
    fn runtime(&self, project_id: &str) -> Result<Observed, String>;
    fn verify_recipe(&self, recipe: &Recipe, generation: &str) -> Result<(), String>;
    fn start_runtime(
        &self,
        project_id: &str,
        recipe: &Recipe,
        check: &Check<'_>,
    ) -> Result<String, String>;
    fn stop_runtime(
        &self,
        project_id: &str,
        generation: &str,
        check: &Check<'_>,
    ) -> Result<(), String>;
    fn domain(&self, name: &str) -> Result<Option<Site>, String>;
    fn create_domain(&self, step: &DomainStep, check: &Check<'_>) -> Result<u64, String>;
    fn start_domain(&self, name: &str, generation: u64, check: &Check<'_>) -> Result<u64, String>;
    fn stop_domain(&self, name: &str, generation: u64, check: &Check<'_>) -> Result<(), String>;
    fn remove_domain(&self, name: &str, generation: u64, check: &Check<'_>) -> Result<(), String>;
}

/// Vista local: incluye lo que se va a ejecutar. El agente recibe `agent_view`.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationView {
    pub id: String,
    pub operation_id: Option<String>,
    pub client_id: String,
    pub agent: String,
    pub project: String,
    pub action: String,
    pub status: String,
    pub hash: String,
    pub runtime: Option<RuntimeSummary>,
    pub domain: Option<DomainSummary>,
    /// Dominios que detendrá un plan de detención.
    pub stops: Vec<String>,
    /// Cambios realmente aplicados, en orden.
    pub steps: Vec<String>,
    pub url: Option<String>,
    pub error: Option<String>,
    /// Detalle del error para la interfaz; nunca se entrega al agente.
    pub detail: Option<String>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSummary {
    pub script: String,
    pub port: u16,
    pub starts: bool,
    pub argv: Vec<String>,
    pub files: Vec<String>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainSummary {
    pub name: String,
    pub port: u16,
    #[serde(rename = "type")]
    pub kind: String,
    pub folder: String,
    pub creates: bool,
}

struct Record {
    view: OperationView,
    revoked: Arc<AtomicBool>,
    resource: Resource,
    prepared: Prepared,
    stops: Vec<Site>,
    stop_generation: Option<String>,
    created: Instant,
}
impl Record {
    fn pending(&self) -> bool {
        matches!(self.view.status.as_str(), "awaitingApproval" | "approved")
    }
    fn project_id(&self) -> &str {
        match &self.resource.selection {
            Selection::Project { project_id, .. } => project_id,
            _ => "",
        }
    }
    /// Dos operaciones no pueden tocar a la vez el mismo proyecto, nombre o puerto.
    fn conflicts(&self, other: &Record) -> bool {
        let sites = |r: &Record| {
            r.prepared
                .domain
                .iter()
                .map(|d| &d.input)
                .chain(r.stops.iter().map(|s| &s.input))
                .map(|d| (d.domain.clone(), d.port))
                .collect::<Vec<_>>()
        };
        let a = sites(self);
        let b = sites(other);
        let ports = |r: &Record, sites: &[(String, u16)]| {
            sites
                .iter()
                .map(|s| s.1)
                .chain(r.prepared.runtime.iter().map(|t| t.recipe.input.port))
                .collect::<Vec<_>>()
        };
        self.project_id() == other.project_id()
            || a.iter().any(|x| b.iter().any(|y| x.0 == y.0))
            || ports(self, &a).iter().any(|p| ports(other, &b).contains(p))
    }
}
struct Records {
    // Independiente de la retención del historial. Una entrada por dominio.
    owned: HashMap<String, (String, String, Site)>,
    items: Vec<Record>,
    /// (cliente, hash) de entornos que el usuario permite repetir sin preguntar.
    routines: HashSet<(String, String)>,
    ttl: Duration,
}
pub struct Operations(Mutex<Records>);
impl Default for Operations {
    fn default() -> Self {
        Self(Mutex::new(Records {
            items: Vec::new(),
            owned: HashMap::new(),
            routines: HashSet::new(),
            ttl: TTL,
        }))
    }
}

/// Identidad del cliente que opera, tomada de su concesión vigente.
pub(super) struct Actor {
    pub id: String,
    pub name: String,
    pub revoked: Arc<AtomicBool>,
}

fn hash(project_id: &str, prepared: &Prepared) -> String {
    let content = json!({
        "project": project_id,
        "recipe": prepared.runtime.as_ref().map(|r| (&r.recipe,r.starts)),
        "domain": prepared.domain.as_ref().map(|d| (&d.input,&d.root,d.running,d.generation)),
    });
    format!("{:x}", Sha256::digest(content.to_string()))
}
fn kind(target: &crate::domains::DomainTarget) -> &'static str {
    use crate::domains::DomainTarget::*;
    match target {
        Php => "php",
        Static { .. } => "static",
        Proxy { .. } => "proxy",
    }
}
pub(super) fn agent_view(view: &OperationView) -> Value {
    json!({
        "planId": view.id,
        "operationId": view.operation_id,
        "action": view.action,
        "stops": view.stops,
        "status": view.status,
        "runtime": view.runtime.as_ref().map(|r| json!({"script":r.script,"port":r.port,"starts":r.starts})),
        "domain": view.domain.as_ref().map(|d| json!({"name":d.name,"port":d.port,"type":d.kind,"creates":d.creates})),
        "steps": view.steps,
        "url": view.url,
        "error": view.error,
    })
}

impl Operations {
    fn lock(&self) -> MutexGuard<'_, Records> {
        let mut records = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let ttl = records.ttl;
        for r in &mut records.items {
            if r.pending() && r.created.elapsed() >= ttl {
                r.view.status = "expired".into();
            }
        }
        records
    }
    /// Límite de pendientes por cliente y de registros totales.
    fn capacity(records: &mut Records, client_id: &str) -> Result<(), String> {
        if records
            .items
            .iter()
            .filter(|r| r.view.client_id == client_id && r.pending())
            .count()
            >= PENDING_PER_CLIENT
        {
            return Err("Revisa los 20 planes pendientes antes de preparar otro.".into());
        }
        Self::room(records)
    }
    fn room(records: &mut Records) -> Result<(), String> {
        if records.items.len() >= RECORDS {
            let finished = records
                .items
                .iter()
                .position(|r| !r.pending() && r.view.status != "running")
                .ok_or("La bandeja de planes está llena.")?;
            records.items.remove(finished);
        }
        Ok(())
    }
    pub(super) fn propose(
        &self,
        actor: &Actor,
        resource: &Resource,
        prepared: Prepared,
    ) -> Result<Value, String> {
        let mut records = self.lock();
        if actor.revoked.load(Ordering::Acquire) {
            return Err(DENIED.into());
        }
        Self::capacity(&mut records, &actor.id)?;
        let project_id = match &resource.selection {
            Selection::Project { project_id, .. } => project_id.clone(),
            _ => return Err(DENIED.into()),
        };
        let hash = hash(&project_id, &prepared);
        let creates = prepared.domain.as_ref().is_some_and(|d| d.creates);
        let routine = !creates && records.routines.contains(&(actor.id.clone(), hash.clone()));
        let view = OperationView {
            id: random_hex(16)?,
            operation_id: None,
            client_id: actor.id.clone(),
            agent: actor.name.clone(),
            project: resource.view.label.clone(),
            action: "apply".into(),
            status: if routine {
                "approved"
            } else {
                "awaitingApproval"
            }
            .into(),
            hash,
            runtime: prepared.runtime.as_ref().map(|r| RuntimeSummary {
                script: r.recipe.input.script.clone(),
                port: r.recipe.input.port,
                starts: r.starts,
                argv: r.recipe.argv.clone(),
                files: r.recipe.reviewed_files.clone(),
            }),
            domain: prepared.domain.as_ref().map(|d| DomainSummary {
                name: d.input.domain.clone(),
                port: d.input.port,
                kind: kind(&d.input.target).into(),
                folder: d.root.clone(),
                creates: d.creates,
            }),
            stops: Vec::new(),
            steps: Vec::new(),
            url: None,
            error: None,
            detail: None,
        };
        let result = agent_view(&view);
        records.items.push(Record {
            view,
            revoked: actor.revoked.clone(),
            resource: resource.clone(),
            prepared,
            stops: Vec::new(),
            stop_generation: None,
            created: Instant::now(),
        });
        Ok(result)
    }
    /// Solo la interfaz local llama a este método; no existe herramienta MCP equivalente.
    pub(super) fn approve(&self, id: &str, remember: bool) -> Result<String, String> {
        let mut records = self.lock();
        let record = records
            .items
            .iter_mut()
            .find(|r| r.view.id == id && r.view.status == "awaitingApproval")
            .ok_or("El plan ya no está pendiente de aprobación.")?;
        if remember
            && (record.view.action != "apply"
                || record.view.domain.as_ref().is_some_and(|d| d.creates))
        {
            return Err("Detener o crear un dominio se aprueba cada vez.".into());
        }
        record.view.status = "approved".into();
        let key = (record.view.client_id.clone(), record.view.hash.clone());
        let client_id = key.0.clone();
        if remember {
            records.routines.insert(key);
        }
        Ok(client_id)
    }
    pub(super) fn reject(&self, id: &str) -> Result<String, String> {
        let mut records = self.lock();
        let record = records
            .items
            .iter_mut()
            .find(|r| r.view.id == id && r.pending())
            .ok_or("El plan ya no está pendiente.")?;
        record.view.status = "rejected".into();
        Ok(record.view.client_id.clone())
    }
    /// Recurso de un plan propio, para revalidar su concesión antes de aplicarlo.
    pub(super) fn resource_of(&self, client_id: &str, plan_id: &str) -> Result<Resource, String> {
        self.lock()
            .items
            .iter()
            .find(|r| r.view.id == plan_id && r.view.client_id == client_id)
            .map(|r| r.resource.clone())
            .ok_or(DENIED.into())
    }
    /// Aplicar dos veces devuelve la misma operación.
    pub(super) fn apply(
        self: &Arc<Self>,
        client_id: &str,
        plan_id: &str,
        environment: Arc<dyn Environment>,
    ) -> Result<Value, String> {
        let mut records = self.lock();
        let index = records
            .items
            .iter()
            .position(|r| r.view.id == plan_id && r.view.client_id == client_id)
            .ok_or(DENIED)?;
        let record = &records.items[index];
        // Un plan sin aprobar, rechazado o caducado solo informa su estado.
        if record.view.operation_id.is_some()
            || matches!(
                record.view.status.as_str(),
                "awaitingApproval" | "rejected" | "expired"
            )
        {
            return Ok(agent_view(&record.view));
        }
        if record.view.status != "approved" || record.revoked.load(Ordering::Acquire) {
            return Err("El plan ya no se puede aplicar. Prepara uno nuevo.".into());
        }
        if records
            .items
            .iter()
            .any(|r| r.view.status == "running" && r.conflicts(record))
        {
            return Err("Hay otra operación en curso sobre estos recursos.".into());
        }
        // La petición termina al asignar el ID. El trabajo nativo sigue contando
        // contra los mismos límites que las solicitudes de M1.
        let active = records.items.iter().filter(|r| r.view.status == "running");
        if active.clone().count() >= 16
            || active.filter(|r| r.view.client_id == client_id).count() >= 4
        {
            return Err("Hay demasiadas operaciones en curso. Espera a que termine una.".into());
        }
        let job = Job {
            client: client_id.into(),
            operations: self.clone(),
            environment,
            id: record.view.id.clone(),
            project_id: record.project_id().into(),
            identity: record.resource.identity.clone(),
            revoked: record.revoked.clone(),
            created: record.created,
            ttl: records.ttl,
        };
        let prepared = record.prepared.clone();
        let stops = (record.view.action == "stop")
            .then(|| (record.stops.clone(), record.stop_generation.clone()));
        let record = &mut records.items[index];
        record.view.operation_id = Some(random_hex(16)?);
        record.view.status = "running".into();
        let result = agent_view(&record.view);
        drop(records);
        let op_id = job.id.clone();
        if std::thread::Builder::new()
            .spawn(move || match stops {
                Some(domains) => job.stop(domains),
                None => job.apply(prepared),
            })
            .is_err()
        {
            self.update(&op_id, |v| {
                v.status = "error".into();
                v.error = Some("No se pudo iniciar la operación.".into());
            });
            return Err("No se pudo iniciar la operación.".into());
        }
        Ok(result)
    }
    /// Prepara la detención del proyecto y de los dominios que este cliente inició
    /// para él. No detiene nada: se aprueba y aplica como cualquier otro plan.
    pub(super) fn propose_stop(
        &self,
        actor: &Actor,
        resource: &Resource,
        env: &dyn Environment,
    ) -> Result<Value, String> {
        let project_id = match &resource.selection {
            Selection::Project { project_id, .. } => project_id.clone(),
            _ => return Err(DENIED.into()),
        };
        let generation = env.runtime(&project_id).map_err(|_| DENIED)?.generation;
        let candidates: Vec<_> = self
            .lock()
            .owned
            .values()
            .filter(|(client, project, _)| client == &actor.id && project == &project_id)
            .map(|(_, _, s)| s.clone())
            .collect();
        let mut domains = Vec::new();
        for prior in candidates {
            if env
                .domain(&prior.input.domain)
                .map_err(|_| DENIED)?
                .is_some_and(|s| {
                    s.running
                        && s.generation == prior.generation
                        && same_site(&s.input, &prior.input)
                })
            {
                domains.push(prior);
            }
        }
        domains.sort_by(|a, b| a.input.domain.cmp(&b.input.domain));
        let names = domains.iter().map(|d| d.input.domain.clone()).collect();
        let hash = format!(
            "{:x}",
            Sha256::digest(json!(["stop", project_id, generation, domains]).to_string())
        );
        let mut records = self.lock();
        if actor.revoked.load(Ordering::Acquire) {
            return Err(DENIED.into());
        }
        // Repetir la petición no llena la bandeja.
        if let Some(same) = records.items.iter().find(|r| {
            r.view.client_id == actor.id
                && r.view.action == "stop"
                && r.project_id() == project_id
                && r.view.hash == hash
                && (r.pending() || r.view.status == "running")
        }) {
            return Ok(agent_view(&same.view));
        }
        Self::capacity(&mut records, &actor.id)?;
        let view = OperationView {
            id: random_hex(16)?,
            operation_id: None,
            client_id: actor.id.clone(),
            agent: actor.name.clone(),
            project: resource.view.label.clone(),
            action: "stop".into(),
            status: "awaitingApproval".into(),
            hash,
            runtime: None,
            domain: None,
            stops: names,
            steps: Vec::new(),
            url: None,
            error: None,
            detail: None,
        };
        let result = agent_view(&view);
        records.items.push(Record {
            view,
            revoked: actor.revoked.clone(),
            resource: resource.clone(),
            prepared: Prepared {
                runtime: None,
                domain: None,
            },
            stops: domains,
            stop_generation: generation,
            created: Instant::now(),
        });
        Ok(result)
    }
    pub(super) fn status(&self, client_id: &str, operation_id: &str) -> Result<Value, String> {
        self.lock()
            .items
            .iter()
            .find(|r| {
                r.view.client_id == client_id
                    && r.view.operation_id.as_deref() == Some(operation_id)
            })
            .map(|r| agent_view(&r.view))
            .ok_or(DENIED.into())
    }
    pub(super) fn views(&self) -> Vec<OperationView> {
        self.lock().items.iter().map(|r| r.view.clone()).collect()
    }
    /// Quita planes sin aplicar; lo ya ejecutado sigue visible para el usuario.
    pub(super) fn forget_client(&self, client_id: &str) {
        let mut records = self.lock();
        records.items.retain(|r| {
            r.view.client_id != client_id
                || r.view.operation_id.is_some()
                || r.view.status == "rejected"
        });
        records.owned.retain(|_, (id, _, _)| id != client_id);
        records.routines.retain(|(id, _)| id != client_id);
    }
    pub(super) fn clear(&self) {
        let mut records = self.lock();
        records.items.retain(|r| r.view.status == "running");
        records.routines.clear();
        records.owned.clear();
    }
    #[cfg(all(test, unix))]
    pub(super) fn set_ttl(&self, ttl: Duration) {
        self.lock().ttl = ttl;
    }
    fn update(&self, id: &str, change: impl FnOnce(&mut OperationView)) {
        if let Some(r) = self.lock().items.iter_mut().find(|r| r.view.id == id) {
            change(&mut r.view);
        }
    }
}

enum Halt {
    Revoked,
    Failed {
        message: &'static str,
        detail: String,
    },
}
fn failed(message: &'static str) -> impl FnOnce(String) -> Halt {
    move |detail| Halt::Failed { message, detail }
}
fn changed() -> Halt {
    Halt::Failed {
        message: CHANGED,
        detail: String::new(),
    }
}
fn same_site(a: &DomainInput, b: &DomainInput) -> bool {
    a.domain == b.domain
        && a.port == b.port
        && a.provider_id == b.provider_id
        && a.project_path == b.project_path
        && a.target == b.target
}

#[derive(Default)]
struct Applied {
    steps: Vec<&'static str>,
    runtime: Option<String>,
    domain: Option<u64>,
}
struct Job {
    client: String,
    operations: Arc<Operations>,
    environment: Arc<dyn Environment>,
    id: String,
    project_id: String,
    identity: String,
    revoked: Arc<AtomicBool>,
    created: Instant,
    ttl: Duration,
}
impl Job {
    /// Punto seguro: permiso, caducidad e identidad del proyecto antes de cada cambio.
    fn check(&self) -> Result<(), Halt> {
        if self.revoked.load(Ordering::Acquire) {
            return Err(Halt::Revoked);
        }
        if self.created.elapsed() >= self.ttl {
            return Err(changed());
        }
        match self.environment.identity(&self.project_id) {
            Ok(identity) if identity == self.identity => Ok(()),
            _ => Err(changed()),
        }
    }
    fn record(&self, done: &mut Vec<&'static str>, step: &'static str) {
        done.push(step);
        self.operations
            .update(&self.id, |view| view.steps.push(step.into()));
    }
    fn permit(&self) -> Result<(), String> {
        self.check().map_err(|_| CHANGED.into())
    }
    fn revoked(&self) -> bool {
        self.revoked.load(Ordering::Acquire)
    }
    fn interrupted(&self) {
        self.finish(
            "revoked",
            None,
            Some("Permiso revocado. Revisa en Kubo lo que ya se había aplicado."),
            None,
        )
    }
    fn apply(self, prepared: Prepared) {
        let mut done = Applied::default();
        let result = self.run(&prepared, &mut done);
        if self.revoked() {
            return self.interrupted();
        }
        match result {
            Ok(url) => self.finish("complete", url, None, None),
            Err(Halt::Revoked) => self.interrupted(),
            Err(Halt::Failed { message, detail }) => {
                let incomplete = self.compensate(prepared.domain.as_ref(), &mut done);
                if self.revoked() {
                    return self.interrupted();
                }
                self.finish(
                    "error",
                    None,
                    Some(if incomplete {
                        "Falló y quedaron cambios sin revertir. Revisa Kubo."
                    } else {
                        message
                    }),
                    Some(detail),
                )
            }
        }
    }
    fn run(&self, prepared: &Prepared, done: &mut Applied) -> Result<Option<String>, Halt> {
        let env = &self.environment;
        let mut url = None;
        if let Some(step) = &prepared.runtime {
            const FAILED: &str = "No se pudo iniciar el proyecto. Revisa Kubo.";
            self.check()?;
            let now = env.runtime(&self.project_id).map_err(failed(FAILED))?;
            if step.starts {
                if !matches!(now.state.as_str(), "stopped" | "error") {
                    return Err(changed());
                }
                done.runtime = Some(
                    env.start_runtime(&self.project_id, &step.recipe, &|| self.permit())
                        .map_err(failed(FAILED))?,
                );
                self.record(&mut done.steps, "runtimeStarted");
            } else {
                if now.state != "ready"
                    || now.generation != step.generation
                    || now.revision.as_ref() != Some(&step.recipe.revision)
                {
                    return Err(changed());
                }
                done.runtime = step.generation.clone();
                env.verify_recipe(&step.recipe, done.runtime.as_deref().ok_or_else(changed)?)
                    .map_err(failed(CHANGED))?;
                self.record(&mut done.steps, "runtimeReused");
            }
            url = self.wait_ready(done.runtime.as_deref().ok_or_else(changed)?)?;
        }
        let generation = done.runtime.clone();
        let permit = || {
            if let Some(runtime) = &prepared.runtime {
                env.verify_recipe(&runtime.recipe, generation.as_deref().ok_or(CHANGED)?)?;
            }
            self.permit()
        };
        if let Some(step) = &prepared.domain {
            const FAILED: &str = "No se pudo publicar el dominio. Revisa Kubo.";
            let name = &step.input.domain;
            self.check()?;
            let existing = env.domain(name).map_err(failed(FAILED))?;
            let mut epoch = match existing {
                None if step.creates => {
                    let epoch = env.create_domain(step, &permit).map_err(failed(FAILED))?;
                    done.domain = Some(epoch);
                    self.record(&mut done.steps, "domainCreated");
                    epoch
                }
                Some(site)
                    if !step.creates
                        && same_site(&site.input, &step.input)
                        && Some(site.generation) == step.generation
                        && site.running == step.running =>
                {
                    site.generation
                }
                _ => return Err(changed()),
            };
            self.check()?;
            if step.running {
                self.record(&mut done.steps, "domainReused");
            } else {
                epoch = env
                    .start_domain(name, epoch, &permit)
                    .map_err(failed(FAILED))?;
                done.domain = Some(epoch);
                self.record(&mut done.steps, "domainStarted");
                let mut records = self.operations.lock();
                if !self.revoked() {
                    records.owned.insert(
                        name.clone(),
                        (
                            self.client.clone(),
                            self.project_id.clone(),
                            Site {
                                input: step.input.clone(),
                                generation: epoch,
                                running: true,
                                url: String::new(),
                            },
                        ),
                    );
                }
            }
            let site = env
                .domain(name)
                .map_err(failed(FAILED))?
                .ok_or_else(changed)?;
            if !site.running || site.generation != epoch || !same_site(&site.input, &step.input) {
                return Err(changed());
            }
            url = Some(site.url);
        }
        permit().map_err(failed(CHANGED))?;
        Ok(url)
    }
    fn wait_ready(&self, generation: &str) -> Result<Option<String>, Halt> {
        const FAILED: &str = "El proyecto no llegó a estar disponible. Revisa Kubo.";
        let until = Instant::now() + START_WAIT;
        loop {
            self.check()?;
            let now = self
                .environment
                .runtime(&self.project_id)
                .map_err(failed(FAILED))?;
            if now.generation.as_deref() != Some(generation) {
                return Err(changed());
            }
            match now.state.as_str() {
                "ready" => return Ok(now.url),
                "starting" if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(100))
                }
                state => return Err(failed(FAILED)(format!("Estado del proyecto: {state}."))),
            }
        }
    }
    fn compensate(&self, domain: Option<&DomainStep>, done: &mut Applied) -> bool {
        let env = &self.environment;
        let mut incomplete = false;
        // La caducidad corta la ejecución. Solo la revocación o el cambio de
        // identidad impiden también deshacer cambios propios ya aplicados.
        let permit = || {
            if self.revoked() || env.identity(&self.project_id)? != self.identity {
                Err(CHANGED.into())
            } else {
                Ok(())
            }
        };
        let mut site = domain.zip(done.domain);
        for step in done.steps.clone().into_iter().rev() {
            if permit().is_err() {
                return true;
            }
            let (result, undone) = match (step, site) {
                ("domainStarted", Some((d, g))) => (
                    env.stop_domain(&d.input.domain, g, &permit),
                    "domainStopped",
                ),
                ("domainCreated", Some((d, g))) => (
                    env.remove_domain(&d.input.domain, g, &permit),
                    "domainRemoved",
                ),
                ("runtimeStarted", _) => (
                    env.stop_runtime(
                        &self.project_id,
                        done.runtime.as_deref().expect("inicio registrado"),
                        &permit,
                    ),
                    "runtimeStopped",
                ),
                _ => continue,
            };
            if result.is_ok() {
                self.record(&mut done.steps, undone)
            } else {
                if step == "domainStarted" {
                    site = None;
                }
                incomplete = true;
                self.record(&mut done.steps, "compensationFailed")
            }
        }
        incomplete
    }
    fn stop(self, (domains, generation): (Vec<Site>, Option<String>)) {
        let mut done = Vec::new();
        let result = (|| {
            const FAILED: &str =
                "No se pudo detener. Puede haber otro dominio usando el proyecto; revisa Kubo.";
            let env = &self.environment;
            let permit = || {
                if env.runtime(&self.project_id)?.generation != generation {
                    return Err(CHANGED.into());
                }
                self.permit()
            };
            permit().map_err(failed(CHANGED))?;
            for site in domains {
                self.check()?;
                env.stop_domain(&site.input.domain, site.generation, &permit)
                    .map_err(failed(FAILED))?;
                self.record(&mut done, "domainStopped");
            }
            self.check()?;
            if let Some(g) = &generation {
                env.stop_runtime(&self.project_id, g, &|| self.permit())
                    .map_err(failed(FAILED))?;
                self.record(&mut done, "runtimeStopped");
            }
            Ok(())
        })();
        if self.revoked() {
            return self.interrupted();
        }
        match result {
            Ok(()) => self.finish("complete", None, None, None),
            Err(Halt::Revoked) => self.interrupted(),
            Err(Halt::Failed { message, detail }) => {
                self.finish("error", None, Some(message), Some(detail))
            }
        }
    }
    fn finish(
        &self,
        status: &str,
        url: Option<String>,
        error: Option<&str>,
        detail: Option<String>,
    ) {
        self.operations.update(&self.id, |view| {
            view.status = status.into();
            view.url = url;
            view.error = error.map(str::to_owned);
            view.detail = detail.filter(|d| !d.is_empty());
        });
    }
}
