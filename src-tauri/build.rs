fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "check_git",
        "open_repository",
        "initialize_repository",
        "get_app_settings",
        "set_remember_repositories",
        "set_global_identity",
        "remove_recent_repository",
        "clear_recent_repositories",
        "open_recent_repository",
        "close_repository",
        "get_status",
        "list_commits",
        "get_commit",
        "get_diff",
        "stage_files",
        "unstage_files",
        "create_commit",
        "clone_repository",
        "collaboration_state",
        "update_collaboration",
        "preview_exchange",
        "search_history",
        "compare_revisions",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("invalid Tauri build configuration");
}
