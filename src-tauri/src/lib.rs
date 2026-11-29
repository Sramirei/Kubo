mod databases;
mod diagnostics;
mod discovery;
mod domains;
mod probe;

#[tauri::command]
async fn inspect_environment() -> Result<diagnostics::EnvironmentReport, String> {
    tauri::async_runtime::spawn_blocking(diagnostics::inspect)
        .await
        .map_err(|_| "No se pudo completar el diagnóstico. Intenta actualizarlo.".to_owned())
}

#[tauri::command]
async fn db_connect(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::ConnectionInput,
) -> Result<databases::ConnectionInfo, String> {
    state.connect(input).await
}
#[tauri::command]
async fn db_disconnect(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<(), String> {
    state.disconnect(&id).await
}
#[tauri::command]
async fn db_catalog(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<Vec<databases::TableInfo>, String> {
    state.catalog(&id).await
}
#[tauri::command]
async fn db_describe(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
    table: databases::TableRef,
) -> Result<Vec<databases::ColumnInfo>, String> {
    state.describe(&id, table).await
}
#[tauri::command]
async fn db_read(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::ReadInput,
) -> Result<databases::DataPage, String> {
    state.read(input).await
}
#[tauri::command]
async fn db_mutate(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::MutationInput,
) -> Result<u64, String> {
    state.mutate(input).await
}
#[tauri::command]
async fn db_execute(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::QueryInput,
) -> Result<databases::QueryOutcome, String> {
    state.execute(input).await
}
#[tauri::command]
async fn db_cancel(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
    operation_id: String,
) -> Result<(), String> {
    state.cancel(&id, &operation_id).await
}

#[tauri::command]
async fn db_export_csv(
    app: tauri::AppHandle,
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
    table: databases::TableRef,
) -> Result<databases::CsvExport, String> {
    use tauri_plugin_dialog::DialogExt;
    // Only Rust chooses the filesystem destination; no filesystem IPC capability.
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("CSV", &["csv"])
            .set_file_name("kubo-export.csv")
            .blocking_save_file()
    })
    .await
    .map_err(|_| "No se pudo abrir el diálogo de guardado.".to_owned())?;
    let Some(path) = path else {
        return Ok(databases::CsvExport {
            cancelled: true,
            rows: 0,
            bytes: 0,
        });
    };
    let path = path
        .into_path()
        .map_err(|_| "Selecciona un archivo local para guardar el CSV.".to_owned())?;
    state.export_csv(&id, table, &path).await
}
#[tauri::command]
async fn db_preview_import(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::CsvImportInput,
) -> Result<databases::CsvPreview, String> {
    state.preview_import(input).await
}
#[tauri::command]
async fn db_import_csv(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::CsvImportInput,
) -> Result<u64, String> {
    state.import_csv(input).await
}
#[tauri::command]
async fn db_table_operation(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::TableOperationInput,
) -> Result<(), String> {
    state.table_operation(input).await
}

#[tauri::command]
async fn db_server_catalog(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<databases::ServerCatalog, String> {
    state.server_catalog(&id).await
}
#[tauri::command]
async fn db_switch_database(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
    database: String,
) -> Result<databases::ConnectionInfo, String> {
    state.switch_database(&id, &database).await
}
#[tauri::command]
async fn db_database_operation(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::DatabaseOperationInput,
) -> Result<databases::DatabaseOperationResult, String> {
    state.database_operation(input).await
}
#[tauri::command]
async fn db_structure_catalog(
    state: tauri::State<'_, databases::DatabaseState>,
    connection_id: String,
    table: databases::TableRef,
) -> Result<databases::structure::StructureCatalog, String> {
    state.structure_catalog(&connection_id, table).await
}
#[tauri::command]
async fn db_structure_operation(
    state: tauri::State<'_, databases::DatabaseState>,
    input: databases::structure::StructureInput,
) -> Result<(), String> {
    state.structure_operation(input).await
}
fn profiles_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    Ok(app
        .path()
        .app_config_dir()
        .map_err(|_| "No se pudo localizar la configuración local.".to_owned())?
        .join("connections.json"))
}
#[tauri::command]
fn db_profiles(app: tauri::AppHandle) -> Result<Vec<databases::ConnectionProfile>, String> {
    databases::profiles::list(&profiles_path(&app)?)
}
#[tauri::command]
fn db_save_profile(
    app: tauri::AppHandle,
    profile: databases::ConnectionProfile,
) -> Result<Vec<databases::ConnectionProfile>, String> {
    databases::profiles::change(&profiles_path(&app)?, Some(profile), None)
}
#[tauri::command]
async fn db_remove_profile(
    app: tauri::AppHandle,
    id: String,
) -> Result<Vec<databases::ConnectionProfile>, String> {
    let path = profiles_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        databases::credentials::remove(&databases::credentials::NativeStore, &path, &id)
    })
    .await
    .map_err(|_| "No se pudo eliminar la conexión guardada.".to_owned())?
}
#[tauri::command]
async fn db_remember_connection(
    app: tauri::AppHandle,
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
    profile_id: String,
) -> Result<Vec<databases::ConnectionProfile>, String> {
    let path = profiles_path(&app)?;
    let (profile, password) = state.profile_from_session(&id, profile_id.clone()).await?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        databases::credentials::remember(
            &databases::credentials::NativeStore,
            &path,
            profile,
            &password,
        )
    })
    .await
    .map_err(|_| "No se pudo guardar la conexión.".to_owned())??;
    state.mark_saved_session(profile_id, id).await;
    Ok(result)
}
#[tauri::command]
async fn db_reconnect_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<databases::ConnectionInfo, String> {
    let path = profiles_path(&app)?;
    let (profile, password) = tauri::async_runtime::spawn_blocking(move || {
        databases::credentials::load(&databases::credentials::NativeStore, &path, &id)
    })
    .await
    .map_err(|_| "No se pudo leer la conexión guardada.".to_owned())??;
    state.reconnect_saved(profile, password).await
}

struct DomainState(Result<std::sync::Arc<domains::DomainManager>, String>);
async fn domain_job<T: Send + 'static>(
    state: tauri::State<'_, DomainState>,
    job: impl FnOnce(&domains::DomainManager) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let manager = state.inner().0.clone()?;
    tauri::async_runtime::spawn_blocking(move || job(&manager))
        .await
        .map_err(|_| "No se pudo completar la operación de dominio.".to_owned())?
}
#[tauri::command]
async fn domain_providers() -> Result<Vec<domains::DomainProvider>, String> {
    tauri::async_runtime::spawn_blocking(domains::providers)
        .await
        .map_err(|_| "No se pudieron detectar proveedores Apache/PHP.".into())
}
#[tauri::command]
async fn domain_list(
    state: tauri::State<'_, DomainState>,
) -> Result<Vec<domains::DomainStatus>, String> {
    domain_job(state, |manager| manager.list()).await
}
#[tauri::command]
async fn domain_create(
    state: tauri::State<'_, DomainState>,
    input: domains::DomainInput,
) -> Result<domains::DomainStatus, String> {
    domain_job(state, move |manager| manager.create(input)).await
}
#[tauri::command]
async fn domain_start(
    state: tauri::State<'_, DomainState>,
    domain: String,
) -> Result<domains::DomainStatus, String> {
    domain_job(state, move |manager| manager.start(&domain)).await
}
#[tauri::command]
async fn domain_stop(
    state: tauri::State<'_, DomainState>,
    domain: String,
) -> Result<domains::DomainStatus, String> {
    domain_job(state, move |manager| manager.stop(&domain)).await
}
#[tauri::command]
async fn domain_remove(state: tauri::State<'_, DomainState>, domain: String) -> Result<(), String> {
    domain_job(state, move |manager| manager.remove(&domain)).await
}
#[tauri::command]
async fn domain_logs(
    state: tauri::State<'_, DomainState>,
    domain: String,
) -> Result<String, String> {
    domain_job(state, move |manager| manager.logs(&domain)).await
}
#[tauri::command]
async fn domain_resolution_plan(
    state: tauri::State<'_, DomainState>,
    domain: String,
) -> Result<domains::ResolutionPlan, String> {
    domain_job(state, move |manager| manager.resolution_plan(&domain)).await
}
#[tauri::command]
async fn domain_open(state: tauri::State<'_, DomainState>, domain: String) -> Result<(), String> {
    domain_job(state, move |manager| {
        let current = manager
            .list()?
            .into_iter()
            .find(|item| item.config.domain == domain)
            .ok_or("Dominio no registrado.")?;
        if current.state != "php_ready" {
            return Err("Inicia el dominio y comprueba PHP antes de abrirlo.".into());
        }
        if current.resolution != "browser_localhost" && current.resolution != "hosts_entry_present"
        {
            return Err("Revisa la resolución del dominio antes de abrirlo.".into());
        }
        #[cfg(target_os = "macos")]
        let opener = "/usr/bin/open";
        #[cfg(not(target_os = "macos"))]
        let opener = "/usr/bin/xdg-open";
        let mut child = std::process::Command::new(opener)
            .arg(&current.url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| {
                "No se pudo abrir el navegador del sistema. Copia la URL y ábrela manualmente."
                    .to_owned()
            })?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    })
    .await
}
#[tauri::command]
async fn domain_pick_project(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let file =
        tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
            .await
            .map_err(|_| "No se pudo abrir el selector de carpetas.".to_owned())?;
    file.map(|file| {
        file.into_path()
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|_| "Selecciona una carpeta local.".to_owned())
    })
    .transpose()
}

pub fn run() {
    // Contributor-only check: explicit credentials arrive over stdin, never argv or logs.
    if std::env::args().nth(1).as_deref() == Some("--check-database") {
        use std::io::Read;
        let input = serde_json::from_reader::<_, databases::ConnectionInput>(
            std::io::stdin().lock().take(16384),
        );
        let result = tauri::async_runtime::block_on(async {
            let input = input.map_err(|_| "Parámetros de conexión inválidos.".to_owned())?;
            let state = databases::DatabaseState::default();
            let info = state.connect(input).await?;
            let tables = state.catalog(&info.id).await;
            state.disconnect(&info.id).await?;
            Ok::<_, String>(
                serde_json::json!({"connected":true,"database":info.database,"version":info.version,"tableCount":tables?.len()}),
            )
        });
        match result {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    // Read-only diagnostic export for contributors and native smoke tests.
    if std::env::args().nth(1).as_deref() == Some("--diagnostics") {
        match serde_json::to_string_pretty(&diagnostics::inspect()) {
            Ok(report) => println!("{report}"),
            Err(_) => {
                eprintln!("No se pudo serializar el diagnóstico.");
                std::process::exit(1);
            }
        }
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(databases::DatabaseState::default())
        .setup(|app| {
            use tauri::Manager;
            let manager = app
                .path()
                .app_data_dir()
                .map_err(|_| "No se pudo localizar la configuración de dominios.".to_owned())
                .and_then(|path| domains::DomainManager::new(path.join("domains")))
                .map(std::sync::Arc::new);
            app.manage(DomainState(manager));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inspect_environment,
            db_connect,
            db_disconnect,
            db_catalog,
            db_describe,
            db_read,
            db_mutate,
            db_execute,
            db_cancel,
            db_export_csv,
            db_preview_import,
            db_import_csv,
            db_table_operation,
            db_server_catalog,
            db_switch_database,
            db_database_operation,
            db_profiles,
            db_save_profile,
            db_remove_profile,
            db_remember_connection,
            db_reconnect_profile,
            db_structure_catalog,
            db_structure_operation,
            domain_providers,
            domain_list,
            domain_create,
            domain_start,
            domain_stop,
            domain_remove,
            domain_logs,
            domain_resolution_plan,
            domain_pick_project,
            domain_open
        ])
        .build(tauri::generate_context!())
        .expect("No se pudo iniciar Kubo")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                use tauri::Manager;
                if let Ok(manager) = &app.state::<DomainState>().0 {
                    manager.shutdown();
                }
            }
        });
}
