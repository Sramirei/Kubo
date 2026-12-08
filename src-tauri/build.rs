fn main() {
    // Bundled catalog is part of the executable's trust root; never downloaded at runtime.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let source = std::path::Path::new("installer-catalog.json");
    println!("cargo:rerun-if-changed=installer-catalog.json");
    let mut catalog: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(source).expect("Missing pinned installer catalog"))
            .expect("Invalid installer catalog");
    let generated = format!("resources/stack/{target_os}-{arch}/catalog.generated.json");
    println!("cargo:rerun-if-changed={generated}");
    if let Ok(bytes) = std::fs::read(&generated) {
        let p: serde_json::Value =
            serde_json::from_slice(&bytes).expect("Invalid bundled package metadata");
        assert_eq!(p["platform"], target_os);
        assert_eq!(p["arch"], arch);
        if let Some(components) = p["components"].as_array() {
            for component in components {
                assert_eq!(component["platform"], target_os);
                assert_eq!(component["arch"], arch);
                assert_eq!(component["bundled"], true);
                let mut entry = component.clone();
                let fields = entry.as_object_mut().expect("Invalid component metadata");
                fields.remove("file");
                fields.remove("recipe");
                catalog.push(entry);
            }
        }
        catalog.push(serde_json::json!({"id":p["id"],"role":"web","version":p["version"],"platform":target_os,"arch":arch,"url":format!("{target_os}-{arch}/{}",p["file"].as_str().unwrap()),"size":p["size"],"sha256":p["sha256"],"stripPrefix":"","license":"Apache-2.0; PHP-3.01; BSD-3-Clause; OpenSSL Apache-2.0","source":"https://httpd.apache.org/ ; https://www.php.net/","maxExpanded":500000000,"bundled":true}));
    }
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
            .join("kubo-component-catalog.json"),
        serde_json::to_vec(&catalog).unwrap(),
    )
    .unwrap();

    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "inspect_environment",
            "project_runtime_inspect",
            "project_runtime_preview",
            "project_runtime_start",
            "project_runtime_status",
            "project_runtime_stop",
            "project_runtime_logs",
            "project_runtime_open",
            "project_runtime_release",
            "installer_snapshot",
            "installer_start",
            "installer_cancel",
            "installer_dismiss",
            "service_providers",
            "service_list",
            "service_provision",
            "service_action",
            "service_logs",
            "service_open",
            "mcp_snapshot",
            "mcp_enable",
            "mcp_available",
            "mcp_create",
            "mcp_revoke",
            "mcp_proposal",
            "mcp_plan",
            "mcp_configuration",
            "mysql_transfer_status",
            "mysql_transfer_cancel",
            "sqlite_cancel_transfer",
            "mongo_profiles",
            "mongo_forget",
            "mongo_remember",
            "mongo_reconnect",
            "mongo_connect",
            "mongo_disconnect",
            "mongo_catalog",
            "mongo_describe",
            "mongo_find",
            "mongo_aggregate",
            "mongo_mutate",
            "mongo_admin",
            "mongo_cancel",
            "mongo_transfer_start",
            "mongo_transfer_status",
            "query_library_read",
            "query_library_change",
            "sqlite_open",
            "sqlite_create",
            "sqlite_restore",
            "sqlite_disconnect",
            "sqlite_catalog",
            "sqlite_describe",
            "sqlite_read",
            "sqlite_mutate",
            "sqlite_execute",
            "sqlite_cancel",
            "sqlite_export",
            "sqlite_import",
            "sqlite_backup",
            "sqlite_profiles",
            "sqlite_save_profile",
            "sqlite_remove_profile",
            "sqlite_open_profile",
            "mysql_connect",
            "mysql_disconnect",
            "mysql_catalog",
            "mysql_describe",
            "mysql_read",
            "mysql_mutate",
            "mysql_execute",
            "mysql_cancel",
            "mysql_ddl",
            "mysql_export",
            "mysql_import",
            "mysql_backup",
            "mysql_restore",
            "domain_php_settings",
            "domain_save_php_settings",
            "project_list",
            "project_save",
            "project_remove",
            "app_locations",
            "mysql_users",
            "mysql_grants",
            "mysql_user_operation",
            "mysql_server",
            "mysql_kill",
            "mysql_export_sql",
            "mysql_import_sql",
            "mysql_profiles",
            "mysql_forget",
            "mysql_remember",
            "mysql_reconnect",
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
            "db_remember_connection",
            "db_reconnect_profile",
            "db_structure_catalog",
            "db_structure_operation",
            "db_roles",
            "db_programmable_objects",
            "db_relation_graph",
            "db_admin_operation",
            "db_backup_start",
            "db_restore_start",
            "db_backup_status",
            "db_backup_cancel",
            "domain_providers",
            "domain_list",
            "domain_create",
            "domain_start",
            "domain_stop",
            "domain_remove",
            "domain_logs",
            "domain_resolution_plan",
            "domain_resolution_apply",
            "domain_pick_project",
            "domain_open",
            "domain_detect",
            "domain_update",
        ]),
    ))
    .expect("No se pudo generar la configuración de Kubo");
}
