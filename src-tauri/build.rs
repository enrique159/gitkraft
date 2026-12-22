fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&["check_git", "select_folder"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("invalid Tauri build configuration");
}
