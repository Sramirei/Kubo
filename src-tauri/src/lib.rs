mod diagnostics;
mod discovery;
mod probe;

#[tauri::command]
async fn inspect_environment() -> Result<diagnostics::EnvironmentReport, String> {
    tauri::async_runtime::spawn_blocking(diagnostics::inspect)
        .await
        .map_err(|_| "No se pudo completar el diagnóstico. Intenta actualizarlo.".to_owned())
}

pub fn run() {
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
        .invoke_handler(tauri::generate_handler![inspect_environment])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar Kubo");
}
