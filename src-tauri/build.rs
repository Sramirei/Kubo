fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["inspect_environment"])),
    )
    .expect("No se pudo generar la configuración de Kubo");
}
