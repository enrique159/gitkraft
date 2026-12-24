use super::{diff, native_path, oid, operations, status, text, Error, Repositories, Session};
use serde::{Deserialize, Serialize};
use std::{fs, path::Component};
use tauri::{State, Window};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictSide {
    pub mode: String,
    pub object_id: String,
    pub content: String,
    pub binary: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictView {
    pub version: String,
    pub file_id: usize,
    pub path: String,
    pub kind: String,
    pub base: Option<ConflictSide>,
    pub ours: Option<ConflictSide>,
    pub theirs: Option<ConflictSide>,
    pub result: String,
    pub result_revision: String,
}

struct Stages(Vec<(u8, String, String)>);

fn stages(data: &[u8], path: &[u8]) -> Result<Stages, Error> {
    let mut out = Vec::new();
    for row in data.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let tab = row
            .iter()
            .position(|b| *b == b'\t')
            .ok_or(Error::GitFailed)?;
        if &row[tab + 1..] != path {
            continue;
        }
        let mut fields = row[..tab].split(|b| *b == b' ');
        let mode = String::from_utf8(fields.next().ok_or(Error::GitFailed)?.to_vec())
            .map_err(|_| Error::GitFailed)?;
        let id = oid(fields.next().ok_or(Error::GitFailed)?)?;
        let stage = String::from_utf8(fields.next().ok_or(Error::GitFailed)?.to_vec())
            .map_err(|_| Error::GitFailed)?
            .parse::<u8>()
            .map_err(|_| Error::GitFailed)?;
        out.push((stage, mode, id));
    }
    Ok(Stages(out))
}

impl Stages {
    async fn side(&self, s: &Session, stage: u8) -> Result<Option<ConflictSide>, Error> {
        let Some((_, mode, id)) = self.0.iter().find(|(number, _, _)| *number == stage) else {
            return Ok(None);
        };
        let output = s.run(&["cat-file", "blob", id], 4 * 1024 * 1024).await?;
        if output.truncated {
            return Err(Error::LimitReached);
        }
        let binary = output.bytes.iter().take(8000).any(|b| *b == 0);
        Ok(Some(ConflictSide {
            mode: mode.clone(),
            object_id: id.clone(),
            content: text(&output.bytes),
            binary,
        }))
    }
}

#[tauri::command]
pub async fn get_conflict(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    version: String,
    file_id: usize,
) -> Result<ConflictView, Error> {
    let s = repos.session(&window, &repo_id).await?;
    let _guard = s.write.lock().await;
    inspect(&s, &version, file_id).await
}

pub async fn inspect(s: &Session, version: &str, file_id: usize) -> Result<ConflictView, Error> {
    let state = operations::checked(s, version).await?;
    let file = state
        .files
        .get(file_id)
        .filter(|f| f.conflict && !f.submodule)
        .ok_or(Error::InvalidRequest)?;
    let unmerged = s
        .run(&["ls-files", "--unmerged", "-z"], 4 * 1024 * 1024)
        .await?
        .complete()?;
    let stages = stages(&unmerged, &file.raw)?;
    let result_revision = diff::worktree_revision(s, &file.raw, None).await?;
    let relative = native_path(&file.raw)?;
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(Error::InvalidRequest);
    }
    let result_path = s.scope.root.join(relative);
    let result_bytes = match fs::symlink_metadata(&result_path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(Error::InvalidRequest)
        }
        Ok(metadata) if metadata.len() > 4 * 1024 * 1024 => return Err(Error::LimitReached),
        Ok(_) => fs::read(&result_path).map_err(|_| Error::RepositoryUnavailable)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(_) => return Err(Error::RepositoryUnavailable),
    };
    if diff::worktree_revision(s, &file.raw, None).await? != result_revision {
        return Err(Error::StateChanged);
    }
    let result_binary = result_bytes.iter().take(8000).any(|byte| *byte == 0);
    let base = stages.side(s, 1).await?;
    let ours = stages.side(s, 2).await?;
    let theirs = stages.side(s, 3).await?;
    let binary = [base.as_ref(), ours.as_ref(), theirs.as_ref()]
        .into_iter()
        .flatten()
        .any(|side| side.binary || !matches!(side.mode.as_str(), "100644" | "100755"));
    Ok(ConflictView {
        version: version.into(),
        file_id,
        path: file.path.clone(),
        kind: if binary || result_binary {
            "binary"
        } else {
            "text"
        }
        .into(),
        base,
        ours,
        theirs,
        result: text(&result_bytes),
        result_revision,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionRequest {
    pub(crate) repo_id: String,
    pub(crate) expected_version: String,
    pub(crate) file_id: usize,
    pub(crate) expected_revision: String,
    pub(crate) content: String,
}

#[tauri::command]
pub async fn save_resolution(
    window: Window,
    repos: State<'_, Repositories>,
    request: ResolutionRequest,
) -> Result<status::Status, Error> {
    let s = repos.session(&window, &request.repo_id).await?;
    let _guard = s.write.lock().await;
    save_locked(&s, &request).await
}

pub async fn save_locked(
    s: &Session,
    request: &ResolutionRequest,
) -> Result<status::Status, Error> {
    if request.content.len() > 4 * 1024 * 1024 || request.content.contains('\0') {
        return Err(Error::InvalidRequest);
    }
    let current = operations::checked(s, &request.expected_version).await?;
    let old = current
        .files
        .get(request.file_id)
        .cloned()
        .ok_or(Error::StateChanged)?;
    if !old.conflict || old.submodule {
        return Err(Error::InvalidRequest);
    }
    if diff::worktree_revision(s, &old.raw, None).await? != request.expected_revision {
        return Err(Error::StateChanged);
    }
    let relative = native_path(&old.raw)?;
    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(Error::InvalidRequest);
    }
    let path = s.scope.root.join(&relative);
    let parent = path.parent().ok_or(Error::InvalidRequest)?;
    if parent.canonicalize().ok().as_deref() != Some(parent) {
        return Err(Error::ScopeChanged);
    }
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(Error::InvalidRequest);
    }
    fs::write(&path, request.content.as_bytes()).map_err(|_| Error::RepositoryUnavailable)?;
    status::read_locked(s).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChooseRequest {
    pub(crate) repo_id: String,
    pub(crate) expected_version: String,
    pub(crate) file_id: usize,
    pub(crate) expected_revision: String,
    pub(crate) side: String,
}

#[tauri::command]
pub async fn choose_conflict_side(
    window: Window,
    repos: State<'_, Repositories>,
    request: ChooseRequest,
) -> Result<status::Status, Error> {
    let s = repos.session(&window, &request.repo_id).await?;
    let _guard = s.write.lock().await;
    choose_locked(&s, &request).await
}

pub async fn choose_locked(s: &Session, request: &ChooseRequest) -> Result<status::Status, Error> {
    if !matches!(request.side.as_str(), "ours" | "theirs") {
        return Err(Error::InvalidRequest);
    }
    let current = operations::checked(s, &request.expected_version).await?;
    let file = current
        .files
        .get(request.file_id)
        .ok_or(Error::StateChanged)?;
    if !file.conflict || file.submodule {
        return Err(Error::InvalidRequest);
    }
    if diff::worktree_revision(s, &file.raw, None).await? != request.expected_revision {
        return Err(Error::StateChanged);
    }
    let path = native_path(&file.raw)?;
    if !path
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(Error::InvalidRequest);
    }
    let absolute = s.scope.root.join(&path);
    let parent = absolute.parent().ok_or(Error::InvalidRequest)?;
    if parent.canonicalize().ok().as_deref() != Some(parent) {
        return Err(Error::ScopeChanged);
    }
    let index = s
        .run(&["ls-files", "--unmerged", "-z"], 4 * 1024 * 1024)
        .await?
        .complete()?;
    let stage = if request.side == "ours" { 2 } else { 3 };
    let available = stages(&index, &file.raw)?
        .0
        .iter()
        .any(|(number, _, _)| *number == stage);
    if available {
        let mut command = vec![std::ffi::OsString::from("checkout")];
        command.push(format!("--{}", request.side).into());
        command.push("--".into());
        command.push(path.into_os_string());
        s.validate().await?;
        super::check_write(s.git.write(&s.scope.root, &command, &[]).await?)?;
    } else if let Ok(metadata) = fs::symlink_metadata(&absolute) {
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(Error::InvalidRequest);
        }
        fs::remove_file(&absolute).map_err(|_| Error::RepositoryUnavailable)?;
    }
    status::read_locked(s).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkRequest {
    pub(crate) repo_id: String,
    pub(crate) expected_version: String,
    pub(crate) file_id: usize,
    pub(crate) expected_revision: String,
    pub(crate) deleted: bool,
}

#[tauri::command]
pub async fn mark_resolved(
    window: Window,
    repos: State<'_, Repositories>,
    request: MarkRequest,
) -> Result<status::Status, Error> {
    let s = repos.session(&window, &request.repo_id).await?;
    let _guard = s.write.lock().await;
    mark_locked(&s, &request).await
}

pub async fn mark_locked(s: &Session, request: &MarkRequest) -> Result<status::Status, Error> {
    let current = operations::checked(s, &request.expected_version).await?;
    let old = current
        .files
        .get(request.file_id)
        .cloned()
        .ok_or(Error::StateChanged)?;
    if !old.conflict || old.submodule {
        return Err(Error::InvalidRequest);
    }
    if diff::worktree_revision(s, &old.raw, None).await? != request.expected_revision {
        return Err(Error::StateChanged);
    }
    let mut command = vec![std::ffi::OsString::from(if request.deleted {
        "rm"
    } else {
        "add"
    })];
    if request.deleted {
        command.push("--force".into());
    }
    command.push("--".into());
    command.push(native_path(&old.raw)?.into_os_string());
    s.validate().await?;
    super::check_write(s.git.write(&s.scope.root, &command, &[]).await?)?;
    status::read_locked(s).await
}
