use super::{history::diff_tree, native_path, process::args, text, Error, Session};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Component, Path},
};

const BLOCK_BYTES: usize = 1024 * 1024;
const BLOCK_LINES: usize = 5_000;
const MAX_BLOCKS: usize = 4;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Index,
    Worktree,
    Untracked,
    Conflict,
    Commit,
    Comparison,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub kind: &'static str,
    pub text: String,
    pub truncated: bool,
    pub can_expand: bool,
    pub revision: Option<String>,
}

pub async fn read(
    session: &Session,
    side: Side,
    version: &str,
    file_id: usize,
    blocks: usize,
) -> Result<Diff, Error> {
    if !(1..=MAX_BLOCKS).contains(&blocks) {
        return Err(Error::InvalidRequest);
    }
    let maximum = blocks * BLOCK_BYTES;
    let (mut command, raw, original) = match side {
        Side::Commit | Side::Comparison => {
            let snapshot = match side {
                Side::Comparison => session.comparison.lock().await,
                _ => session.commit.lock().await,
            };
            let snapshot = snapshot
                .as_ref()
                .filter(|value| value.version == version)
                .ok_or(Error::StateChanged)?;
            let file = snapshot.files.get(file_id).ok_or(Error::InvalidRequest)?;
            (
                diff_tree(&snapshot.id, snapshot.parent.as_deref(), "--patch"),
                file.raw.clone(),
                file.original.clone(),
            )
        }
        _ => {
            let snapshot = session.status.lock().await;
            let files = &snapshot
                .as_ref()
                .filter(|current| current.version == version)
                .ok_or(Error::StateChanged)?;
            let file = files.files.get(file_id).ok_or(Error::InvalidRequest)?;
            let mut command = args(&[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-relative",
                "--patch",
                "--find-renames",
                "--ignore-submodules=dirty",
                "--submodule=short",
                "--src-prefix=a/",
                "--dst-prefix=b/",
            ]);
            let mut original = None;
            match side {
                Side::Index if file.index.is_some() && !file.conflict => {
                    command.push("--cached".into());
                    if matches!(file.index, Some('R' | 'C')) {
                        original = file.original.clone();
                    }
                }
                Side::Worktree if file.worktree.is_some() && !file.conflict => {
                    if matches!(file.worktree, Some('R' | 'C')) {
                        original = file.original.clone();
                    }
                }
                Side::Conflict if file.conflict => command.push("--cc".into()),
                Side::Untracked if file.untracked => {
                    let raw = file.raw.clone();
                    drop(snapshot);
                    let root = session.scope.root.clone();
                    session.validate().await?;
                    let preview_path = raw.clone();
                    let mut result = tauri::async_runtime::spawn_blocking(move || {
                        preview(&root, &preview_path, blocks)
                    })
                    .await
                    .map_err(|_| Error::GitFailed)??;
                    result.revision = Some(worktree_revision(session, &raw, None).await?);
                    return Ok(result);
                }
                _ => return Err(Error::InvalidRequest),
            }
            (command, file.raw.clone(), original)
        }
    };
    command.push("--".into());
    command.push(native_path(&raw)?.into_os_string());
    if let Some(original) = &original {
        command.push(native_path(original)?.into_os_string());
    }
    // Override settings that can make the patch ambiguous to a line-oriented viewer.
    let position = command
        .iter()
        .position(|part| part == "--")
        .ok_or(Error::InvalidRequest)?;
    command.splice(
        position..position,
        args(&[
            "--no-color",
            "--no-indent-heuristic",
            "--output-indicator-new=+",
            "--output-indicator-old=-",
            "--output-indicator-context= ",
        ]),
    );
    let output = session.run(&command, maximum).await?;
    if !output.truncated && output.code != Some(0) {
        return Err(Error::GitFailed);
    }
    let patch = output.bytes;
    let binary = patch
        .split(|byte| *byte == b'\n')
        .any(|line| line.starts_with(b"Binary files ") && line.ends_with(b" differ"));
    let kind = if binary {
        "binary"
    } else if matches!(side, Side::Conflict) {
        "conflict"
    } else {
        "patch"
    };
    let revision = if matches!(side, Side::Worktree) {
        Some(worktree_revision(session, &raw, original.as_deref()).await?)
    } else {
        None
    };
    let mut result = bounded(kind, patch, output.truncated, blocks);
    result.revision = revision;
    Ok(result)
}

pub async fn worktree_revision(
    session: &Session,
    raw: &[u8],
    original: Option<&[u8]>,
) -> Result<String, Error> {
    let current = single_worktree_revision(session, raw).await?;
    match original {
        Some(original) => Ok(format!(
            "{current}:{}",
            single_worktree_revision(session, original).await?
        )),
        None => Ok(current),
    }
}

async fn single_worktree_revision(session: &Session, raw: &[u8]) -> Result<String, Error> {
    let relative = native_path(raw)?;
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(Error::InvalidRequest);
    }
    let root = &session.scope.root;
    let path = root.join(&relative);
    let parent = path.parent().ok_or(Error::InvalidRequest)?;
    match parent.canonicalize() {
        Ok(actual) if actual == parent => {}
        Ok(_) => return Err(Error::ScopeChanged),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok("missing".into()),
        Err(_) => return Err(Error::ScopeChanged),
    }
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok("missing".into()),
        Err(_) => return Err(Error::StateChanged),
    };
    let output = if metadata.file_type().is_symlink() {
        let target = fs::read_link(&path).map_err(|_| Error::StateChanged)?;
        session
            .git
            .run_input(
                root,
                &["hash-object", "--no-filters", "--stdin"],
                target.as_os_str().as_encoded_bytes(),
                128,
                true,
            )
            .await?
    } else if metadata.is_file() {
        let mut command = args(&["hash-object", "--no-filters", "--"]);
        command.push(relative.into_os_string());
        session.run(&command, 128).await?
    } else {
        return Err(Error::InvalidRequest);
    };
    let bytes = output.complete()?;
    let value = bytes.strip_suffix(b"\n").ok_or(Error::GitFailed)?;
    super::oid(value)
}

fn preview(root: &Path, raw: &[u8], blocks: usize) -> Result<Diff, Error> {
    let relative = native_path(raw)?;
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(Error::InvalidRequest);
    }
    let path = root.join(relative);
    let parent = path.parent().ok_or(Error::InvalidRequest)?;
    if !parent.canonicalize().is_ok_and(|path| path == parent) {
        return Err(Error::ScopeChanged);
    }
    let metadata = fs::symlink_metadata(&path).map_err(|_| Error::StateChanged)?;
    if metadata.is_symlink() {
        let target = fs::read_link(path).map_err(|_| Error::StateChanged)?;
        return Ok(bounded(
            "symlink",
            target.as_os_str().as_encoded_bytes().to_vec(),
            false,
            blocks,
        ));
    }
    if !metadata.is_file() {
        return Ok(bounded("unsupported", Vec::new(), false, blocks));
    }
    let maximum = blocks * BLOCK_BYTES;
    let mut data = Vec::new();
    fs::File::open(&path)
        .and_then(|file| file.take(maximum as u64 + 1).read_to_end(&mut data))
        .map_err(|_| Error::StateChanged)?;
    if data.iter().take(8_000).any(|byte| *byte == 0) {
        return Ok(bounded("binary", Vec::new(), false, blocks));
    }
    let truncated = data.len() > maximum;
    data.truncate(maximum);
    Ok(bounded("untracked", data, truncated, blocks))
}

fn bounded(kind: &'static str, mut bytes: Vec<u8>, mut truncated: bool, blocks: usize) -> Diff {
    if let Some((position, _)) = bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'\n')
        .nth(blocks * BLOCK_LINES - 1)
    {
        truncated |= position + 1 < bytes.len();
        bytes.truncate(position + 1);
    }
    Diff {
        kind,
        text: text(&bytes),
        truncated,
        can_expand: truncated && blocks < MAX_BLOCKS,
        revision: None,
    }
}
