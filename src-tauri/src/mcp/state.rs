use super::operations::{Actor, Environment, Operations};
use super::*;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
const DENIED: &str = "Acceso MCP no autorizado o recurso caducado. Revisa los permisos en Kubo.";
pub fn random_hex(bytes: usize) -> Result<String, String> {
    let mut data = vec![0; bytes];
    getrandom::fill(&mut data).map_err(|_| "No se pudo crear una credencial segura.".to_owned())?;
    Ok(data.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
struct Client {
    view: ClientView,
    token: String,
    resources: Vec<Resource>,
    revoked: Arc<AtomicBool>,
    calls: Semaphore,
}
struct Proposal {
    view: ProposalView,
    created: Instant,
    resource: Resource,
}
#[derive(Default)]
struct Inner {
    generation: u64,
    enabled: bool,
    clients: HashMap<String, Arc<Client>>,
    proposals: Vec<Proposal>,
    activity: VecDeque<Activity>,
    seen: HashMap<String, u64>,
}
pub struct State {
    inner: Mutex<Inner>,
    store: Arc<dyn SecretStore>,
    global: Semaphore,
    operations: Arc<Operations>,
    probes: Arc<Semaphore>,
}
impl State {
    pub fn new(store: Arc<dyn SecretStore>) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            store,
            global: Semaphore::new(16),
            operations: Arc::default(),
            probes: Arc::new(Semaphore::new(2)),
        }
    }
    /// Al cerrar Kubo, las operaciones en curso paran en su siguiente punto seguro.
    pub fn halt(&self) {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for client in inner.clients.values() {
            client.revoked.store(true, Ordering::Release);
        }
    }
    /// Aprobación local de un plan de entorno. No está expuesta a los agentes.
    pub fn approve_plan(&self, id: &str, remember: bool) -> Result<(), String> {
        let client = self.operations.approve(id, remember)?;
        self.decided(client, "plan_approved");
        Ok(())
    }
    /// Rechazo local: el plan no podrá aplicarse.
    pub fn reject_plan(&self, id: &str) -> Result<(), String> {
        let client = self.operations.reject(id)?;
        self.decided(client, "plan_rejected");
        Ok(())
    }
    fn decided(&self, client_id: String, decision: &str) {
        let mut i = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if i.activity.len() == 200 {
            i.activity.pop_front();
        }
        i.activity.push_back(Activity {
            at: now(),
            client_id,
            tool: decision.into(),
            succeeded: true,
        });
    }
    #[cfg(all(test, unix))]
    pub(super) fn set_plan_ttl(&self, ttl: std::time::Duration) {
        self.operations.set_ttl(ttl);
    }
    pub async fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let ids = {
            let mut i = self.inner.lock().unwrap();
            if i.enabled != enabled || !enabled {
                i.generation = i.generation.wrapping_add(1);
            }
            i.enabled = enabled;
            if enabled {
                return Ok(());
            }
            for c in i.clients.values() {
                c.revoked.store(true, Ordering::Release);
            }
            let ids = i.clients.keys().cloned().collect::<Vec<_>>();
            i.clients.clear();
            i.proposals.clear();
            i.seen.clear();
            i.activity.clear();
            self.operations.clear();
            ids
        };
        let mut failed = false;
        for id in ids {
            let store = self.store.clone();
            if !matches!(
                tokio::task::spawn_blocking(move || store.delete(&id)).await,
                Ok(Ok(()))
            ) {
                failed = true;
            }
        }
        if failed {
            Err("Se desactivó MCP; no se pudo borrar alguna credencial obsoleta del llavero. Ya no autoriza acceso.".into())
        } else {
            Ok(())
        }
    }
    pub async fn create(
        &self,
        input: GrantInput,
        backend: &dyn Backend,
    ) -> Result<ClientView, String> {
        if input.name.trim().is_empty()
            || input.name.chars().count() > 120
            || input.selections.len() > 128
            || (!input.environment && input.selections.is_empty())
        {
            return Err(
                "Escribe un nombre y selecciona diagnóstico o recursos (máximo 128).".into(),
            );
        }
        let generation = {
            let i = self.inner.lock().unwrap();
            if !i.enabled {
                return Err(DENIED.into());
            }
            i.generation
        };
        let mut resources = Vec::new();
        for selection in input.selections {
            if resources.iter().any(|r: &Resource| {
                r.selection == selection
                    || matches!(
                        (&r.selection, &selection),
                        (
                            Selection::Project { project_id: a, .. },
                            Selection::Project { project_id: b, .. },
                        ) if a == b
                    )
            }) {
                return Err("El recurso está repetido.".into());
            }
            let binding = tokio::time::timeout(
                std::time::Duration::from_secs(10),
                backend.resolve(&selection),
            )
            .await
            .map_err(|_| "La selección tardó demasiado.".to_owned())??;
            resources.push(Resource {
                view: ResourceView {
                    id: random_hex(16)?,
                    label: binding.label,
                    kind: binding.kind,
                    operate: matches!(selection, Selection::Project { operate: true, .. }),
                },
                selection,
                identity: binding.identity,
            });
        }
        let id = random_hex(16)?;
        let token = random_hex(32)?;
        let store = self.store.clone();
        let saved_id = id.clone();
        let saved_token = token.clone();
        tokio::task::spawn_blocking(move || store.set(&saved_id, &saved_token))
            .await
            .map_err(|_| "El llavero no respondió.".to_owned())??;
        let view = ClientView {
            id: id.clone(),
            name: input.name.trim().into(),
            environment: input.environment,
            proposals: input.proposals,
            resources: resources.iter().map(|r| r.view.clone()).collect(),
            last_seen: None,
        };
        let accepted = {
            let mut i = self.inner.lock().unwrap();
            if i.enabled && i.generation == generation && i.clients.len() < 32 {
                i.clients.insert(
                    id.clone(),
                    Arc::new(Client {
                        view: view.clone(),
                        token,
                        resources,
                        revoked: Arc::default(),
                        calls: Semaphore::new(4),
                    }),
                );
                true
            } else {
                false
            }
        };
        if !accepted {
            let store = self.store.clone();
            let _ = tokio::task::spawn_blocking(move || store.delete(&id)).await;
            return Err(
                "MCP está desactivado o tiene 32 clientes. Revoca alguno y vuelve a intentar."
                    .into(),
            );
        }
        Ok(view)
    }
    pub async fn revoke(&self, id: &str) -> Result<(), String> {
        let old = {
            let mut i = self.inner.lock().unwrap();
            i.proposals.retain(|p| p.view.client_id != id);
            i.seen.remove(id);
            i.clients.remove(id)
        };
        if let Some(c) = old {
            c.revoked.store(true, Ordering::Release);
        }
        self.operations.forget_client(id);
        let store = self.store.clone();
        let id = id.to_owned();
        tokio::task::spawn_blocking(move || store.delete(&id))
            .await
            .map_err(|_| "El llavero no respondió; el acceso ya fue revocado.".to_owned())?
    }
    fn authorize(&self, id: &str, token: &str) -> Result<Arc<Client>, String> {
        let i = self.inner.lock().unwrap();
        let c = i.clients.get(id).filter(|_| i.enabled).ok_or(DENIED)?;
        if token.len() != 64
            || !bool::from(token.as_bytes().ct_eq(c.token.as_bytes()))
            || c.revoked.load(Ordering::Acquire)
        {
            return Err(DENIED.into());
        }
        Ok(c.clone())
    }
    fn active(&self, c: &Arc<Client>) -> Result<(), String> {
        let i = self.inner.lock().unwrap();
        if !i.enabled
            || c.revoked.load(Ordering::Acquire)
            || !i.clients.get(&c.view.id).is_some_and(|v| Arc::ptr_eq(c, v))
        {
            Err(DENIED.into())
        } else {
            Ok(())
        }
    }
    fn resource<'a>(c: &'a Client, id: &str) -> Result<&'a Resource, String> {
        c.resources
            .iter()
            .find(|r| r.view.id == id)
            .ok_or(DENIED.into())
    }
    async fn validate_resource(resource: &Resource, backend: &dyn Backend) -> Result<(), String> {
        let current = backend.resolve(&resource.selection).await?;
        if current.identity != resource.identity {
            return Err(DENIED.into());
        }
        Ok(())
    }
    fn expire(i: &mut Inner) {
        for p in &mut i.proposals {
            if p.view.status == "pending" && p.created.elapsed().as_secs() >= 1800 {
                p.view.status = "expired".into();
                p.view.sql.clear();
            }
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut i = self.inner.lock().unwrap();
        Self::expire(&mut i);
        let mut clients = i
            .clients
            .values()
            .map(|c| {
                let mut v = c.view.clone();
                v.last_seen = i.seen.get(&v.id).copied();
                v
            })
            .collect::<Vec<_>>();
        clients.sort_by(|a, b| a.name.cmp(&b.name));
        Snapshot {
            enabled: i.enabled,
            clients,
            proposals: i.proposals.iter().map(|p| p.view.clone()).collect(),
            activity: i.activity.iter().cloned().collect(),
            operations: self.operations.views(),
        }
    }
    pub async fn proposal(
        &self,
        id: &str,
        open: bool,
        backend: &dyn Backend,
    ) -> Result<ProposalView, String> {
        let (view, resource) = {
            let mut i = self.inner.lock().unwrap();
            Self::expire(&mut i);
            let p = i
                .proposals
                .iter()
                .find(|p| p.view.id == id && p.view.status == "pending")
                .ok_or(DENIED)?;
            (p.view.clone(), p.resource.clone())
        };
        if open {
            Self::validate_resource(&resource, backend).await?;
        }
        let mut i = self.inner.lock().unwrap();
        Self::expire(&mut i);
        let p = i
            .proposals
            .iter_mut()
            .find(|p| p.view.id == id && p.view.status == "pending")
            .ok_or(DENIED)?;
        p.view.status = if open { "opened" } else { "discarded" }.into();
        let mut result = view;
        result.status = p.view.status.clone();
        p.view.sql.clear();
        Ok(result)
    }
    pub async fn call(
        &self,
        id: &str,
        token: &str,
        tool: &str,
        args: Value,
        backend: &dyn Backend,
    ) -> Result<Value, String> {
        if serde_json::to_vec(&args).map_err(|_| DENIED)?.len() > 65536 {
            return Err("La petición supera 64 KiB.".into());
        }
        let c = self.authorize(id, token)?;
        let _global = self
            .global
            .try_acquire()
            .map_err(|_| "MCP está ocupado. Vuelve a intentar.".to_owned())?;
        let _client = c
            .calls
            .try_acquire()
            .map_err(|_| "El agente tiene cuatro solicitudes activas.".to_owned())?;
        let result = tokio::time::timeout(
            // Inspeccionar y planificar sondean Node en el equipo.
            std::time::Duration::from_secs(
                if matches!(
                    tool,
                    "kubo_environment" | "kubo_project_inspect" | "kubo_plan_environment"
                ) {
                    15
                } else {
                    10
                },
            ),
            self.dispatch(&c, tool, args, backend),
        )
        .await
        .map_err(|_| {
            "La solicitud MCP alcanzó su tiempo máximo; no se entregaron datos.".to_owned()
        })
        .and_then(|r| r);
        self.active(&c)?;
        let mut i = self.inner.lock().unwrap();
        if c.revoked.load(Ordering::Acquire) || !i.clients.contains_key(id) {
            return Err(DENIED.into());
        }
        if i.activity.len() == 200 {
            i.activity.pop_front();
        }
        i.seen.insert(id.into(), now());
        i.activity.push_back(Activity {
            at: now(),
            client_id: id.into(),
            tool: if TOOLS.contains(&tool) {
                tool.into()
            } else {
                "unknown".into()
            },
            succeeded: result.is_ok(),
        });
        drop(i);
        let value = result?;
        if serde_json::to_vec(&value).map_err(|_| DENIED)?.len() > 262144 {
            return Err("La respuesta supera 256 KiB. Selecciona menos objetos.".into());
        }
        Ok(value)
    }
    async fn dispatch(
        &self,
        c: &Arc<Client>,
        tool: &str,
        args: Value,
        backend: &dyn Backend,
    ) -> Result<Value, String> {
        let bad = |_| "Argumentos MCP inválidos o campos no permitidos.".to_owned();
        match tool {
            "kubo_status" => {
                let _: Empty = serde_json::from_value(args).map_err(bad)?;
                Ok(
                    json!({"version":env!("CARGO_PKG_VERSION"),"available":true,"schemaEngine":"postgres","writes":false,"environmentOperations":backend.operations().is_some()}),
                )
            }
            "kubo_resources" => {
                let _: Empty = serde_json::from_value(args).map_err(bad)?;
                let mut views = Vec::new();
                for r in &c.resources {
                    Self::validate_resource(r, backend).await?;
                    views.push(r.view.clone());
                }
                Ok(json!({"resources":views}))
            }
            "kubo_environment" => {
                let _: Empty = serde_json::from_value(args).map_err(bad)?;
                if !c.view.environment {
                    return Err(DENIED.into());
                }
                backend.environment().await
            }
            "kubo_schema" | "kubo_domain_status" => {
                let a: ResourceArg = serde_json::from_value(args).map_err(bad)?;
                let r = Self::resource(c, &a.resource_id)?;
                if r.view.kind
                    != if tool == "kubo_schema" {
                        "table"
                    } else {
                        "domain"
                    }
                {
                    return Err(DENIED.into());
                }
                Self::validate_resource(r, backend).await?;
                let value = backend.read(r, &c.resources).await?;
                Self::validate_resource(r, backend).await?;
                Ok(value)
            }
            "kubo_propose_sql" => {
                let a: ProposalArg = serde_json::from_value(args).map_err(bad)?;
                let r = Self::resource(c, &a.resource_id)?;
                if !c.view.proposals || r.selection.connection_id().is_none() {
                    return Err(DENIED.into());
                }
                if a.title.trim().is_empty()
                    || a.title.chars().count() > 120
                    || a.sql.trim().is_empty()
                    || a.sql.len() > 32768
                {
                    return Err("Título de 1–120 caracteres y SQL de 1–32 KiB.".into());
                }
                Self::validate_resource(r, backend).await?;
                self.active(c)?;
                let mut i = self.inner.lock().unwrap();
                Self::expire(&mut i);
                if c.revoked.load(Ordering::Acquire) || !i.clients.contains_key(&c.view.id) {
                    return Err(DENIED.into());
                }
                if i.proposals
                    .iter()
                    .filter(|p| p.view.client_id == c.view.id && p.view.status == "pending")
                    .count()
                    >= 20
                {
                    return Err("Revisa las 20 propuestas pendientes antes de enviar otra.".into());
                }
                if i.proposals.len() >= 200 {
                    if let Some(n) = i.proposals.iter().position(|p| p.view.status != "pending") {
                        i.proposals.remove(n);
                    } else {
                        return Err("La bandeja de propuestas está llena.".into());
                    }
                }
                let id = random_hex(16)?;
                i.proposals.push(Proposal {
                    view: ProposalView {
                        id: id.clone(),
                        client_id: c.view.id.clone(),
                        agent: c.view.name.clone(),
                        connection_id: r.selection.connection_id().unwrap().into(),
                        destination: r.view.label.clone(),
                        title: a.title,
                        sql: a.sql,
                        status: "pending".into(),
                    },
                    created: Instant::now(),
                    resource: r.clone(),
                });
                Ok(json!({"id":id,"status":"pending"}))
            }
            "kubo_proposal_status" => {
                let a: ProposalId = serde_json::from_value(args).map_err(bad)?;
                let mut i = self.inner.lock().unwrap();
                Self::expire(&mut i);
                let p = i
                    .proposals
                    .iter()
                    .find(|p| p.view.id == a.proposal_id && p.view.client_id == c.view.id)
                    .ok_or(DENIED)?;
                Ok(json!({"id":p.view.id,"status":p.view.status}))
            }
            "kubo_project_inspect" => {
                let a: ResourceArg = serde_json::from_value(args).map_err(bad)?;
                let (_, environment, project_id) =
                    self.project(c, &a.resource_id, false, backend).await?;
                self.probe(move || environment.inspect(&project_id)).await
            }
            "kubo_plan_environment" => {
                let mut a: EnvironmentRequest = serde_json::from_value(args).map_err(bad)?;
                a.validate()?;
                let (r, environment, project_id) =
                    self.project(c, &a.resource_id, true, backend).await?;
                let prepared = self
                    .probe(move || environment.prepare(&project_id, &a))
                    .await?;
                Self::validate_resource(&r, backend).await?;
                self.active(c)?;
                self.operations.propose(&actor(c), &r, prepared)
            }
            "kubo_apply_plan" => {
                let a: PlanId = serde_json::from_value(args).map_err(bad)?;
                let resource = self.operations.resource_of(&c.view.id, &a.plan_id)?;
                let (_, environment, _) = self.project(c, &resource.view.id, true, backend).await?;
                self.active(c)?;
                self.operations.apply(&c.view.id, &a.plan_id, environment)
            }
            "kubo_project_stop" => {
                let a: ResourceArg = serde_json::from_value(args).map_err(bad)?;
                let (r, env, _) = self.project(c, &a.resource_id, true, backend).await?;
                self.active(c)?;
                let operations = self.operations.clone();
                let actor = actor(c);
                self.probe(move || operations.propose_stop(&actor, &r, env.as_ref()))
                    .await
            }
            "kubo_operation_status" => {
                let a: OperationId = serde_json::from_value(args).map_err(bad)?;
                self.operations.status(&c.view.id, &a.operation_id)
            }
            _ => Err("Herramienta MCP desconocida.".into()),
        }
    }
    /// El permiso es del trabajo nativo, no de la petición: cancelarla no permite
    /// acumular sondeos (misma regla que el diagnóstico).
    async fn probe<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let permit = self
            .probes
            .clone()
            .try_acquire_owned()
            .map_err(|_| "Hay otras inspecciones en curso. Espera y vuelve a intentar.")?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work()
        })
        .await
        .map_err(|_| "No se pudo completar la operación.".to_owned())?
    }
    /// Concesión de proyecto vigente; `operate` exige el permiso separado.
    async fn project(
        &self,
        c: &Arc<Client>,
        resource_id: &str,
        operate: bool,
        backend: &dyn Backend,
    ) -> Result<(Resource, Arc<dyn Environment>, String), String> {
        let r = Self::resource(c, resource_id)?;
        let Selection::Project {
            project_id,
            operate: allowed,
        } = &r.selection
        else {
            return Err(DENIED.into());
        };
        if operate && !allowed {
            return Err(DENIED.into());
        }
        Self::validate_resource(r, backend).await?;
        let environment = backend
            .operations()
            .ok_or("Las operaciones de entorno no están disponibles.")?;
        Ok((r.clone(), environment, project_id.clone()))
    }
}
fn actor(c: &Client) -> Actor {
    Actor {
        id: c.view.id.clone(),
        name: c.view.name.clone(),
        revoked: c.revoked.clone(),
    }
}
pub const TOOLS: [&str; 12] = [
    "kubo_status",
    "kubo_environment",
    "kubo_resources",
    "kubo_schema",
    "kubo_domain_status",
    "kubo_propose_sql",
    "kubo_proposal_status",
    "kubo_project_inspect",
    "kubo_plan_environment",
    "kubo_apply_plan",
    "kubo_operation_status",
    "kubo_project_stop",
];
#[cfg(test)]
mod expiry_tests {
    use super::*;
    #[test]
    fn expiry_clears_sql() {
        let mut i = Inner::default();
        i.proposals.push(Proposal {
            view: ProposalView {
                id: "p".into(),
                client_id: "c".into(),
                agent: "a".into(),
                connection_id: "db".into(),
                destination: "Test / db".into(),
                title: "title".into(),
                sql: "sensitive".into(),
                status: "pending".into(),
            },
            created: Instant::now() - std::time::Duration::from_secs(1801),
            resource: Resource {
                view: ResourceView {
                    id: "r".into(),
                    label: "selected".into(),
                    kind: "connection".into(),
                    operate: false,
                },
                selection: Selection::Connection {
                    connection_id: "db".into(),
                },
                identity: "generation".into(),
            },
        });
        State::expire(&mut i);
        assert_eq!(i.proposals[0].view.status, "expired");
        assert!(i.proposals[0].view.sql.is_empty());
    }
}
