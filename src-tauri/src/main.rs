#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod git;

#[tauri::command]
async fn check_git() -> Result<git::GitInfo, git::GitError> {
    git::check().await
}

#[tauri::command]
async fn select_folder(window: tauri::Window) -> Option<String> {
    let folder = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Seleccionar carpeta")
        .pick_folder()
        .await?;

    // H0 only displays a label. No path is passed back as authority for later IPC.
    let path = folder.path();
    Some(
        path.file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned(),
    )
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![check_git, select_folder])
        .run(tauri::generate_context!())
        .expect("could not launch GitKraft");
}
