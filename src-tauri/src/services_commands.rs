use crate::services;
use std::sync::Arc;
pub(crate) struct ServiceState(pub Result<Arc<services::Manager>, String>);
async fn job<T: Send + 'static>(
    state: tauri::State<'_, ServiceState>,
    work: impl FnOnce(&services::Manager) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let manager = state.inner().0.clone()?;
    tauri::async_runtime::spawn_blocking(move || work(&manager))
        .await
        .map_err(|_| "No se pudo completar la operación de servicios.".to_owned())?
}
#[tauri::command]
pub async fn service_providers(
    state: tauri::State<'_, ServiceState>,
) -> Result<Vec<services::Provider>, String> {
    job(state, |m| Ok(m.providers())).await
}
#[tauri::command]
pub async fn service_list(
    state: tauri::State<'_, ServiceState>,
) -> Result<Vec<services::Status>, String> {
    job(state, |m| m.list()).await
}
#[tauri::command]
pub async fn service_provision(
    state: tauri::State<'_, ServiceState>,
    input: services::Input,
) -> Result<services::Status, String> {
    job(state, move |m| m.provision(input)).await
}
#[tauri::command]
pub async fn service_action(
    state: tauri::State<'_, ServiceState>,
    id: Option<String>,
    action: services::Action,
) -> Result<Vec<services::ActionResult>, String> {
    job(state, move |m| m.action(id.as_deref(), action)).await
}
#[tauri::command]
pub async fn service_logs(
    state: tauri::State<'_, ServiceState>,
    id: String,
) -> Result<String, String> {
    job(state, move |m| m.logs(&id)).await
}

#[tauri::command]
pub async fn service_open(state: tauri::State<'_, ServiceState>, id: String) -> Result<(), String> {
    job(state, move |m| m.open_site(&id)).await
}
