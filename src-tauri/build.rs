fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "inspect_environment",
            "db_connect",
            "db_disconnect",
            "db_catalog",
            "db_describe",
            "db_read",
            "db_mutate",
            "db_execute",
            "db_cancel",
        ]),
    ))
    .expect("No se pudo generar la configuración de Kubo");
}
