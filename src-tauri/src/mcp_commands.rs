use crate::mcp::*;
use std::sync::Arc;
use tauri::State as TauriState;
#[tauri::command]
pub fn mcp_snapshot(runtime: TauriState<'_, Runtime>) -> Snapshot {
    runtime.state.snapshot()
}
#[tauri::command]
pub async fn mcp_enable(
    app: tauri::AppHandle,
    runtime: TauriState<'_, Runtime>,
    enabled: bool,
) -> Result<Snapshot, String> {
    runtime
        .enabled(enabled, Arc::new(NativeBackend(app)))
        .await?;
    Ok(runtime.state.snapshot())
}
#[tauri::command]
pub async fn mcp_available(app: tauri::AppHandle) -> Result<Vec<Available>, String> {
    NativeBackend(app).available().await
}
#[tauri::command]
pub async fn mcp_create(
    app: tauri::AppHandle,
    runtime: TauriState<'_, Runtime>,
    input: GrantInput,
) -> Result<Snapshot, String> {
    runtime.state.create(input, &NativeBackend(app)).await?;
    Ok(runtime.state.snapshot())
}
#[tauri::command]
pub async fn mcp_revoke(runtime: TauriState<'_, Runtime>, id: String) -> Result<Snapshot, String> {
    runtime.state.revoke(&id).await?;
    Ok(runtime.state.snapshot())
}
#[tauri::command]
pub async fn mcp_proposal(
    app: tauri::AppHandle,
    runtime: TauriState<'_, Runtime>,
    id: String,
    open: bool,
) -> Result<ProposalView, String> {
    runtime.state.proposal(&id, open, &NativeBackend(app)).await
}
/// Decisión del usuario sobre un plan de entorno. Solo existe en la interfaz local.
#[tauri::command]
pub fn mcp_plan(
    runtime: TauriState<'_, Runtime>,
    id: String,
    approve: bool,
    remember: bool,
) -> Result<Snapshot, String> {
    if approve {
        runtime.state.approve_plan(&id, remember)?;
    } else {
        runtime.state.reject_plan(&id)?;
    }
    Ok(runtime.state.snapshot())
}
#[tauri::command]
pub fn mcp_configuration(
    runtime: TauriState<'_, Runtime>,
    id: String,
) -> Result<serde_json::Value, String> {
    if !runtime.state.snapshot().clients.iter().any(|c| c.id == id) || !valid_id(&id) {
        return Err("Cliente MCP revocado o inexistente.".into());
    }
    let path = if std::env::var_os("APPDIR").is_some() {
        let path =
            std::env::var_os("APPIMAGE").ok_or("No se encontró una ruta estable de AppImage.")?;
        let path = std::path::PathBuf::from(path);
        if !path.is_absolute()
            || std::fs::symlink_metadata(&path)
                .map_err(|_| "AppImage no disponible.")?
                .file_type()
                .is_symlink()
        {
            return Err("Selecciona una ruta estable para AppImage antes de exportar MCP.".into());
        }
        path.canonicalize().map_err(|_| "AppImage no disponible.")?
    } else {
        std::env::current_exe().map_err(|_| "No se encontró el ejecutable Kubo.")?
    };
    let command = path.to_str().ok_or("La ruta de Kubo no es UTF-8.")?;
    let args = vec!["--mcp-stdio", "--client", &id];
    let key = format!("kubo_{}", &id[..8]);
    let json = serde_json::to_string_pretty(
        &serde_json::json!({"mcpServers":{key.clone():{"command":command,"args":args}}}),
    )
    .map_err(|_| "No se pudo exportar la configuración.")?;
    let toml = format!(
        "[mcp_servers.{key}]\ncommand = {}\nargs = {}\n",
        serde_json::to_string(command).map_err(|_| "Ruta inválida.")?,
        serde_json::to_string(&args).map_err(|_| "Argumentos inválidos.")?
    );
    Ok(serde_json::json!({"json":json,"toml":toml}))
}
