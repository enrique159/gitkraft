use super::{label, native_path, scope::trim_newline, Error, Repositories, Session};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{State, Window};

const PAGE_SIZE: usize = 100;
const READ_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, Deserialize)]
#[serde(
    tag = "source",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileContext {
    Status { version: String, file_id: usize },
    Commit { version: String, file_id: usize },
}

struct FileSource {
    base: String,
    path: Vec<u8>,
}

async fn file_source(session: &Session, context: &FileContext) -> Result<FileSource, Error> {
    match context {
        FileContext::Status { version, file_id } => {
            let status = session.status.lock().await;
            let snapshot = status
                .as_ref()
                .filter(|snapshot| snapshot.version == *version)
                .ok_or(Error::StateChanged)?;
            let base = snapshot.head.clone().ok_or(Error::NoChanges)?;
            let file = snapshot
                .files
                .iter()
                .find(|file| file.id == *file_id)
                .ok_or(Error::StateChanged)?;
            if file.untracked || file.conflict || file.submodule {
                return Err(Error::InvalidRequest);
            }
            if file.index == Some('A') {
                return Err(Error::NoChanges);
            }
            Ok(FileSource {
                base,
                path: file.original.clone().unwrap_or_else(|| file.raw.clone()),
            })
        }
        FileContext::Commit { version, file_id } => {
            let commit = session.commit.lock().await;
            let snapshot = commit
                .as_ref()
                .filter(|snapshot| snapshot.version == *version)
                .ok_or(Error::StateChanged)?;
            let file = snapshot
                .files
                .iter()
                .find(|file| file.id == *file_id)
                .ok_or(Error::StateChanged)?;
            Ok(FileSource {
                base: snapshot.id.clone(),
                path: file.raw.clone(),
            })
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHistoryPage {
    pub version: String,
    pub cursor: Option<String>,
    pub rows: Vec<super::history::CommitRow>,
}

pub struct FileHistorySnapshot {
    base: String,
    path: Vec<u8>,
    version: String,
    cursor: Option<String>,
    offset: usize,
}

pub async fn file_history(
    session: &Session,
    context: FileContext,
    cursor: Option<&str>,
) -> Result<FileHistoryPage, Error> {
    let source = file_source(session, &context).await?;
    let mut current = session.file_history.lock().await;
    if let Some(cursor) = cursor {
        if !current.as_ref().is_some_and(|snapshot| {
            snapshot.base == source.base
                && snapshot.path == source.path
                && snapshot.cursor.as_deref() == Some(cursor)
        }) {
            return Err(Error::StateChanged);
        }
    } else {
        *current = Some(FileHistorySnapshot {
            base: source.base.clone(),
            path: source.path.clone(),
            version: session.next_id(),
            cursor: None,
            offset: 0,
        });
    }
    let query = current.as_mut().ok_or(Error::StateChanged)?;
    let skip = format!("--skip={}", query.offset);
    let limit = format!("--max-count={}", PAGE_SIZE + 1);
    let mut command = super::process::args(&[
        "log",
        "--follow",
        "--topo-order",
        "--no-decorate",
        "--no-notes",
        "--no-show-signature",
        "--no-color",
        "--encoding=UTF-8",
        "-z",
        "--format=%H%x00%P%x00%an%x00%aI%x00%s",
        &skip,
        &limit,
        &source.base,
        "--",
    ]);
    command.push(native_path(&source.path)?.into_os_string());
    let data = session.run(&command, READ_LIMIT).await?.complete()?;
    let mut fields = super::history::NulFields::split_terminator_nul(data.as_slice());
    let mut rows = Vec::new();
    while let Some(id) = fields.next() {
        let mut next = || fields.next().ok_or(Error::GitFailed);
        let id = super::oid(id)?;
        let parents = super::history::parents(next()?)?;
        let author = label(next()?);
        let date = label(next()?);
        let subject = label(next()?);
        rows.push(super::history::CommitRow {
            id,
            parents,
            author,
            date,
            subject,
            refs: Vec::new(),
            shallow: false,
        });
    }
    let more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    query.offset += rows.len();
    query.cursor = more.then(|| session.next_id());
    Ok(FileHistoryPage {
        version: query.version.clone(),
        cursor: query.cursor.clone(),
        rows,
    })
}

#[tauri::command]
pub async fn list_file_history(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    context: FileContext,
    cursor: Option<String>,
) -> Result<FileHistoryPage, Error> {
    file_history(
        &*repos.session(&window, &repo_id).await?,
        context,
        cursor.as_deref(),
    )
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    pub id: String,
    pub line: usize,
    pub author: String,
    pub timestamp: i64,
    pub content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlamePage {
    pub lines: Vec<BlameLine>,
    pub truncated: bool,
}

#[tauri::command]
pub async fn blame_file(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    context: FileContext,
) -> Result<BlamePage, Error> {
    let session = repos.session(&window, &repo_id).await?;
    blame(&session, &context).await
}

pub async fn blame(session: &Session, context: &FileContext) -> Result<BlamePage, Error> {
    let source = file_source(session, context).await?;
    let mut command = super::process::args(&[
        "blame",
        "--line-porcelain",
        "--encoding=UTF-8",
        &source.base,
        "--",
    ]);
    command.push(native_path(&source.path)?.into_os_string());
    let output = session.run(&command, READ_LIMIT).await?;
    if output.code != Some(0) && !output.truncated {
        return Err(Error::GitFailed);
    }
    const MAX_LINES: usize = 2000;
    let mut lines = Vec::new();
    let mut commit = String::new();
    let mut number = 0;
    let mut author = String::new();
    let mut timestamp = 0;
    for raw in output.bytes.split(|byte| *byte == b'\n') {
        if raw.is_empty() {
            continue;
        }
        if raw.first() == Some(&b'\t') {
            if lines.len() >= MAX_LINES {
                break;
            }
            lines.push(BlameLine {
                id: commit.clone(),
                line: number,
                author: author.clone(),
                timestamp,
                content: super::text(&raw[1..]),
            });
            continue;
        }
        let mut fields = raw.split(|byte| *byte == b' ');
        if let (Some(id), Some(_original), Some(final_line)) =
            (fields.next(), fields.next(), fields.next())
        {
            if let Ok(id) = super::oid(id) {
                commit = id;
                number = std::str::from_utf8(final_line)
                    .ok()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
                author.clear();
                timestamp = 0;
                continue;
            }
        }
        if let Some(value) = raw.strip_prefix(b"author ") {
            author = label(value);
        } else if let Some(value) = raw.strip_prefix(b"author-time ") {
            timestamp = std::str::from_utf8(value)
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or_default();
        }
    }
    let truncated = output.truncated || lines.len() >= MAX_LINES;
    Ok(BlamePage { lines, truncated })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReflogEntry {
    pub id: String,
    pub reference: String,
    pub message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReflogPage {
    pub version: String,
    pub cursor: Option<String>,
    pub entries: Vec<ReflogEntry>,
}

pub struct ReflogSnapshot {
    fingerprint: Vec<u8>,
    version: String,
    cursor: Option<String>,
    offset: usize,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub id: usize,
    pub path: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub current: bool,
    pub clean: bool,
    pub locked: bool,
    pub available: bool,
    #[serde(skip)]
    raw_path: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeList {
    pub version: String,
    pub entries: Vec<Worktree>,
}

pub struct WorktreeSnapshot {
    version: String,
    entries: Vec<Worktree>,
}

async fn reflog_fingerprint(session: &Session) -> Result<Vec<u8>, Error> {
    let mut fingerprint = session
        .run(&["rev-parse", "--verify", "-q", "HEAD"], 128)
        .await?
        .bytes;
    let references = session
        .run(
            &[
                "for-each-ref",
                "--format=%(refname)%00%(objectname)",
                "refs/heads",
            ],
            READ_LIMIT,
        )
        .await?
        .complete()?;
    fingerprint.extend(references);
    Ok(fingerprint)
}

pub async fn reflog(session: &Session, cursor: Option<&str>) -> Result<ReflogPage, Error> {
    let fingerprint = reflog_fingerprint(session).await?;
    let mut current = session.reflog.lock().await;
    if let Some(cursor) = cursor {
        if !current.as_ref().is_some_and(|query| {
            query.fingerprint == fingerprint && query.cursor.as_deref() == Some(cursor)
        }) {
            return Err(Error::StateChanged);
        }
    } else {
        *current = Some(ReflogSnapshot {
            fingerprint,
            version: session.next_id(),
            cursor: None,
            offset: 0,
        });
    }
    let query = current.as_mut().ok_or(Error::StateChanged)?;
    let skip = format!("--skip={}", query.offset);
    let limit = format!("--max-count={}", PAGE_SIZE + 1);
    let bytes = session
        .run(
            &[
                "reflog",
                "show",
                "--all",
                "--format=%x00%H%x00%gD%x00%gs",
                &skip,
                &limit,
            ],
            READ_LIMIT,
        )
        .await?
        .complete()?;
    let mut fields = bytes
        .split(|byte| *byte == 0)
        .filter(|field| !field.is_empty());
    let mut entries = Vec::new();
    while let Some(id) = fields.next() {
        let reference = fields.next().ok_or(Error::GitFailed)?;
        let message = fields.next().ok_or(Error::GitFailed)?;
        let reference = label(trim_newline(reference));
        entries.push(ReflogEntry {
            id: super::oid(trim_newline(id))?,
            reference,
            message: label(trim_newline(message)),
        });
    }
    let more = entries.len() > PAGE_SIZE;
    entries.truncate(PAGE_SIZE);
    query.offset += entries.len();
    query.cursor = more.then(|| session.next_id());
    entries.retain(|entry| !entry.reference.starts_with("refs/remotes/"));
    Ok(ReflogPage {
        version: query.version.clone(),
        cursor: query.cursor.clone(),
        entries,
    })
}

#[tauri::command]
pub async fn list_reflog(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    cursor: Option<String>,
) -> Result<ReflogPage, Error> {
    reflog(&*repos.session(&window, &repo_id).await?, cursor.as_deref()).await
}

#[derive(Default)]
struct WorktreeRecord {
    path: Option<PathBuf>,
    branch: Option<String>,
    head: Option<String>,
    locked: bool,
    prunable: bool,
}

async fn worktree_entries(session: &Session) -> Result<Vec<Worktree>, Error> {
    let bytes = session
        .run(&["worktree", "list", "--porcelain", "-z"], READ_LIMIT)
        .await?
        .complete()?;
    let mut records = Vec::<WorktreeRecord>::new();
    let mut record = WorktreeRecord::default();
    for field in bytes
        .split(|byte| *byte == 0)
        .filter(|field| !field.is_empty())
    {
        if field == b"bare" {
            continue;
        }
        if let Some(value) = field.strip_prefix(b"worktree ") {
            if record.path.is_some() {
                records.push(record);
                record = WorktreeRecord::default();
            }
            record.path = Some(native_path(value)?);
        } else if let Some(value) = field.strip_prefix(b"HEAD ") {
            record.head = Some(super::oid(value)?);
        } else if let Some(value) = field.strip_prefix(b"branch ") {
            record.branch = Some(label(value));
        } else if field == b"locked" || field.starts_with(b"locked ") {
            record.locked = true;
        } else if field == b"prunable" || field.starts_with(b"prunable ") {
            record.prunable = true;
        } else if field == b"detached" {
            record.branch = Some("HEAD separado".into());
        }
    }
    if record.path.is_some() {
        records.push(record);
    }
    let mut entries = Vec::with_capacity(records.len());
    for (id, record) in records.into_iter().enumerate() {
        let path = record.path.ok_or(Error::GitFailed)?;
        let path_text = label(path.as_os_str().as_encoded_bytes());
        let current = path == session.scope.root;
        let scope = if path.is_dir() {
            super::Scope::inspect(path.clone()).ok()
        } else {
            None
        };
        let same_repository = scope
            .as_ref()
            .is_some_and(|scope| scope.common_dir == session.scope.common_dir);
        let clean = if same_repository {
            let root = scope
                .as_ref()
                .expect("verified worktree scope")
                .root
                .clone();
            let output = session
                .git
                .run(
                    &root,
                    &[
                        "status",
                        "--porcelain=v2",
                        "--untracked-files=all",
                        "--ignored=matching",
                        "-z",
                    ],
                    READ_LIMIT,
                    false,
                )
                .await?;
            output.code == Some(0) && output.bytes.is_empty() && !output.truncated
        } else {
            false
        };
        entries.push(Worktree {
            id,
            path: path_text,
            branch: record.branch,
            head: record.head,
            current,
            clean,
            locked: record.locked,
            available: same_repository && !record.prunable,
            raw_path: path,
        });
    }
    Ok(entries)
}

pub async fn worktrees(session: &Session) -> Result<WorktreeList, Error> {
    let entries = worktree_entries(session).await?;
    let version = session.next_id();
    *session.worktrees.lock().await = Some(WorktreeSnapshot {
        version: version.clone(),
        entries: entries.clone(),
    });
    Ok(WorktreeList { version, entries })
}

#[tauri::command]
pub async fn list_worktrees(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
) -> Result<WorktreeList, Error> {
    worktrees(&*repos.session(&window, &repo_id).await?).await
}

fn selected_worktree(entries: &[Worktree], id: usize) -> Result<PathBuf, Error> {
    entries
        .iter()
        .find(|entry| entry.id == id && entry.available && !entry.current)
        .map(|entry| entry.raw_path.clone())
        .ok_or(Error::StateChanged)
}

#[tauri::command]
pub async fn open_worktree(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, super::Preferences>,
    repo_id: String,
    version: String,
    worktree_id: usize,
) -> Result<super::Repository, Error> {
    let previous = repos.session(&window, &repo_id).await?;
    let snapshot = previous.worktrees.lock().await;
    let entries = snapshot
        .as_ref()
        .filter(|snapshot| snapshot.version == version)
        .ok_or(Error::StateChanged)?
        .entries
        .clone();
    drop(snapshot);
    let path = selected_worktree(&entries, worktree_id)?;
    let scope = tauri::async_runtime::spawn_blocking(move || super::Scope::inspect(path))
        .await
        .map_err(|_| Error::RepositoryUnavailable)??;
    if scope.common_dir != previous.scope.common_dir {
        return Err(Error::ScopeChanged);
    }
    let id = repos
        .serial
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .to_string();
    let mut session = super::Session::open(id.clone(), scope, repos.slots.clone()).await?;
    session.write = repos.write_for(&session.scope.common_dir).await;
    let name = label(
        session
            .scope
            .root
            .file_name()
            .unwrap_or(session.scope.root.as_os_str())
            .as_encoded_bytes(),
    );
    let root = label(session.scope.root.as_os_str().as_encoded_bytes());
    let _ = preferences.remember(&session).await;
    if let Some(old) = repos
        .active
        .lock()
        .await
        .replace(std::sync::Arc::new(session))
    {
        old.git.close();
    }
    Ok(super::Repository { id, name, root })
}

#[tauri::command]
pub async fn create_worktree(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    version: String,
    folder_name: String,
    branch_name: String,
) -> Result<Option<WorktreeList>, Error> {
    let session = repos.session(&window, &repo_id).await?;
    let snapshot = session.worktrees.lock().await;
    let entries = snapshot
        .as_ref()
        .filter(|snapshot| snapshot.version == version)
        .ok_or(Error::StateChanged)?
        .entries
        .clone();
    drop(snapshot);
    let folder_path = PathBuf::from(&folder_name);
    let mut components = folder_path.components();
    if folder_name.len() > 255
        || !matches!(components.next(), Some(std::path::Component::Normal(_)))
        || components.next().is_some()
    {
        return Err(Error::InvalidRequest);
    }
    let valid_branch = session
        .run(&["check-ref-format", "--branch", &branch_name], 4096)
        .await?;
    if branch_name.len() > 255 || valid_branch.code != Some(0) || valid_branch.truncated {
        return Err(Error::InvalidRequest);
    }
    if session
        .run(
            &[
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch_name}"),
            ],
            128,
        )
        .await?
        .code
        != Some(1)
    {
        return Err(Error::InvalidRequest);
    }
    let head = session
        .run(&["rev-parse", "--verify", "-q", "HEAD^{commit}"], 128)
        .await?;
    let head = if head.code == Some(0) {
        super::oid(trim_newline(&head.bytes))?
    } else {
        return Err(Error::NoChanges);
    };
    let Some(parent) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Ubicación de los worktrees")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let parent = parent.path().to_owned();
    let parent = tauri::async_runtime::spawn_blocking(move || parent.canonicalize())
        .await
        .map_err(|_| Error::RepositoryUnavailable)?
        .map_err(|_| Error::RepositoryUnavailable)?;
    if !parent.is_dir()
        || entries
            .iter()
            .any(|entry| parent.starts_with(&entry.raw_path))
    {
        return Err(Error::InvalidRequest);
    }
    if let Ok(scope) = super::Scope::inspect(parent.clone()) {
        if scope.common_dir == session.scope.common_dir {
            return Err(Error::InvalidRequest);
        }
    }
    let destination = parent.join(&folder_name);
    if destination.exists() || std::fs::symlink_metadata(&destination).is_ok() {
        return Err(Error::InvalidRequest);
    }
    let description = format!(
        "GitKraft creará una copia de trabajo en\n{}\n\nRama nueva\n{}\n\nCommit inicial\n{}",
        super::visible(&destination),
        branch_name,
        head
    );
    let confirmation = rfd::AsyncMessageDialog::new()
        .set_parent(&window)
        .set_title("¿Crear este worktree?")
        .set_description(description)
        .set_level(rfd::MessageLevel::Info)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            "Crear worktree".into(),
            "Cancelar".into(),
        ))
        .show()
        .await;
    if !matches!(confirmation, rfd::MessageDialogResult::Custom(ref label) if label == "Crear worktree")
    {
        return Ok(None);
    }
    let _guard = session.write.lock().await;
    let current = worktree_entries(&session).await?;
    let snapshot = session.worktrees.lock().await;
    if !snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.version == version && snapshot.entries == current)
    {
        return Err(Error::StateChanged);
    }
    drop(snapshot);
    let branch_exists = session
        .run(
            &[
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch_name}"),
            ],
            128,
        )
        .await?;
    if branch_exists.code != Some(1) {
        return Err(Error::StateChanged);
    }
    let current_parent = parent.canonicalize().map_err(|_| Error::ScopeChanged)?;
    if current_parent != parent {
        return Err(Error::ScopeChanged);
    }
    if destination.exists() || std::fs::symlink_metadata(&destination).is_ok() {
        return Err(Error::StateChanged);
    }
    let mut command = super::process::args(&["worktree", "add", "-b", &branch_name]);
    command.push(destination.as_os_str().to_owned());
    command.push(head.into());
    session.run(&command, READ_LIMIT).await?.complete()?;
    Ok(Some(worktrees(&session).await?))
}

#[tauri::command]
pub async fn remove_worktree(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    version: String,
    worktree_id: usize,
) -> Result<WorktreeList, Error> {
    let session = repos.session(&window, &repo_id).await?;
    remove_worktree_session(&session, &version, worktree_id).await
}

pub async fn remove_worktree_session(
    session: &Session,
    version: &str,
    worktree_id: usize,
) -> Result<WorktreeList, Error> {
    let _guard = session.write.lock().await;
    let selected = {
        let snapshot = session.worktrees.lock().await;
        let snapshot = snapshot
            .as_ref()
            .filter(|snapshot| snapshot.version == version)
            .ok_or(Error::StateChanged)?;
        selected_worktree(&snapshot.entries, worktree_id)?
    };
    let current = worktree_entries(session).await?;
    let old = session.worktrees.lock().await;
    if !old
        .as_ref()
        .is_some_and(|snapshot| snapshot.version == version && snapshot.entries == current)
    {
        return Err(Error::StateChanged);
    }
    drop(old);
    let scope = super::Scope::inspect(selected.clone())?;
    if scope.common_dir != session.scope.common_dir {
        return Err(Error::ScopeChanged);
    }
    let item = current
        .iter()
        .find(|item| item.id == worktree_id)
        .ok_or(Error::StateChanged)?;
    if item.locked || !item.clean || !item.available {
        return Err(Error::LocalChanges);
    }
    let mut command = super::process::args(&["worktree", "remove", "--"]);
    command.push(selected.as_os_str().to_owned());
    let output = session.run(&command, READ_LIMIT).await?;
    output.complete()?;
    worktrees(session).await
}
