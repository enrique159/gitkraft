#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

mod git;
mod repository;

use repository::{
    clear_recent_repositories, clone_repository, close_repository, collaboration_state,
    compare_revisions, create_commit, get_app_settings, get_commit, get_diff, get_status,
    initialize_repository, list_commits, open_recent_repository, open_repository, preview_exchange,
    remove_recent_repository, search_history, set_global_identity, set_remember_repositories,
    stage_files, unstage_files, update_collaboration,
};

#[tauri::command]
async fn check_git() -> Result<git::GitInfo, git::GitError> {
    git::check().await
}

fn main() {
    tauri::Builder::default()
        .manage(repository::Repositories::default())
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("preferences.json");
            app.manage(repository::Preferences::load(path));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_git,
            open_repository,
            initialize_repository,
            get_app_settings,
            set_remember_repositories,
            set_global_identity,
            remove_recent_repository,
            clear_recent_repositories,
            open_recent_repository,
            close_repository,
            get_status,
            list_commits,
            get_commit,
            get_diff,
            stage_files,
            unstage_files,
            clone_repository,
            collaboration_state,
            update_collaboration,
            preview_exchange,
            search_history,
            compare_revisions,
            create_commit
        ])
        .run(tauri::generate_context!())
        .expect("could not launch GitKraft");
}
