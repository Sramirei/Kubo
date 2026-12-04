use std::path::PathBuf;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
pub async fn pick(
    app: tauri::AppHandle,
    label: &'static str,
    extensions: &'static [&'static str],
) -> Result<Option<PathBuf>, String> {
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter(label, extensions)
            .blocking_pick_file()
    })
    .await
    .map_err(|_| "No se pudo abrir el selector de archivo.".to_owned())?;
    path.map(|p| {
        p.into_path()
            .map_err(|_| "Selecciona un archivo local.".to_owned())
    })
    .transpose()
}
pub async fn save(
    app: tauri::AppHandle,
    label: &'static str,
    extensions: &'static [&'static str],
    name: &'static str,
) -> Result<Option<PathBuf>, String> {
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter(label, extensions)
            .set_file_name(name)
            .blocking_save_file()
    })
    .await
    .map_err(|_| "No se pudo abrir el selector de destino.".to_owned())?;
    path.map(|p| {
        p.into_path()
            .map_err(|_| "Selecciona un archivo local.".to_owned())
    })
    .transpose()
}
pub fn config_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración de Kubo.".into())
}
