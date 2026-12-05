use crate::installer;
use std::sync::Arc;
pub(crate) struct InstallerState(pub Result<Arc<installer::Controller>, String>);
async fn job<T: Send + 'static>(
    state: tauri::State<'_, InstallerState>,
    work: impl FnOnce(Arc<installer::Controller>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let controller = state.inner().0.clone()?;
    tauri::async_runtime::spawn_blocking(move || work(controller))
        .await
        .map_err(|_| "No se pudo completar la operación del instalador.".to_owned())?
}
#[tauri::command]
pub async fn installer_snapshot(
    state: tauri::State<'_, InstallerState>,
) -> Result<installer::Snapshot, String> {
    if cfg!(windows) {
        return Ok(installer::Snapshot {
            needs_setup: false,
            destination: String::new(),
            packages: Vec::new(),
            job: None,
            unavailable: Some("La preparación de Apache/PHP, MySQL y PostgreSQL propios todavía no está disponible en Windows. Puedes conectar con servidores locales existentes desde Bases de datos.".into()),
        });
    }
    job(state, |c| c.snapshot()).await
}
#[tauri::command]
pub async fn installer_start(
    state: tauri::State<'_, InstallerState>,
    input: installer::InstallInput,
) -> Result<installer::Snapshot, String> {
    job(state, move |c| c.start(input)).await
}
#[tauri::command]
pub async fn installer_cancel(
    state: tauri::State<'_, InstallerState>,
    id: String,
) -> Result<installer::Snapshot, String> {
    job(state, move |c| c.cancel(&id)).await
}
#[tauri::command]
pub async fn installer_dismiss(
    state: tauri::State<'_, InstallerState>,
) -> Result<installer::Snapshot, String> {
    job(state, |c| c.dismiss()).await
}
