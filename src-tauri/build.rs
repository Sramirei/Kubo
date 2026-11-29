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
            "db_export_csv",
            "db_preview_import",
            "db_import_csv",
            "db_table_operation",
            "db_server_catalog",
            "db_switch_database",
            "db_database_operation",
            "db_profiles",
            "db_save_profile",
            "db_remove_profile",
        ]),
    ))
    .expect("No se pudo generar la configuración de Kubo");
}
