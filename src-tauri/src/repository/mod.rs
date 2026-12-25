mod advanced;
mod collaboration;
mod conflicts;
mod diff;
mod history;
mod hunks;
mod operations;
mod stash;
pub use advanced::{
    blame_file, create_worktree, list_file_history, list_reflog, list_worktrees, open_worktree,
    remove_worktree,
};
pub use conflicts::{choose_conflict_side, get_conflict, mark_resolved, save_resolution};
pub use hunks::apply_hunk;
pub use operations::{execute_operation, review_operation};
pub use stash::{get_stash, list_stashes};
mod identity;
mod preferences;
mod process;
mod scope;
mod status;
#[cfg(test)]
mod tests;

use process::{Git, Output};
use scope::Scope;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Weak,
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
    AlreadyRepository,
    RepositoryUnavailable,
    ScopeChanged,
    InvalidSession,
    InvalidRequest,
    StateChanged,
    LimitReached,
    Cancelled,
    IndexLocked,
    IdentityRequired,
    InvalidIdentity,
    NothingToCommit,
    Conflict,
    LocalChanges,
    Paused,
    NoChanges,
    Collision,
    AuthRequired,
    RemoteFailed,
    PushRejected,
    Diverged,
    BranchBlocked,
    InvalidRemote,
    CloneDestinationNotEmpty,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    id: String,
    name: String,
    root: String,
}

pub struct StatusSnapshot {
    pub version: String,
    pub index_version: String,
    pub head: Option<String>,
    pub files: Vec<status::LocalFile>,
    pub index_bytes: Vec<u8>,
    branch: Option<String>,
    operation: Option<&'static str>,
}

pub struct Session {
    id: String,
    scope: Scope,
    git: Git,
    serial: AtomicU64,
    review: Mutex<Option<operations::Pending>>,
    stashes: Mutex<Option<stash::List>>,
    status: Mutex<Option<StatusSnapshot>>,
    hunks: Mutex<[Option<hunks::Review>; 2]>,
    pub write: Arc<Mutex<()>>,
    collaboration: Mutex<Option<collaboration::Snapshot>>,
    last_fetch: Mutex<collaboration::FetchTimes>,
    search: Mutex<Option<history::Search>>,
    comparison: Mutex<Option<history::CommitSnapshot>>,
    history: Mutex<Option<history::Query>>,
    commit: Mutex<Option<history::CommitSnapshot>>,
    reflog: Mutex<Option<advanced::ReflogSnapshot>>,
    worktrees: Mutex<Option<advanced::WorktreeSnapshot>>,
    file_history: Mutex<Option<advanced::FileHistorySnapshot>>,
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
            review: Mutex::default(),
            stashes: Mutex::default(),
            status: Mutex::new(None),
            hunks: Mutex::default(),
            write: Arc::new(Mutex::new(())),
            collaboration: Mutex::new(None),
            last_fetch: Mutex::default(),
            search: Mutex::new(None),
            comparison: Mutex::new(None),
            history: Mutex::new(None),
            commit: Mutex::new(None),
            reflog: Mutex::new(None),
            worktrees: Mutex::new(None),
            file_history: Mutex::new(None),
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
    writes: Mutex<BTreeMap<PathBuf, Weak<Mutex<()>>>>,
    active: Mutex<Option<Arc<Session>>>,
    serial: AtomicU64,
    slots: Arc<Semaphore>,
}

pub use collaboration::{
    clone_repository, collaboration_state, preview_exchange, update_collaboration,
};
pub use history::{compare_revisions, search_history};
pub use preferences::Preferences;

impl Default for Repositories {
    fn default() -> Self {
        Self {
            opening: Mutex::new(()),
            writes: Mutex::default(),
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
    async fn write_for(&self, common_dir: &Path) -> Arc<Mutex<()>> {
        let mut writes = self.writes.lock().await;
        writes.retain(|_, value| value.strong_count() != 0);
        if let Some(lock) = writes.get(common_dir).and_then(Weak::upgrade) {
            return lock;
        }
        let lock = Arc::new(Mutex::new(()));
        writes.insert(common_dir.to_owned(), Arc::downgrade(&lock));
        lock
    }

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
    preferences: State<'_, Preferences>,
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
    if !preferences.is_trusted(&scope).await {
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
    }
    let id = repos.serial.fetch_add(1, Ordering::Relaxed).to_string();
    let mut session = Session::open(id.clone(), scope, repos.slots.clone()).await?;
    session.write = repos.write_for(&session.scope.common_dir).await;
    let root = &session.scope.root;
    let name = visible(Path::new(root.file_name().unwrap_or(root.as_os_str())));
    let root = visible(root);
    if let Some(previous) = repos.active.lock().await.replace(Arc::new(session)) {
        previous.git.close();
    }
    if let Some(session) = repos.active.lock().await.as_ref() {
        let _ = preferences.remember(session).await;
    }
    Ok(Some(Repository { id, name, root }))
}

#[tauri::command]
pub async fn get_app_settings(
    window: Window,
    preferences: State<'_, Preferences>,
) -> Result<preferences::AppSettings, Error> {
    authorize(&window)?;
    Ok(preferences.settings().await)
}

#[tauri::command]
pub async fn set_remember_repositories(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, Preferences>,
    remember: bool,
    repo_id: Option<String>,
) -> Result<preferences::AppSettings, Error> {
    authorize(&window)?;
    let session = if remember {
        match repo_id {
            Some(id) => Some(repos.session(&window, &id).await?),
            None => None,
        }
    } else {
        None
    };
    preferences
        .set_remember(remember, session.as_deref())
        .await?;
    Ok(preferences.settings().await)
}

#[tauri::command]
pub async fn set_global_identity(
    window: Window,
    preferences: State<'_, Preferences>,
    name: String,
    email: String,
) -> Result<preferences::AppSettings, Error> {
    authorize(&window)?;
    preferences.set_identity(name, email).await
}

#[tauri::command]
pub async fn set_shortcut(
    window: Window,
    preferences: State<'_, Preferences>,
    action: String,
    shortcut: String,
) -> Result<preferences::AppSettings, Error> {
    authorize(&window)?;
    preferences.set_shortcut(action, shortcut).await
}

#[tauri::command]
pub async fn remove_recent_repository(
    window: Window,
    preferences: State<'_, Preferences>,
    id: usize,
) -> Result<preferences::AppSettings, Error> {
    authorize(&window)?;
    preferences.remove(id).await?;
    Ok(preferences.settings().await)
}

#[tauri::command]
pub async fn clear_recent_repositories(
    window: Window,
    preferences: State<'_, Preferences>,
) -> Result<preferences::AppSettings, Error> {
    authorize(&window)?;
    preferences.clear().await?;
    Ok(preferences.settings().await)
}

#[tauri::command]
pub async fn open_recent_repository(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, Preferences>,
    id: usize,
) -> Result<Option<Repository>, Error> {
    authorize(&window)?;
    let _opening = repos.opening.try_lock().map_err(|_| Error::Cancelled)?;
    let scope = preferences.scope(id).await?;
    if !preferences.is_trusted(&scope).await {
        let description = format!(
            "Raíz del repositorio\n{}\n\nDirectorio Git\n{}\n\nAbre este repositorio solo si confías en su procedencia. La configuración de Git puede ejecutar herramientas externas.",
            visible(&scope.root),
            visible(&scope.git_dir)
        );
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
    }
    let id = repos.serial.fetch_add(1, Ordering::Relaxed).to_string();
    let mut session = Session::open(id.clone(), scope, repos.slots.clone()).await?;
    session.write = repos.write_for(&session.scope.common_dir).await;
    let name = visible(Path::new(
        session
            .scope
            .root
            .file_name()
            .unwrap_or(session.scope.root.as_os_str()),
    ));
    let root = visible(&session.scope.root);
    if let Some(previous) = repos.active.lock().await.replace(Arc::new(session)) {
        previous.git.close();
    }
    if let Some(session) = repos.active.lock().await.as_ref() {
        let _ = preferences.remember(session).await;
    }
    Ok(Some(Repository { id, name, root }))
}

#[tauri::command]
pub async fn initialize_repository(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, Preferences>,
    branch_name: String,
) -> Result<Option<Repository>, Error> {
    authorize(&window)?;
    let _opening = repos.opening.try_lock().map_err(|_| Error::Cancelled)?;
    if branch_name.is_empty() || branch_name.len() > 255 {
        return Err(Error::InvalidRequest);
    }
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Inicializar repositorio")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let selected = folder.path().to_owned();
    let selected = tauri::async_runtime::spawn_blocking(move || selected.canonicalize())
        .await
        .map_err(|_| Error::RepositoryUnavailable)?
        .map_err(|_| Error::RepositoryUnavailable)?;
    match Scope::inspect(selected.clone()) {
        Ok(_) => return Err(Error::AlreadyRepository),
        Err(Error::NotRepository) => {}
        Err(error) => return Err(error),
    }
    if std::fs::symlink_metadata(selected.join(".git")).is_ok() {
        return Err(Error::AlreadyRepository);
    }
    let description = format!(
        "Se añadirá la carpeta .git a esta ubicación. Los archivos existentes se conservarán.\n\nCarpeta\n{}\n\nRama inicial\n{}",
        visible(&selected),
        branch_name
    );
    let result = rfd::AsyncMessageDialog::new()
        .set_parent(&window)
        .set_title("¿Inicializar este repositorio?")
        .set_description(description)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            "Inicializar repositorio".into(),
            "Cancelar".into(),
        ))
        .show()
        .await;
    if !matches!(result, rfd::MessageDialogResult::Custom(ref label) if label == "Inicializar repositorio")
    {
        return Ok(None);
    }
    let validator = Git::new(repos.slots.clone());
    initialize_git(&validator, &selected, &branch_name).await?;
    let scope = Scope::inspect(selected)?;
    let id = repos.serial.fetch_add(1, Ordering::Relaxed).to_string();
    let mut session = Session::open(id.clone(), scope, repos.slots.clone()).await?;
    session.write = repos.write_for(&session.scope.common_dir).await;
    let name = visible(Path::new(
        session
            .scope
            .root
            .file_name()
            .unwrap_or(session.scope.root.as_os_str()),
    ));
    let root = visible(&session.scope.root);
    if let Some(previous) = repos.active.lock().await.replace(Arc::new(session)) {
        previous.git.close();
    }
    if let Some(session) = repos.active.lock().await.as_ref() {
        let _ = preferences.remember(session).await;
    }
    Ok(Some(Repository { id, name, root }))
}

async fn initialize_git(git: &Git, selected: &Path, branch_name: &str) -> Result<(), Error> {
    if branch_name.is_empty() || branch_name.len() > 255 {
        return Err(Error::InvalidRequest);
    }
    if !selected.is_dir()
        || !selected
            .canonicalize()
            .is_ok_and(|canonical| canonical == selected)
    {
        return Err(Error::RepositoryUnavailable);
    }
    let valid = git
        .run(
            selected,
            &["check-ref-format", "--branch", branch_name],
            1024,
            false,
        )
        .await?;
    if valid.code != Some(0) || valid.truncated {
        return Err(Error::InvalidRequest);
    }
    let branch_option = format!("--initial-branch={branch_name}");
    let output = git
        .run_input(
            selected,
            &["init", "--template=", branch_option.as_str(), "."],
            &[],
            1024,
            false,
        )
        .await?;
    check_write(output)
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
    anchor: Option<String>,
) -> Result<history::Page, Error> {
    let session = repos.session(&window, &repo_id).await?;
    if let Some(anchor) = anchor.as_deref() {
        history::graph(
            &session,
            cursor.as_deref(),
            known_version.as_deref(),
            Some(anchor),
        )
        .await
    } else {
        history::list(&session, cursor.as_deref(), known_version.as_deref()).await
    }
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
    offset: Option<u64>,
}

#[tauri::command]
pub async fn get_diff(
    window: Window,
    repos: State<'_, Repositories>,
    request: DiffRequest,
) -> Result<diff::Diff, Error> {
    diff::page(
        &*repos.session(&window, &request.repo_id).await?,
        request.side,
        &request.version,
        request.file_id,
        request.blocks,
        request.offset.unwrap_or_default(),
    )
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileSelection {
    file_id: usize,
    revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMutationRequest {
    repo_id: String,
    expected_version: String,
    files: Vec<FileSelection>,
}

#[tauri::command]
pub async fn stage_files(
    window: Window,
    repos: State<'_, Repositories>,
    request: FileMutationRequest,
) -> Result<status::Status, Error> {
    let session = repos.session(&window, &request.repo_id).await?;
    mutate_files(&session, request, true).await
}

#[tauri::command]
pub async fn unstage_files(
    window: Window,
    repos: State<'_, Repositories>,
    request: FileMutationRequest,
) -> Result<status::Status, Error> {
    let session = repos.session(&window, &request.repo_id).await?;
    mutate_files(&session, request, false).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardWorktreeRequest {
    repo_id: String,
    expected_version: String,
    file_id: usize,
    revision: String,
}

#[tauri::command]
pub async fn discard_worktree_change(
    window: Window,
    repos: State<'_, Repositories>,
    request: DiscardWorktreeRequest,
) -> Result<status::Status, Error> {
    let session = repos.session(&window, &request.repo_id).await?;
    discard_worktree(&session, request).await
}

async fn discard_worktree(
    session: &Session,
    request: DiscardWorktreeRequest,
) -> Result<status::Status, Error> {
    if request.revision.is_empty() {
        return Err(Error::InvalidRequest);
    }
    let _write = session.write.lock().await;
    let (previous, previous_index, previous_head) = {
        let snapshot = session.status.lock().await;
        let snapshot = snapshot
            .as_ref()
            .filter(|snapshot| snapshot.version == request.expected_version)
            .ok_or(Error::StateChanged)?;
        (
            snapshot.files.clone(),
            snapshot.index_version.clone(),
            snapshot.head.clone(),
        )
    };
    let current = status::read_locked(session).await?;
    if current.index_version != previous_index || current.head != previous_head {
        return Err(Error::StateChanged);
    }
    if current.operation.is_some() {
        return Err(Error::Conflict);
    }
    let old = previous.get(request.file_id).ok_or(Error::InvalidRequest)?;
    let file = current
        .files
        .get(request.file_id)
        .filter(|file| same_file_state(old, file))
        .ok_or(Error::StateChanged)?;
    if file.conflict {
        return Err(Error::Conflict);
    }
    if file.untracked || file.submodule || file.original.is_some() || file.worktree.is_none() {
        return Err(Error::InvalidRequest);
    }
    if diff::worktree_revision(session, &file.raw, None).await? != request.revision {
        return Err(Error::StateChanged);
    }
    let mut arguments = process::args(&["restore", "--worktree", "--"]);
    arguments.push(native_path(&file.raw)?.into_os_string());
    session.validate().await?;
    check_write(
        session
            .git
            .run_input(&session.scope.root, &arguments, &[], 1024, true)
            .await?,
    )?;
    status::read_locked(session).await
}

async fn mutate_files(
    session: &Session,
    request: FileMutationRequest,
    stage: bool,
) -> Result<status::Status, Error> {
    if request.files.is_empty() || request.files.len() > 100 {
        return Err(Error::InvalidRequest);
    }
    let _write = session.write.lock().await;
    let (previous, previous_index, previous_head) = {
        let snapshot = session.status.lock().await;
        let snapshot = snapshot
            .as_ref()
            .filter(|snapshot| snapshot.version == request.expected_version)
            .ok_or(Error::StateChanged)?;
        (
            snapshot.files.clone(),
            snapshot.index_version.clone(),
            snapshot.head.clone(),
        )
    };
    let current = status::read_locked(session).await?;
    if current.index_version != previous_index || current.head != previous_head {
        return Err(Error::StateChanged);
    }
    let mut paths = Vec::with_capacity(request.files.len());
    let mut seen = std::collections::HashSet::new();
    for selection in &request.files {
        if !seen.insert(selection.file_id) {
            return Err(Error::InvalidRequest);
        }
        let old = previous
            .get(selection.file_id)
            .ok_or(Error::InvalidRequest)?;
        let now = current
            .files
            .get(selection.file_id)
            .filter(|file| same_file_state(old, file))
            .ok_or(Error::StateChanged)?;
        if now.conflict || now.submodule {
            return Err(if now.conflict {
                Error::Conflict
            } else {
                Error::InvalidRequest
            });
        }
        if stage {
            if now.worktree.is_none() && !now.untracked {
                return Err(Error::StateChanged);
            }
        } else if now.index.is_none() {
            return Err(Error::StateChanged);
        }
        if stage || now.worktree.is_some() {
            let expected = selection.revision.as_deref().ok_or(Error::StateChanged)?;
            if diff::worktree_revision(session, &now.raw, now.original.as_deref()).await?
                != expected
            {
                return Err(Error::StateChanged);
            }
        }
        paths.push(native_path(&now.raw)?.into_os_string());
        if let Some(original) = &now.original {
            paths.push(native_path(original)?.into_os_string());
        }
    }
    let mut arguments = if stage {
        vec![OsString::from("add")]
    } else if current.head.is_some() {
        vec![OsString::from("reset"), OsString::from("--quiet")]
    } else {
        vec![
            OsString::from("rm"),
            OsString::from("--cached"),
            OsString::from("--force"),
            OsString::from("--ignore-unmatch"),
        ]
    };
    arguments.push(OsString::from("--"));
    arguments.extend(paths);
    session.validate().await?;
    let output = session
        .git
        .run_input(&session.scope.root, &arguments, &[], 1024, true)
        .await?;
    check_write(output)?;
    status::read_locked(session).await
}

fn same_file_state(left: &status::LocalFile, right: &status::LocalFile) -> bool {
    left.raw == right.raw
        && left.original == right.original
        && left.index == right.index
        && left.worktree == right.worktree
        && left.conflict == right.conflict
        && left.untracked == right.untracked
        && left.submodule == right.submodule
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRequest {
    repo_id: String,
    expected_head: Option<String>,
    expected_index_version: String,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    commit_id: String,
    status: status::Status,
}

#[tauri::command]
pub async fn create_commit(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, Preferences>,
    request: CommitRequest,
) -> Result<CommitResult, Error> {
    if request.message.trim().is_empty()
        || request.message.len() > 64 * 1024
        || request.message.contains('\0')
    {
        return Err(Error::InvalidRequest);
    }
    let session = repos.session(&window, &request.repo_id).await?;
    let identity = preferences.identity().await;
    create_commit_session(&session, request, &identity).await
}

async fn create_commit_session(
    session: &Session,
    request: CommitRequest,
    identity: &identity::Identity,
) -> Result<CommitResult, Error> {
    let _write = session.write.lock().await;
    let current = status::read_locked(session).await?;
    if current.head != request.expected_head
        || current.index_version != request.expected_index_version
    {
        return Err(Error::StateChanged);
    }
    if current.operation.is_some() || current.files.iter().any(|file| file.conflict) {
        return Err(Error::Conflict);
    }
    if !current.files.iter().any(|file| file.index.is_some()) {
        return Err(Error::NothingToCommit);
    }
    if !identity::complete(identity) {
        return Err(Error::IdentityRequired);
    }
    let name = format!(
        "user.name={}",
        identity.name.as_deref().ok_or(Error::IdentityRequired)?
    );
    let email = format!(
        "user.email={}",
        identity.email.as_deref().ok_or(Error::IdentityRequired)?
    );
    let arguments = [
        "-c",
        "user.useConfigOnly=true",
        "-c",
        name.as_str(),
        "-c",
        email.as_str(),
        "commit",
        "--file",
        "-",
    ];
    session.validate().await?;
    let output = session
        .git
        .run_input(
            &session.scope.root,
            &arguments,
            request.message.as_bytes(),
            16 * 1024,
            true,
        )
        .await?;
    check_write(output)?;
    let id = session
        .run(&["rev-parse", "--verify", "HEAD"], 128)
        .await?
        .complete()?;
    let commit_id = oid(id.strip_suffix(b"\n").ok_or(Error::GitFailed)?)?;
    let status = status::read_locked(session).await?;
    Ok(CommitResult { commit_id, status })
}

fn check_write(output: Output) -> Result<(), Error> {
    if output.code == Some(0) {
        return Ok(());
    }
    if output.truncated {
        return Err(Error::LimitReached);
    }
    let diagnostic = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    if diagnostic.contains("index.lock") || diagnostic.contains("unable to create") {
        Err(Error::IndexLocked)
    } else if diagnostic.contains("unmerged") || diagnostic.contains("resolve the current index") {
        Err(Error::Conflict)
    } else {
        Err(Error::GitFailed)
    }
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
