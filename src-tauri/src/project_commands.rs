use crate::projects::{self, Project, ProjectView};
use serde::Serialize;
use tauri::Manager;

fn registry(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(crate::file_dialogs::config_dir(app)?.join("projects.json"))
}

async fn job<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "No se pudo completar la operación de proyectos.".to_owned())?
}

#[tauri::command]
pub async fn project_list(app: tauri::AppHandle) -> Result<Vec<ProjectView>, String> {
    let file = registry(&app)?;
    job(move || projects::list(&file)).await
}

#[tauri::command]
pub async fn project_save(
    app: tauri::AppHandle,
    project: Project,
) -> Result<Vec<ProjectView>, String> {
    let file = registry(&app)?;
    job(move || {
        crate::project_runtime_commands::mutate_registry(&app, &project.id.clone(), || {
            projects::save(&file, project)
        })
    })
    .await
}

#[tauri::command]
pub async fn project_remove(app: tauri::AppHandle, id: String) -> Result<Vec<ProjectView>, String> {
    let file = registry(&app)?;
    job(move || {
        crate::project_runtime_commands::mutate_registry(&app, &id, || projects::remove(&file, &id))
    })
    .await
}

#[derive(Serialize)]
pub struct Location {
    label: &'static str,
    detail: &'static str,
    path: String,
}

/// Folders Kubo writes to, so the user can inspect or back them up (R10).
#[tauri::command]
pub fn app_locations(app: tauri::AppHandle) -> Result<Vec<Location>, String> {
    let paths = app.path();
    let failed = |_| "No se pudieron localizar las carpetas de Kubo.".to_owned();
    let data = paths.app_data_dir().map_err(failed)?;
    let config = crate::file_dialogs::config_dir(&app)?;
    let text = |path: std::path::PathBuf| path.to_string_lossy().into_owned();
    Ok(vec![
        Location {
            label: "Preferencias y perfiles",
            detail: "Conexiones sin contraseñas, biblioteca SQL y proyectos.",
            path: text(config),
        },
        Location {
            label: "Servicios y sus datos",
            detail: "Instancias creadas por Kubo, con configuración y logs.",
            path: text(data.join("services")),
        },
        Location {
            label: "Dominios locales",
            detail: "Configuración de Apache y PHP por dominio.",
            path: text(data.join("domains")),
        },
        Location {
            label: "Componentes instalados",
            detail: "Paquetes verificados del catálogo.",
            path: text(data.join("components")),
        },
    ])
}
