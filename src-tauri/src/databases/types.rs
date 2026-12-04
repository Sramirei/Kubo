use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub password: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub version: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TableRef {
    pub schema: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub schema: String,
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub default_value: Option<String>,
    pub primary_key: bool,
    pub generated: bool,
    pub type_sql: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct RowIdentity {
    pub tableoid: String,
    pub ctid: String,
    pub xmin: String,
}

#[derive(Serialize)]
pub struct Cell {
    pub value: Option<String>,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct DataRow {
    pub cells: Vec<Cell>,
    pub identity: Option<RowIdentity>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataPage {
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<DataRow>,
    pub offset: u32,
    pub has_more: bool,
    pub editable: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadInput {
    pub connection_id: String,
    pub table: TableRef,
    pub offset: u32,
    pub sort: Option<String>,
    pub descending: bool,
    pub filter: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MutationAction {
    Insert,
    Update,
    Delete,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationInput {
    pub connection_id: String,
    pub table: TableRef,
    pub action: MutationAction,
    pub values: BTreeMap<String, Option<String>>,
    pub identity: Option<RowIdentity>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryInput {
    pub connection_id: String,
    pub operation_id: String,
    pub sql: String,
    pub timeout_seconds: u32,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub affected_rows: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryOutcome {
    pub results: Vec<QueryResult>,
    pub error: Option<String>,
    pub warning: Option<String>,
    pub elapsed_ms: u128,
    pub transaction_open: bool,
    pub session_closed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvImportInput {
    pub connection_id: String,
    pub table: TableRef,
    pub csv: String,
}
#[derive(Debug, Serialize)]
pub struct CsvPreview {
    pub columns: Vec<String>,
    pub rows: u64,
    pub sample: Vec<Vec<String>>,
}
#[derive(Serialize)]
pub struct CsvExport {
    pub cancelled: bool,
    pub rows: u64,
    pub bytes: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TableOperation {
    Rename,
    Truncate,
    Drop,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableOperationInput {
    pub connection_id: String,
    pub table: TableRef,
    pub operation: TableOperation,
    pub new_name: Option<String>,
}

#[derive(Serialize)]
pub struct DatabaseInfo {
    pub name: String,
    pub owner: String,
    pub connectable: bool,
}
#[derive(Serialize)]
pub struct ServerCatalog {
    pub databases: Vec<DatabaseInfo>,
    pub schemas: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DatabaseOperation {
    Rename,
    Drop,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseOperationInput {
    pub connection_id: String,
    pub database: String,
    pub operation: DatabaseOperation,
    pub new_name: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseOperationResult {
    pub closed_session_ids: Vec<String>,
    pub error: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionProfile {
    #[serde(default, rename = "autoConnect")]
    pub auto_connect: bool,
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
}
