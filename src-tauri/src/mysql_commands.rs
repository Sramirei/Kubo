use crate::{file_dialogs, mysql};
use tauri::State;
#[tauri::command]
pub async fn mysql_connect(
    state: State<'_, mysql::State>,
    input: mysql::ConnectionInput,
) -> Result<mysql::ConnectionInfo, String> {
    state.connect(input).await
}
#[tauri::command]
pub async fn mysql_disconnect(state: State<'_, mysql::State>, id: String) -> Result<(), String> {
    state.disconnect(&id).await
}
#[tauri::command]
pub async fn mysql_catalog(
    state: State<'_, mysql::State>,
    id: String,
) -> Result<Vec<mysql::DatabaseInfo>, String> {
    state.catalog(&id).await
}
#[tauri::command]
pub async fn mysql_describe(
    state: State<'_, mysql::State>,
    id: String,
    table: mysql::TableRef,
) -> Result<mysql::Structure, String> {
    state.describe(&id, table).await
}
#[tauri::command]
pub async fn mysql_read(
    state: State<'_, mysql::State>,
    input: mysql::ReadInput,
) -> Result<mysql::Page, String> {
    state.read(input).await
}
#[tauri::command]
pub async fn mysql_mutate(
    state: State<'_, mysql::State>,
    input: mysql::MutationInput,
) -> Result<u64, String> {
    state.mutate(input).await
}
#[tauri::command]
pub async fn mysql_execute(
    state: State<'_, mysql::State>,
    input: mysql::QueryInput,
) -> Result<mysql::QueryOutcome, String> {
    state.execute(input).await
}
#[tauri::command]
pub async fn mysql_cancel(
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
) -> Result<(), String> {
    state.cancel(&id, &operation_id).await
}
#[tauri::command]
pub async fn mysql_ddl(
    state: State<'_, mysql::State>,
    input: mysql::DdlInput,
) -> Result<(), String> {
    state.ddl(input).await
}
#[tauri::command]
pub async fn mysql_export(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
    table: mysql::TableRef,
) -> Result<Option<u64>, String> {
    let _reservation = state.reserve_transfer(&id, &operation_id).await?;
    let Some(path) = file_dialogs::save(app, "CSV", &["csv"], "kubo-mysql.csv").await? else {
        return Ok(None);
    };
    state
        .export_csv(&id, &operation_id, table, &path)
        .await
        .map(Some)
}
#[tauri::command]
pub async fn mysql_import(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
    table: mysql::TableRef,
) -> Result<Option<u64>, String> {
    let _reservation = state.reserve_transfer(&id, &operation_id).await?;
    let Some(path) = file_dialogs::pick(app, "CSV", &["csv"]).await? else {
        return Ok(None);
    };
    state
        .import_csv(&id, &operation_id, table, &path)
        .await
        .map(Some)
}
#[tauri::command]
pub async fn mysql_backup(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
    database: String,
) -> Result<Option<u64>, String> {
    let _reservation = state.reserve_transfer(&id, &operation_id).await?;
    let Some(path) = file_dialogs::save(
        app,
        "Kubo MySQL backup",
        &["jsonl", "ndjson"],
        "kubo-mysql-backup.jsonl",
    )
    .await?
    else {
        return Ok(None);
    };
    state
        .backup(&id, &operation_id, &database, &path)
        .await
        .map(Some)
}
#[tauri::command]
pub async fn mysql_restore(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
    database: String,
    confirmation: String,
) -> Result<Option<u64>, String> {
    let _reservation = state.reserve_transfer(&id, &operation_id).await?;
    let Some(path) = file_dialogs::pick(app, "Kubo MySQL backup", &["jsonl", "ndjson"]).await?
    else {
        return Ok(None);
    };
    state
        .restore(&id, &operation_id, &database, &confirmation, &path)
        .await
        .map(Some)
}
#[tauri::command]
pub async fn mysql_users(
    state: State<'_, mysql::State>,
    id: String,
) -> Result<Vec<mysql::UserInfo>, String> {
    state.users(&id).await
}
#[tauri::command]
pub async fn mysql_grants(
    state: State<'_, mysql::State>,
    id: String,
    account: mysql::Account,
) -> Result<Vec<String>, String> {
    state.grants(&id, account).await
}
#[tauri::command]
pub async fn mysql_user_operation(
    state: State<'_, mysql::State>,
    input: mysql::UserInput,
) -> Result<(), String> {
    state.user_operation(input).await
}
#[tauri::command]
pub async fn mysql_server(
    state: State<'_, mysql::State>,
    id: String,
) -> Result<mysql::Server, String> {
    state.server(&id).await
}
#[tauri::command]
pub async fn mysql_kill(
    state: State<'_, mysql::State>,
    id: String,
    process: String,
    confirmation: String,
) -> Result<(), String> {
    state.kill(&id, &process, &confirmation).await
}
#[tauri::command]
pub async fn mysql_export_sql(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
    database: String,
) -> Result<Option<u64>, String> {
    let _reservation = state.reserve_transfer(&id, &operation_id).await?;
    let Some(path) = file_dialogs::save(app, "SQL", &["sql"], "kubo-volcado.sql").await? else {
        return Ok(None);
    };
    state
        .export_sql(&id, &operation_id, &database, &path)
        .await
        .map(Some)
}
#[tauri::command]
pub async fn mysql_import_sql(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
    database: String,
    confirmation: String,
) -> Result<Option<u64>, String> {
    let _reservation = state.reserve_transfer(&id, &operation_id).await?;
    let Some(path) = file_dialogs::pick(app, "SQL", &["sql"]).await? else {
        return Ok(None);
    };
    state
        .import_sql(&id, &operation_id, &database, &confirmation, &path)
        .await
        .map(Some)
}
#[tauri::command]
pub async fn mysql_profiles(app: tauri::AppHandle) -> Result<Vec<mysql::Profile>, String> {
    let path = file_dialogs::config_dir(&app)?.join("mysql-connections.json");
    tauri::async_runtime::spawn_blocking(move || mysql::profiles(&path))
        .await
        .map_err(|_| "No se pudieron leer perfiles MySQL.".to_owned())?
}
#[tauri::command]
pub async fn mysql_forget(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<mysql::Profile>, String> {
    let path = file_dialogs::config_dir(&app)?.join("mysql-connections.json");
    tauri::async_runtime::spawn_blocking(move || mysql::forget_profile(&path, &profile_id))
        .await
        .map_err(|_| "No se pudo eliminar el perfil MySQL.".to_owned())?
}
#[tauri::command]
pub async fn mysql_remember(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    id: String,
) -> Result<Vec<mysql::Profile>, String> {
    let path = file_dialogs::config_dir(&app)?.join("mysql-connections.json");
    state.remember_profile(&id, &path).await
}
#[tauri::command]
pub async fn mysql_reconnect(
    app: tauri::AppHandle,
    state: State<'_, mysql::State>,
    profile_id: String,
) -> Result<mysql::ConnectionInfo, String> {
    let path = file_dialogs::config_dir(&app)?.join("mysql-connections.json");
    state.reconnect_profile(&profile_id, &path).await
}

#[tauri::command]
pub async fn mysql_transfer_status(
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
) -> Result<Option<mysql::TransferStatus>, String> {
    state.transfer_status(&id, &operation_id).await
}
#[tauri::command]
pub async fn mysql_transfer_cancel(
    state: State<'_, mysql::State>,
    id: String,
    operation_id: String,
) -> Result<(), String> {
    state.cancel_transfer(&id, &operation_id).await
}
