use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{future::Future, pin::Pin};
pub type BackendFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;
pub trait Backend: Send + Sync {
    fn resolve<'a>(&'a self, selection: &'a Selection) -> BackendFuture<'a, Binding>;
    fn read<'a>(
        &'a self,
        resource: &'a Resource,
        allowed: &'a [Resource],
    ) -> BackendFuture<'a, Value>;
    fn environment(&self) -> BackendFuture<'_, Value>;
    /// Operaciones de entorno (M2). Sin implementación, las herramientas se rechazan.
    fn operations(&self) -> Option<std::sync::Arc<dyn super::operations::Environment>> {
        None
    }
}
pub trait SecretStore: Send + Sync {
    fn set(&self, id: &str, token: &str) -> Result<(), String>;
    fn get(&self, id: &str) -> Result<String, String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Selection {
    Connection {
        #[serde(rename = "connectionId")]
        connection_id: String,
    },
    Table {
        #[serde(rename = "connectionId")]
        connection_id: String,
        schema: String,
        table: String,
    },
    Domain {
        domain: String,
    },
    /// Compartir no permite operar: `operate` se concede aparte.
    Project {
        #[serde(rename = "projectId")]
        project_id: String,
        #[serde(default)]
        operate: bool,
    },
}
impl Selection {
    pub fn connection_id(&self) -> Option<&str> {
        match self {
            Self::Connection { connection_id } | Self::Table { connection_id, .. } => {
                Some(connection_id)
            }
            _ => None,
        }
    }
}
#[derive(Clone)]
pub struct Binding {
    pub identity: String,
    pub label: String,
    pub kind: String,
}
#[derive(Clone)]
pub struct Resource {
    pub view: ResourceView,
    pub selection: Selection,
    pub identity: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceView {
    pub id: String,
    pub label: String,
    pub kind: String,
    /// Solo en proyectos: puede proponer cambios (que aún se aprueban en Kubo).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub operate: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantInput {
    pub name: String,
    pub environment: bool,
    pub proposals: bool,
    pub selections: Vec<Selection>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientView {
    pub id: String,
    pub name: String,
    pub environment: bool,
    pub proposals: bool,
    pub resources: Vec<ResourceView>,
    pub last_seen: Option<u64>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalView {
    pub id: String,
    pub client_id: String,
    pub agent: String,
    pub connection_id: String,
    pub destination: String,
    pub title: String,
    pub sql: String,
    pub status: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub at: u64,
    pub client_id: String,
    pub tool: String,
    pub succeeded: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub enabled: bool,
    pub clients: Vec<ClientView>,
    pub proposals: Vec<ProposalView>,
    pub activity: Vec<Activity>,
    pub operations: Vec<super::OperationView>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    pub selection: Selection,
    pub label: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceArg {
    pub resource_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposalArg {
    pub resource_id: String,
    pub title: String,
    pub sql: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposalId {
    pub proposal_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}
/// Lo que un agente puede pedir. No admite rutas, comandos ni confirmaciones.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnvironmentRequest {
    pub resource_id: String,
    #[serde(default)]
    pub runtime: Option<RuntimeRequest>,
    #[serde(default)]
    pub domain: Option<DomainRequest>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeRequest {
    pub script: String,
    #[serde(default)]
    pub provider_id: Option<String>,
    pub port: u16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainRequest {
    pub name: String,
    pub port: u16,
    #[serde(rename = "type")]
    pub kind: SiteType,
    #[serde(default)]
    pub spa: bool,
    #[serde(default)]
    pub folder: Option<StaticFolder>,
}
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SiteType {
    Php,
    Static,
    Proxy,
}
/// Carpetas compiladas admitidas dentro del proyecto registrado.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StaticFolder {
    Dist,
    Build,
    Root,
}
impl EnvironmentRequest {
    pub fn validate(&mut self) -> Result<(), String> {
        let invalid = || {
            "Plan inválido: indica un script, o un dominio php/static sin script, o un proxy con script."
                .to_owned()
        };
        if self
            .runtime
            .as_ref()
            .is_some_and(|r| r.port < 1024 || r.script.is_empty() || r.script.len() > 80)
        {
            return Err(invalid());
        }
        match &mut self.domain {
            None if self.runtime.is_some() => Ok(()),
            None => Err(invalid()),
            Some(d) => {
                d.name = crate::domains::validate_domain(&d.name)?;
                if d.port < 1024
                    || (d.kind == SiteType::Proxy) != self.runtime.is_some()
                    || (d.kind != SiteType::Static && (d.spa || d.folder.is_some()))
                {
                    return Err(invalid());
                }
                Ok(())
            }
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanId {
    pub plan_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperationId {
    pub operation_id: String,
}
