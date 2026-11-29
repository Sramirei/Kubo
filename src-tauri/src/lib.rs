mod databases;
mod diagnostics;
mod discovery;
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
fn db_remove_profile(
    app: tauri::AppHandle,
    id: String,
) -> Result<Vec<databases::ConnectionProfile>, String> {
    databases::profiles::change(&profiles_path(&app)?, None, Some(&id))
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
            db_remove_profile
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar Kubo");
}
