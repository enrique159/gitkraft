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

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Index,
    Worktree,
    Untracked,
    Conflict,
    Commit,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub kind: &'static str,
    pub text: String,
    pub truncated: bool,
    pub can_expand: bool,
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
        Side::Commit => {
            let snapshot = session.commit.lock().await;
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
            let (_, files) = snapshot
                .as_ref()
                .filter(|(current, _)| current == version)
                .ok_or(Error::StateChanged)?;
            let file = files.get(file_id).ok_or(Error::InvalidRequest)?;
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
                    return tauri::async_runtime::spawn_blocking(move || {
                        preview(&root, &raw, blocks)
                    })
                    .await
                    .map_err(|_| Error::GitFailed)?;
                }
                _ => return Err(Error::InvalidRequest),
            }
            (command, file.raw.clone(), original)
        }
    };
    command.push("--".into());
    command.push(native_path(&raw)?.into_os_string());
    if let Some(original) = original {
        command.push(native_path(&original)?.into_os_string());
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
    Ok(bounded(kind, patch, output.truncated, blocks))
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
    }
}
