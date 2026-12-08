mod databases;
mod diagnostics;
mod discovery;
mod domains;
mod file_dialogs;
mod installer;
mod installer_commands;
mod mcp;
mod mcp_commands;
mod mongo;
mod mongo_commands;
mod mysql;
mod mysql_commands;
mod probe;
mod project_commands;
mod project_runtime;
mod project_runtime_commands;
mod projects;
mod query_library;
mod services;
mod services_commands;
mod sqlite;
mod sqlite_commands;

#[cfg(all(test, windows))]
mod windows_tests {
    #[test]
    fn pending_windows_managers_refuse_without_creating_directories() {
        let temp = tempfile::tempdir().unwrap();
        assert!(super::services::Manager::new(temp.path().join("services")).is_err());
        assert!(super::installer::Store::new(temp.path().join("components")).is_err());
        assert!(super::domains::DomainManager::with_components(
            temp.path().join("domains"),
            temp.path().join("components")
        )
        .is_err());
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    }
}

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
#[tauri::command]
async fn db_backup_start(
    app: tauri::AppHandle,
    state: tauri::State<'_, databases::DatabaseState>,
    backups: tauri::State<'_, databases::backups::BackupManager>,
    id: String,
) -> Result<Option<databases::backups::BackupJob>, String> {
    use tauri_plugin_dialog::DialogExt;
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("PostgreSQL custom archive", &["dump"])
            .set_file_name("kubo-postgresql.dump")
            .blocking_save_file()
    })
    .await
    .map_err(|_| "No se pudo abrir el selector de destino.".to_owned())?;
    let Some(path) = path else { return Ok(None) };
    let path = path
        .into_path()
        .map_err(|_| "Selecciona un archivo local.".to_owned())?;
    backups.start_backup(&state, &id, path).await.map(Some)
}
#[tauri::command]
async fn db_restore_start(
    app: tauri::AppHandle,
    state: tauri::State<'_, databases::DatabaseState>,
    backups: tauri::State<'_, databases::backups::BackupManager>,
    id: String,
    target: String,
    confirmation: String,
) -> Result<Option<databases::backups::BackupJob>, String> {
    use tauri_plugin_dialog::DialogExt;
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("PostgreSQL custom archive", &["dump"])
            .blocking_pick_file()
    })
    .await
    .map_err(|_| "No se pudo abrir el selector de respaldo.".to_owned())?;
    let Some(path) = path else { return Ok(None) };
    let path = path
        .into_path()
        .map_err(|_| "Selecciona un archivo local.".to_owned())?;
    backups
        .start_restore(&state, &id, &target, &confirmation, path)
        .await
        .map(Some)
}
#[tauri::command]
fn db_backup_status(
    backups: tauri::State<'_, databases::backups::BackupManager>,
    job_id: String,
) -> Result<databases::backups::BackupJob, String> {
    backups.status(&job_id)
}
#[tauri::command]
fn db_backup_cancel(
    backups: tauri::State<'_, databases::backups::BackupManager>,
    job_id: String,
) -> Result<databases::backups::BackupJob, String> {
    backups.cancel(&job_id)
}

#[tauri::command]
async fn db_roles(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<Vec<databases::administration::RoleInfo>, String> {
    state.roles(&id).await
}
#[tauri::command]
async fn db_programmable_objects(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<Vec<databases::administration::ProgrammableObject>, String> {
    state.programmable_objects(&id).await
}
#[tauri::command]
async fn db_relation_graph(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
) -> Result<Vec<databases::administration::RelationEdge>, String> {
    state.relation_graph(&id).await
}
#[tauri::command]
async fn db_admin_operation(
    state: tauri::State<'_, databases::DatabaseState>,
    id: String,
    action: databases::administration::AdminAction,
    confirmation: String,
) -> Result<(), String> {
    state.admin_operation(&id, action, &confirmation).await
}

#[tauri::command]
async fn query_library_read(app: tauri::AppHandle) -> Result<query_library::Library, String> {
    let path = file_dialogs::config_dir(&app)?.join("query-library.json");
    tauri::async_runtime::spawn_blocking(move || query_library::list(&path))
        .await
        .map_err(|_| "No se pudo leer la biblioteca.".to_owned())?
}
#[tauri::command]
async fn query_library_change(
    app: tauri::AppHandle,
    action: query_library::Action,
) -> Result<query_library::Library, String> {
    let path = file_dialogs::config_dir(&app)?.join("query-library.json");
    tauri::async_runtime::spawn_blocking(move || query_library::change(&path, action))
        .await
        .map_err(|_| "No se pudo guardar la biblioteca.".to_owned())?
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
/// La carpeta de un proxy sale del registro de proyectos, nunca de la interfaz.
fn resolve_domain_project(
    app: &tauri::AppHandle,
    mut input: domains::DomainInput,
) -> Result<domains::DomainInput, String> {
    if let domains::DomainTarget::Proxy { project_id } = &input.target {
        input.project_path = project_runtime_commands::registered(app, project_id)?.path;
    }
    Ok(input)
}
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
async fn domain_providers(
    state: tauri::State<'_, DomainState>,
) -> Result<Vec<domains::DomainProvider>, String> {
    domain_job(state, |m| Ok(m.provider_list())).await
}

#[tauri::command]
async fn domain_list(
    state: tauri::State<'_, DomainState>,
) -> Result<Vec<domains::DomainStatus>, String> {
    domain_job(state, |manager| manager.list()).await
}
#[tauri::command]
async fn domain_create(
    app: tauri::AppHandle,
    state: tauri::State<'_, DomainState>,
    input: domains::DomainInput,
) -> Result<domains::DomainStatus, String> {
    let input = resolve_domain_project(&app, input)?;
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
async fn domain_resolution_apply(
    state: tauri::State<'_, DomainState>,
    domain: String,
    action: String,
    revision: String,
) -> Result<domains::ResolutionPlan, String> {
    domain_job(state, move |manager| {
        manager.apply_resolution(&domain, domains::HostsAction::parse(&action)?, &revision)
    })
    .await
}
#[tauri::command]
async fn domain_php_settings(
    state: tauri::State<'_, DomainState>,
    domain: String,
) -> Result<Option<domains::PhpSettings>, String> {
    domain_job(state, move |manager| manager.php_settings(&domain)).await
}
#[tauri::command]
async fn domain_save_php_settings(
    state: tauri::State<'_, DomainState>,
    domain: String,
    settings: Option<domains::PhpSettings>,
) -> Result<(), String> {
    domain_job(state, move |manager| {
        manager.save_php_settings(&domain, settings)
    })
    .await
}
#[tauri::command]
async fn domain_detect(
    state: tauri::State<'_, DomainState>,
) -> Result<domains::DetectionReport, String> {
    let manager = state.inner().0.clone().ok();
    tauri::async_runtime::spawn_blocking(move || match manager {
        Some(manager) => manager.detect(),
        None => Ok(domains::detect_unmanaged()),
    })
    .await
    .map_err(|_| "No se pudo completar la detección de dominios.".to_owned())?
}
#[tauri::command]
async fn domain_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, DomainState>,
    domain: String,
    input: domains::DomainInput,
) -> Result<domains::DomainStatus, String> {
    let input = resolve_domain_project(&app, input)?;
    domain_job(state, move |manager| manager.update(&domain, input)).await
}
#[tauri::command]
async fn domain_open(state: tauri::State<'_, DomainState>, domain: String) -> Result<(), String> {
    domain_job(state, move |manager| {
        let current = manager
            .list()?
            .into_iter()
            .find(|item| item.config.domain == domain)
            .ok_or("Dominio no registrado.")?;
        if !matches!(current.state.as_str(), "php_ready" | "ready") {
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
    if let Some(code) = project_runtime::run_mode() {
        std::process::exit(code);
    }
    if let Some(code) = services::run_mode() {
        std::process::exit(code);
    }
    if let Some(code) = mcp::run_mode() {
        std::process::exit(code);
    }
    if let Some(code) = domains::run_supervisor_mode() {
        std::process::exit(code);
    }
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
        .manage(mcp::Runtime::new())
        .manage(databases::DatabaseState::default())
        .manage(databases::backups::BackupManager::default())
        .manage(sqlite::State::default())
        .manage(mysql::State::default())
        .manage(mongo::State::default())
        .setup(|app| {
            use tauri::Manager;
            let runtimes = app
                .path()
                .app_data_dir()
                .map_err(|_| "No se pudo localizar la carpeta de entornos.".to_owned())
                .and_then(|path| project_runtime::Manager::new(path.join("project-runtimes")))
                .map(std::sync::Arc::new);
            app.manage(project_runtime_commands::RuntimeState {
                manager: runtimes,
                gate: Default::default(),
            });
            let manager = app
                .path()
                .app_data_dir()
                .map_err(|_| "No se pudo localizar la configuración de dominios.".to_owned())
                .and_then(|path| {
                    domains::DomainManager::with_components(
                        path.join("domains"),
                        path.join("components"),
                    )
                })
                .map(std::sync::Arc::new);
            if let (Ok(domains), Ok(runtimes)) = (
                &manager,
                &app.state::<project_runtime_commands::RuntimeState>()
                    .manager,
            ) {
                domains.set_runtimes(runtimes.clone());
                let domains = std::sync::Arc::downgrade(domains);
                std::thread::spawn(move || {
                    while let Some(domains) = domains.upgrade() {
                        domains.reconcile_proxies();
                        drop(domains);
                        std::thread::sleep(std::time::Duration::from_secs(1));
                    }
                });
            }
            app.manage(DomainState(manager));
            let services = app
                .path()
                .app_data_dir()
                .map_err(|_| "No se pudo localizar la carpeta de servicios.".to_owned())
                .and_then(|path| services::Manager::new(path.join("services")))
                .map(std::sync::Arc::new);
            let installation = services.clone().and_then(|services| {
                let root = app
                    .path()
                    .app_data_dir()
                    .map_err(|_| "No se pudo localizar el destino de instalación.".to_owned())?
                    .join("components");
                let store = std::sync::Arc::new(installer::Store::new(root)?);
                let resources = app
                    .path()
                    .resource_dir()
                    .ok()
                    .map(|p| p.join("resources/stack"));
                #[cfg(debug_assertions)]
                let resources = resources
                    .filter(|p| p.join("README.txt").is_file())
                    .or_else(|| {
                        Some(
                            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                                .join("resources/stack"),
                        )
                    });
                installer::Controller::new(store, services, resources).map(std::sync::Arc::new)
            });
            app.manage(services_commands::ServiceState(services));
            app.manage(installer_commands::InstallerState(installation));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inspect_environment,
            project_runtime_commands::project_runtime_inspect,
            project_runtime_commands::project_runtime_preview,
            project_runtime_commands::project_runtime_start,
            project_runtime_commands::project_runtime_status,
            project_runtime_commands::project_runtime_stop,
            project_runtime_commands::project_runtime_logs,
            project_runtime_commands::project_runtime_open,
            project_runtime_commands::project_runtime_release,
            installer_commands::installer_snapshot,
            installer_commands::installer_start,
            installer_commands::installer_cancel,
            installer_commands::installer_dismiss,
            services_commands::service_providers,
            services_commands::service_list,
            services_commands::service_provision,
            services_commands::service_action,
            services_commands::service_logs,
            services_commands::service_open,
            mcp_commands::mcp_snapshot,
            mcp_commands::mcp_enable,
            mcp_commands::mcp_available,
            mcp_commands::mcp_create,
            mcp_commands::mcp_revoke,
            mcp_commands::mcp_proposal,
            mcp_commands::mcp_plan,
            mcp_commands::mcp_configuration,
            mysql_commands::mysql_transfer_status,
            mysql_commands::mysql_transfer_cancel,
            sqlite_commands::sqlite_cancel_transfer,
            mongo_commands::mongo_profiles,
            mongo_commands::mongo_forget,
            mongo_commands::mongo_remember,
            mongo_commands::mongo_reconnect,
            mongo_commands::mongo_connect,
            mongo_commands::mongo_disconnect,
            mongo_commands::mongo_catalog,
            mongo_commands::mongo_describe,
            mongo_commands::mongo_find,
            mongo_commands::mongo_aggregate,
            mongo_commands::mongo_mutate,
            mongo_commands::mongo_admin,
            mongo_commands::mongo_cancel,
            mongo_commands::mongo_transfer_start,
            mongo_commands::mongo_transfer_status,
            query_library_read,
            query_library_change,
            sqlite_commands::sqlite_open,
            sqlite_commands::sqlite_create,
            sqlite_commands::sqlite_restore,
            sqlite_commands::sqlite_disconnect,
            sqlite_commands::sqlite_catalog,
            sqlite_commands::sqlite_describe,
            sqlite_commands::sqlite_read,
            sqlite_commands::sqlite_mutate,
            sqlite_commands::sqlite_execute,
            sqlite_commands::sqlite_cancel,
            sqlite_commands::sqlite_export,
            sqlite_commands::sqlite_import,
            sqlite_commands::sqlite_backup,
            sqlite_commands::sqlite_profiles,
            sqlite_commands::sqlite_save_profile,
            sqlite_commands::sqlite_remove_profile,
            sqlite_commands::sqlite_open_profile,
            mysql_commands::mysql_connect,
            mysql_commands::mysql_disconnect,
            mysql_commands::mysql_catalog,
            mysql_commands::mysql_describe,
            mysql_commands::mysql_read,
            mysql_commands::mysql_mutate,
            mysql_commands::mysql_execute,
            mysql_commands::mysql_cancel,
            mysql_commands::mysql_ddl,
            mysql_commands::mysql_export,
            mysql_commands::mysql_import,
            mysql_commands::mysql_backup,
            mysql_commands::mysql_restore,
            mysql_commands::mysql_users,
            mysql_commands::mysql_grants,
            mysql_commands::mysql_user_operation,
            mysql_commands::mysql_server,
            mysql_commands::mysql_kill,
            mysql_commands::mysql_export_sql,
            mysql_commands::mysql_import_sql,
            mysql_commands::mysql_profiles,
            mysql_commands::mysql_forget,
            mysql_commands::mysql_remember,
            mysql_commands::mysql_reconnect,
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
            db_roles,
            db_programmable_objects,
            db_relation_graph,
            db_admin_operation,
            db_backup_start,
            db_restore_start,
            db_backup_status,
            db_backup_cancel,
            domain_providers,
            domain_list,
            domain_create,
            domain_start,
            domain_stop,
            domain_remove,
            domain_logs,
            domain_resolution_plan,
            domain_resolution_apply,
            domain_php_settings,
            domain_save_php_settings,
            project_commands::project_list,
            project_commands::project_save,
            project_commands::project_remove,
            project_commands::app_locations,
            domain_pick_project,
            domain_open,
            domain_detect,
            domain_update
        ])
        .build(tauri::generate_context!())
        .expect("No se pudo iniciar Kubo")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                use tauri::Manager;
                if let Ok(controller) = &app.state::<installer_commands::InstallerState>().0 {
                    controller.shutdown();
                }
                if let Ok(manager) = &app.state::<services_commands::ServiceState>().0 {
                    manager.shutdown();
                }
                app.state::<mcp::Runtime>().shutdown();
                app.state::<databases::backups::BackupManager>().shutdown();
                if let Ok(manager) = &app.state::<DomainState>().0 {
                    manager.shutdown();
                }
                // Los proyectos se detienen después de los dominios que apuntan a ellos.
                if let Ok(manager) = &app
                    .state::<project_runtime_commands::RuntimeState>()
                    .manager
                {
                    manager.shutdown();
                }
            }
        });
}
