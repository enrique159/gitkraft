#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

mod git;
mod repository;

use repository::{
    apply_hunk, blame_file, choose_conflict_side, clear_recent_repositories, clone_repository,
    close_repository, collaboration_state, compare_revisions, create_commit, create_worktree,
    discard_worktree_change, execute_operation, get_app_settings, get_commit, get_conflict,
    get_diff, get_stash, get_status, initialize_repository, list_commits, list_file_history,
    list_reflog, list_stashes, list_worktrees, mark_resolved, open_recent_repository,
    open_repository, open_worktree, preview_exchange, remove_recent_repository, remove_worktree,
    review_operation, save_resolution, search_history, set_global_identity,
    set_remember_repositories, set_shortcut, stage_files, unstage_files, update_collaboration,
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
            set_shortcut,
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
            discard_worktree_change,
            apply_hunk,
            choose_conflict_side,
            list_stashes,
            get_stash,
            review_operation,
            execute_operation,
            get_conflict,
            save_resolution,
            mark_resolved,
            clone_repository,
            collaboration_state,
            update_collaboration,
            preview_exchange,
            search_history,
            compare_revisions,
            list_reflog,
            list_worktrees,
            create_worktree,
            list_file_history,
            blame_file,
            open_worktree,
            remove_worktree,
            create_commit
        ])
        .run(tauri::generate_context!())
        .expect("could not launch GitKraft");
}
