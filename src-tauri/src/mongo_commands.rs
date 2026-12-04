use crate::{file_dialogs, mongo};
use tauri::State;
#[tauri::command]
pub async fn mongo_connect(
    state: State<'_, mongo::State>,
    input: mongo::ConnectionInput,
) -> Result<mongo::ConnectionInfo, String> {
    state.connect(input).await
}
#[tauri::command]
pub async fn mongo_disconnect(state: State<'_, mongo::State>, id: String) -> Result<(), String> {
    state.disconnect(&id).await
}
#[tauri::command]
pub async fn mongo_catalog(
    state: State<'_, mongo::State>,
    id: String,
    database: Option<String>,
) -> Result<mongo::Catalog, String> {
    state.catalog(&id, database.as_deref()).await
}
#[tauri::command]
pub async fn mongo_describe(
    state: State<'_, mongo::State>,
    id: String,
    target: mongo::Target,
) -> Result<mongo::CollectionDetails, String> {
    state.describe(&id, target).await
}
#[tauri::command]
pub async fn mongo_find(
    state: State<'_, mongo::State>,
    input: mongo::FindInput,
) -> Result<mongo::Page, String> {
    state.find(input).await
}
#[tauri::command]
pub async fn mongo_aggregate(
    state: State<'_, mongo::State>,
    input: mongo::AggregateInput,
) -> Result<mongo::Page, String> {
    state.aggregate(input).await
}
#[tauri::command]
pub async fn mongo_mutate(
    state: State<'_, mongo::State>,
    input: mongo::MutationInput,
) -> Result<mongo::MutationResult, String> {
    state.mutate(input).await
}
#[tauri::command]
pub async fn mongo_admin(
    state: State<'_, mongo::State>,
    input: mongo::AdminInput,
) -> Result<(), String> {
    state.admin(input).await
}
#[tauri::command]
pub async fn mongo_cancel(
    state: State<'_, mongo::State>,
    id: String,
    operation_id: String,
) -> Result<(), String> {
    state.cancel(&id, &operation_id).await
}
#[tauri::command]
pub async fn mongo_transfer_status(
    state: State<'_, mongo::State>,
    id: String,
    operation_id: String,
) -> Result<mongo::Job, String> {
    state.transfer_status(&id, &operation_id).await
}
#[tauri::command]
pub async fn mongo_transfer_start(
    app: tauri::AppHandle,
    state: State<'_, mongo::State>,
    input: mongo::TransferInput,
) -> Result<Option<mongo::Job>, String> {
    let path = match input.kind {
        mongo::TransferKind::Export => {
            file_dialogs::save(
                app,
                "MongoDB Extended JSONL",
                &["jsonl", "ndjson"],
                "kubo-mongo.jsonl",
            )
            .await?
        }
        mongo::TransferKind::Import => {
            file_dialogs::pick(app, "MongoDB Extended JSONL", &["jsonl", "ndjson"]).await?
        }
        mongo::TransferKind::Backup => {
            file_dialogs::save(
                app,
                "Kubo MongoDB backup",
                &["kubomongo"],
                "kubo-mongo.kubomongo",
            )
            .await?
        }
        mongo::TransferKind::Restore => {
            file_dialogs::pick(app, "Kubo MongoDB backup", &["kubomongo"]).await?
        }
    };
    let Some(path) = path else { return Ok(None) };
    state.start_transfer(input, path).await.map(Some)
}

#[tauri::command]
pub async fn mongo_profiles(app: tauri::AppHandle) -> Result<Vec<mongo::Profile>, String> {
    let path = file_dialogs::config_dir(&app)?.join("mongo-connections.json");
    tauri::async_runtime::spawn_blocking(move || mongo::profiles(&path))
        .await
        .map_err(|_| "No se pudieron leer perfiles MongoDB.".to_owned())?
}
#[tauri::command]
pub async fn mongo_forget(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<mongo::Profile>, String> {
    let path = file_dialogs::config_dir(&app)?.join("mongo-connections.json");
    tauri::async_runtime::spawn_blocking(move || mongo::forget_profile(&path, &profile_id))
        .await
        .map_err(|_| "No se pudo eliminar el perfil MongoDB.".to_owned())?
}
#[tauri::command]
pub async fn mongo_remember(
    app: tauri::AppHandle,
    state: State<'_, mongo::State>,
    id: String,
) -> Result<Vec<mongo::Profile>, String> {
    let path = file_dialogs::config_dir(&app)?.join("mongo-connections.json");
    state.remember_profile(&id, &path).await
}
#[tauri::command]
pub async fn mongo_reconnect(
    app: tauri::AppHandle,
    state: State<'_, mongo::State>,
    profile_id: String,
) -> Result<mongo::ConnectionInfo, String> {
    let path = file_dialogs::config_dir(&app)?.join("mongo-connections.json");
    state.reconnect_profile(&profile_id, &path).await
}
