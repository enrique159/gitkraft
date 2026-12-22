#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod git;
mod repository;

use repository::{
    close_repository, get_commit, get_diff, get_status, list_commits, open_repository,
};

#[tauri::command]
async fn check_git() -> Result<git::GitInfo, git::GitError> {
    git::check().await
}

fn main() {
    tauri::Builder::default()
        .manage(repository::Repositories::default())
        .invoke_handler(tauri::generate_handler![
            check_git,
            open_repository,
            close_repository,
            get_status,
            list_commits,
            get_commit,
            get_diff
        ])
        .run(tauri::generate_context!())
        .expect("could not launch GitKraft");
}
