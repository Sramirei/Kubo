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
            db_cancel
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar Kubo");
}
