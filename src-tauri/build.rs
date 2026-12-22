fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "check_git",
        "open_repository",
        "close_repository",
        "get_status",
        "list_commits",
        "get_commit",
        "get_diff",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("invalid Tauri build configuration");
}
