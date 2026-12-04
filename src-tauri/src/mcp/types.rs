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
