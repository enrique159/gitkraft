use super::{check_write, diff, same_file_state, status, Error, Repositories, Session};
use serde::{Deserialize, Serialize};
use tauri::{State, Window};

#[derive(Serialize)]
pub struct Hunk {
    pub id: String,
    pub start: usize,
    pub end: usize,
}

pub struct Review {
    version: String,
    file: usize,
    blocks: usize,
    revision: Option<String>,
    patch: String,
    hunks: Vec<Hunk>,
}

// Keep one exact patch per side. A second preview of the other side is safe.
pub async fn remember(
    s: &Session,
    version: &str,
    file: usize,
    index: bool,
    blocks: usize,
    d: &diff::Diff,
) -> Vec<Hunk> {
    if !d.exact || d.text.lines().any(|l| l.len() > 8192) {
        return vec![];
    }
    let lines: Vec<_> = d.text.split_terminator('\n').collect();
    let mut starts: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| l.starts_with("@@ -").then_some(i))
        .collect();
    // A single regular-file content diff, with no mode, creation or deletion headers.
    if starts.first() != Some(&4)
        || !lines[0].starts_with("diff --git ")
        || !lines[1].starts_with("index ")
        || !(lines[1].ends_with(" 100644") || lines[1].ends_with(" 100755"))
        || !lines[2].starts_with("--- ")
        || !lines[3].starts_with("+++ ")
        || lines[4..].iter().any(|l| l.starts_with("diff "))
    {
        return vec![];
    }
    starts.push(lines.len());
    let hunks: Vec<_> = starts
        .windows(2)
        .map(|pair| Hunk {
            id: s.next_id(),
            start: pair[0],
            end: pair[1],
        })
        .collect();
    s.hunks.lock().await[index as usize] = Some(Review {
        version: version.into(),
        file,
        blocks,
        revision: d.revision.clone(),
        patch: d.text.clone(),
        hunks: hunks
            .iter()
            .map(|h| Hunk {
                id: h.id.clone(),
                start: h.start,
                end: h.end,
            })
            .collect(),
    });
    hunks
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Stage,
    Unstage,
    Discard,
}

#[tauri::command]
pub async fn apply_hunk(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    hunk_id: String,
    action: Action,
) -> Result<status::Status, Error> {
    let s = repos.session(&window, &repo_id).await?;
    apply(&s, &hunk_id, action).await
}

pub async fn apply(s: &Session, id: &str, action: Action) -> Result<status::Status, Error> {
    let _guard = s.write.lock().await;
    let index = action == Action::Unstage;
    let old = s.hunks.lock().await[index as usize]
        .take()
        .ok_or(Error::StateChanged)?;
    let h = old
        .hunks
        .iter()
        .find(|h| h.id == id)
        .ok_or(Error::StateChanged)?;
    let (file, head, index_version) = {
        let snap = s.status.lock().await;
        let st = snap
            .as_ref()
            .filter(|st| st.version == old.version)
            .ok_or(Error::StateChanged)?;
        (
            st.files.get(old.file).ok_or(Error::StateChanged)?.clone(),
            st.head.clone(),
            st.index_version.clone(),
        )
    };
    let now = status::read_locked(s).await?;
    if now.head != head
        || now.index_version != index_version
        || !now
            .files
            .get(old.file)
            .is_some_and(|f| same_file_state(&file, f))
    {
        return Err(Error::StateChanged);
    }
    if now.operation.is_some() || file.conflict {
        return Err(Error::Conflict);
    }
    let side = if index {
        diff::Side::Index
    } else {
        diff::Side::Worktree
    };
    let d = diff::read(s, side, &now.version, old.file, old.blocks).await?;
    if d.revision != old.revision
        || d.text != old.patch
        || !d.hunks.iter().any(|v| v.start == h.start && v.end == h.end)
    {
        return Err(Error::StateChanged);
    }
    let patch: String = d
        .text
        .split_inclusive('\n')
        .enumerate()
        .filter_map(|(i, line)| (i < 4 || (h.start..h.end).contains(&i)).then_some(line))
        .collect();
    let mut args = vec![
        "-c",
        "apply.ignoreWhitespace=no",
        "apply",
        "--whitespace=nowarn",
    ];
    if action != Action::Discard {
        args.push("--cached");
    }
    if action != Action::Stage {
        args.push("--reverse");
    }
    args.push("-");
    s.validate().await?;
    check_write(s.git.write(&s.scope.root, &args, patch.as_bytes()).await?)?;
    status::read_locked(s).await
}
