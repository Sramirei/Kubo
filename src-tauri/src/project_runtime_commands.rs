use crate::{project_runtime as runtime, projects};
use std::sync::{Arc, Mutex};
use tauri::Manager;

pub struct RuntimeState {
    pub manager: Result<Arc<runtime::Manager>, String>,
    /// Compartido con las operaciones aprobadas por MCP.
    pub gate: Arc<Mutex<()>>,
}

pub fn registered(app: &tauri::AppHandle, id: &str) -> Result<projects::Project, String> {
    let file = crate::file_dialogs::config_dir(app)?.join("projects.json");
    projects::list(&file)?
        .into_iter()
        .find(|view| view.project.id == id)
        .map(|view| view.project)
        .ok_or_else(|| "El proyecto ya no está registrado.".into())
}

fn ensure_quiescent(state: &str) -> Result<(), String> {
    if matches!(state, "stopped" | "error") {
        Ok(())
    } else {
        Err("Detén y confirma el cierre del entorno antes de cambiar o quitar el proyecto.".into())
    }
}

pub fn mutate_registry<T>(
    app: &tauri::AppHandle,
    id: &str,
    action: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<RuntimeState>();
    let _guard = state
        .gate
        .lock()
        .map_err(|_| "El entorno no está disponible.")?;
    if !id.is_empty() {
        if let Ok(manager) = &state.manager {
            ensure_quiescent(&manager.status(id)?.state)?;
        }
    }
    action()
}

async fn job<T: Send + 'static>(
    app: tauri::AppHandle,
    id: String,
    action: impl FnOnce(&runtime::Manager, &projects::Project) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<RuntimeState>();
        let _guard = state
            .gate
            .lock()
            .map_err(|_| "El entorno no está disponible.")?;
        let manager = state.manager.as_ref().map_err(Clone::clone)?;
        let project = registered(&app, &id)?;
        action(manager, &project)
    })
    .await
    .map_err(|_| "No se pudo completar la operación del entorno.".to_owned())?
}

#[tauri::command]
pub async fn project_runtime_inspect(
    app: tauri::AppHandle,
    id: String,
) -> Result<runtime::Inspection, String> {
    job(app, id, |manager, project| manager.inspect(project)).await
}
#[tauri::command]
pub async fn project_runtime_preview(
    app: tauri::AppHandle,
    id: String,
    input: runtime::RuntimeInput,
) -> Result<runtime::Plan, String> {
    job(app, id, move |manager, project| {
        manager.preview(project, input)
    })
    .await
}
#[tauri::command]
pub async fn project_runtime_start(
    app: tauri::AppHandle,
    id: String,
    input: runtime::RuntimeInput,
    revision: String,
    consent: bool,
) -> Result<runtime::Status, String> {
    if !consent {
        return Err("Revisa y autoriza la receta antes de ejecutar el proyecto.".into());
    }
    job(app, id, move |manager, project| {
        manager.start(project, input, &revision)
    })
    .await
}
#[tauri::command]
pub async fn project_runtime_status(
    app: tauri::AppHandle,
    id: String,
) -> Result<runtime::Status, String> {
    job(app, id, |manager, project| manager.status(&project.id)).await
}
#[tauri::command]
pub async fn project_runtime_stop(
    app: tauri::AppHandle,
    id: String,
) -> Result<runtime::Status, String> {
    job(app, id, |manager, project| manager.stop(&project.id)).await
}
#[tauri::command]
pub async fn project_runtime_logs(app: tauri::AppHandle, id: String) -> Result<String, String> {
    job(app, id, |manager, project| manager.logs(&project.id)).await
}

#[tauri::command]
pub async fn project_runtime_release(
    app: tauri::AppHandle,
    id: String,
    consent: bool,
) -> Result<runtime::Status, String> {
    if !consent {
        return Err("Confirma que no queda ningún proceso antes de liberar el entorno.".into());
    }
    job(app, id, |manager, project| manager.release(&project.id)).await
}

fn checked_url(status: &runtime::Status) -> Result<String, String> {
    if status.state != "ready" {
        return Err("Espera a que el entorno esté disponible y verificado.".into());
    }
    let raw = status
        .url
        .as_ref()
        .ok_or("El entorno no tiene una URL verificada.")?;
    let url = reqwest::Url::parse(raw).map_err(|_| "La URL del entorno no es válida.")?;
    let recipe = status
        .recipe
        .as_ref()
        .ok_or("No se encontró la receta del entorno.")?;
    if url.scheme() != "http"
        || url.host_str() != Some("127.0.0.1")
        || url.port() != Some(recipe.input.port)
        || url.path() != "/"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("El destino no pertenece al entorno verificado.".into());
    }
    Ok(raw.clone())
}
#[tauri::command]
pub async fn project_runtime_open(app: tauri::AppHandle, id: String) -> Result<(), String> {
    job(app, id, |manager, project| {
        let url = checked_url(&manager.status(&project.id)?)?;
        #[cfg(target_os = "macos")]
        let opener = "/usr/bin/open";
        #[cfg(not(target_os = "macos"))]
        let opener = "/usr/bin/xdg-open";
        let mut child = std::process::Command::new(opener)
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| "No se pudo abrir el navegador del sistema.".to_owned())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_edits_require_confirmed_quiescence() {
        for state in ["starting", "ready", "stopping", "uncertain", "unexpected"] {
            assert!(ensure_quiescent(state).is_err());
        }
        assert!(ensure_quiescent("stopped").is_ok());
        assert!(ensure_quiescent("error").is_ok());
    }
    #[test]
    fn opening_requires_owned_ready_url_and_recipe_port() {
        let mut status = runtime::Status {
            project_id: "id".into(),
            state: "ready".into(),
            url: Some("http://127.0.0.1:5173/".into()),
            error: None,
            recipe: Some(runtime::Plan {
                project_id: "id".into(),
                input: runtime::RuntimeInput {
                    script: "dev".into(),
                    provider_id: "node".into(),
                    port: 5173,
                    proxy: None,
                },
                revision: "revision".into(),
                argv: vec![],
                node: "/node".into(),
                npm: "/npm".into(),
                reviewed_files: vec![],
            }),
        };
        assert!(checked_url(&status).is_ok());
        for url in [
            "http://example.com:5173/",
            "http://127.0.0.1:5174/",
            "http://127.0.0.1:5173/?redirect=x",
            "http://user@127.0.0.1:5173/",
            "https://127.0.0.1:5173/",
        ] {
            status.url = Some(url.into());
            assert!(checked_url(&status).is_err());
        }
        status.url = Some("http://127.0.0.1:5173/".into());
        status.state = "starting".into();
        assert!(checked_url(&status).is_err());
    }
}
