mod diff;
mod history;
mod process;
mod scope;
mod status;
#[cfg(test)]
mod tests;

use process::{Git, Output};
use scope::Scope;
use serde::Serialize;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use tauri::{State, Window};
use tokio::sync::{Mutex, Semaphore};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Error {
    GitUnavailable,
    GitFailed,
    GitTimeout,
    NotRepository,
    BareRepository,
    RepositoryUnavailable,
    ScopeChanged,
    InvalidSession,
    InvalidRequest,
    StateChanged,
    LimitReached,
    Cancelled,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    id: String,
    name: String,
    root: String,
}

type StatusSnapshot = (String, Vec<status::LocalFile>);

pub struct Session {
    id: String,
    scope: Scope,
    git: Git,
    serial: AtomicU64,
    status: Mutex<Option<StatusSnapshot>>,
    history: Mutex<Option<history::Query>>,
    commit: Mutex<Option<history::CommitSnapshot>>,
}

impl Session {
    fn next_id(&self) -> String {
        self.serial.fetch_add(1, Ordering::Relaxed).to_string()
    }

    async fn open(id: String, scope: Scope, slots: Arc<Semaphore>) -> Result<Self, Error> {
        let session = Self {
            id,
            scope,
            git: Git::new(slots),
            serial: AtomicU64::new(1),
            status: Mutex::new(None),
            history: Mutex::new(None),
            commit: Mutex::new(None),
        };
        session.validate().await?;
        let bare = session
            .git
            .run(
                &session.scope.root,
                &["rev-parse", "--is-bare-repository"],
                32,
                false,
            )
            .await?
            .complete()?;
        if bare == b"true\n" {
            return Err(Error::BareRepository);
        }
        for (option, expected) in [
            ("--show-toplevel", &session.scope.root),
            ("--absolute-git-dir", &session.scope.git_dir),
            ("--git-common-dir", &session.scope.common_dir),
        ] {
            let result = session
                .git
                .run(
                    &session.scope.root,
                    &["rev-parse", "--path-format=absolute", option],
                    65_536,
                    false,
                )
                .await?
                .complete()?;
            let path = native_path(result.strip_suffix(b"\n").ok_or(Error::GitFailed)?)?;
            let actual = tauri::async_runtime::spawn_blocking(move || path.canonicalize())
                .await
                .map_err(|_| Error::RepositoryUnavailable)?
                .map_err(|_| Error::RepositoryUnavailable)?;
            if &actual != expected {
                return Err(Error::ScopeChanged);
            }
        }
        Ok(session)
    }

    async fn validate(&self) -> Result<(), Error> {
        let scope = self.scope.clone();
        tauri::async_runtime::spawn_blocking(move || scope.validate())
            .await
            .map_err(|_| Error::RepositoryUnavailable)?
    }

    async fn run<S: AsRef<OsStr>>(&self, args: &[S], limit: usize) -> Result<Output, Error> {
        self.validate().await?;
        self.git.run(&self.scope.root, args, limit, true).await
    }
}

pub struct Repositories {
    opening: Mutex<()>,
    active: Mutex<Option<Arc<Session>>>,
    serial: AtomicU64,
    slots: Arc<Semaphore>,
}

impl Default for Repositories {
    fn default() -> Self {
        Self {
            opening: Mutex::new(()),
            active: Mutex::new(None),
            serial: AtomicU64::new(1),
            slots: Arc::new(Semaphore::new(2)),
        }
    }
}

fn authorize(window: &Window) -> Result<(), Error> {
    (window.label() == "main")
        .then_some(())
        .ok_or(Error::InvalidSession)
}

impl Repositories {
    async fn session(&self, window: &Window, id: &str) -> Result<Arc<Session>, Error> {
        authorize(window)?;
        self.active
            .lock()
            .await
            .as_ref()
            .filter(|session| session.id == id)
            .cloned()
            .ok_or(Error::InvalidSession)
    }
}

#[tauri::command]
pub async fn open_repository(
    window: Window,
    repos: State<'_, Repositories>,
) -> Result<Option<Repository>, Error> {
    authorize(&window)?;
    let _opening = repos.opening.try_lock().map_err(|_| Error::Cancelled)?;
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Abrir repositorio")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let selected = folder.path().to_owned();
    let scope = tauri::async_runtime::spawn_blocking(move || Scope::inspect(selected))
        .await
        .map_err(|_| Error::RepositoryUnavailable)??;
    let mut description = format!("Raíz del repositorio\n{}", visible(&scope.root));
    if scope.selected != scope.root {
        description.push_str(&format!(
            "\n\nCarpeta seleccionada\n{}",
            visible(&scope.selected)
        ));
    }
    description.push_str(&format!("\n\nDirectorio Git\n{}", visible(&scope.git_dir)));
    if scope.common_dir != scope.git_dir {
        description.push_str(&format!(
            "\n\nMetadatos compartidos\n{}",
            visible(&scope.common_dir)
        ));
    }
    description.push_str("\n\nAbre este repositorio solo si confías en su procedencia. La configuración de Git puede ejecutar herramientas externas.");
    let result = rfd::AsyncMessageDialog::new()
        .set_parent(&window)
        .set_title("¿Confías en este repositorio?")
        .set_description(description)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            "Confiar y abrir".into(),
            "Cancelar".into(),
        ))
        .show()
        .await;
    if !matches!(result, rfd::MessageDialogResult::Custom(ref label) if label == "Confiar y abrir")
    {
        return Ok(None);
    }
    let id = repos.serial.fetch_add(1, Ordering::Relaxed).to_string();
    let session = Session::open(id.clone(), scope, repos.slots.clone()).await?;
    let root = &session.scope.root;
    let name = visible(Path::new(root.file_name().unwrap_or(root.as_os_str())));
    let root = visible(root);
    if let Some(previous) = repos.active.lock().await.replace(Arc::new(session)) {
        previous.git.close();
    }
    Ok(Some(Repository { id, name, root }))
}

#[tauri::command]
pub async fn close_repository(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
) -> Result<(), Error> {
    authorize(&window)?;
    let mut active = repos.active.lock().await;
    if active.as_ref().is_some_and(|session| session.id == repo_id) {
        if let Some(session) = active.take() {
            session.git.close();
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn get_status(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
) -> Result<status::Status, Error> {
    status::read(&*repos.session(&window, &repo_id).await?).await
}

#[tauri::command]
pub async fn list_commits(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    cursor: Option<String>,
    known_version: Option<String>,
) -> Result<history::Page, Error> {
    history::list(
        &*repos.session(&window, &repo_id).await?,
        cursor.as_deref(),
        known_version.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn get_commit(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    id: String,
    parent: Option<String>,
) -> Result<history::Commit, Error> {
    history::commit(
        &*repos.session(&window, &repo_id).await?,
        &id,
        parent.as_deref(),
    )
    .await
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffRequest {
    repo_id: String,
    side: diff::Side,
    version: String,
    file_id: usize,
    blocks: usize,
}

#[tauri::command]
pub async fn get_diff(
    window: Window,
    repos: State<'_, Repositories>,
    request: DiffRequest,
) -> Result<diff::Diff, Error> {
    diff::read(
        &*repos.session(&window, &request.repo_id).await?,
        request.side,
        &request.version,
        request.file_id,
        request.blocks,
    )
    .await
}

fn oid(bytes: &[u8]) -> Result<String, Error> {
    if matches!(bytes.len(), 40 | 64) && bytes.iter().all(u8::is_ascii_hexdigit) {
        Ok(String::from_utf8_lossy(bytes).into_owned())
    } else {
        Err(Error::InvalidRequest)
    }
}

fn native_path(bytes: &[u8]) -> Result<PathBuf, Error> {
    if bytes.is_empty() || bytes.contains(&0) {
        return Err(Error::InvalidRequest);
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(PathBuf::from(OsStr::from_bytes(bytes)))
    }
    #[cfg(windows)]
    {
        Ok(PathBuf::from(
            std::str::from_utf8(bytes).map_err(|_| Error::InvalidRequest)?,
        ))
    }
}

fn visible(path: &Path) -> String {
    label(path.as_os_str().as_encoded_bytes())
}

fn label(bytes: &[u8]) -> String {
    display(bytes, false)
}

fn text(bytes: &[u8]) -> String {
    display(bytes, true)
}

fn display(bytes: &[u8], multiline: bool) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for chunk in bytes.utf8_chunks() {
        for ch in chunk.valid().chars() {
            if multiline && matches!(ch, '\n' | '\t') {
                result.push(ch);
            } else if ch.is_control()
                || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            {
                let _ = write!(result, "\\u{{{:x}}}", ch as u32);
            } else if ch == '\\' && !multiline {
                result.push_str("\\\\");
            } else {
                result.push(ch);
            }
        }
        for byte in chunk.invalid() {
            let _ = write!(result, "\\x{byte:02x}");
        }
    }
    result
}
