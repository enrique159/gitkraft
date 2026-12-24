use super::{label, Error, Session, StatusSnapshot};
use serde::Serialize;

#[derive(Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalFile {
    pub id: usize,
    pub path: String,
    pub original_path: Option<String>,
    pub index: Option<char>,
    pub worktree: Option<char>,
    pub conflict: bool,
    pub untracked: bool,
    pub submodule: bool,
    #[serde(skip)]
    pub raw: Vec<u8>,
    #[serde(skip)]
    pub original: Option<Vec<u8>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub version: String,
    pub index_version: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub operation: Option<&'static str>,
    pub files: Vec<LocalFile>,
}

pub async fn read(session: &Session) -> Result<Status, Error> {
    let _write = session.write.lock().await;
    read_locked(session).await
}

pub async fn read_locked(session: &Session) -> Result<Status, Error> {
    let (mut status, index_bytes) = scan(session).await?;
    let mut snapshot = session.status.lock().await;
    status.version = session.next_id();
    let index_version = snapshot
        .as_ref()
        .filter(|previous| previous.index_bytes == index_bytes)
        .map(|previous| previous.index_version.clone())
        .unwrap_or_else(|| session.next_id());
    status.index_version = index_version.clone();
    *snapshot = Some(StatusSnapshot {
        version: status.version.clone(),
        index_version,
        head: status.head.clone(),
        branch: status.branch.clone(),
        operation: status.operation,
        files: status.files.clone(),
        index_bytes,
    });
    Ok(status)
}

pub async fn scan(session: &Session) -> Result<(Status, Vec<u8>), Error> {
    let bytes = session
        .run(
            &[
                "-c",
                "status.renames=true",
                "status",
                "--porcelain=v2",
                "--branch",
                "-z",
                "--untracked-files=all",
                "--ignore-submodules=dirty",
            ],
            4 * 1024 * 1024,
        )
        .await?
        .complete()?;
    let index_bytes = session
        .run(&["ls-files", "--stage", "-z"], 16 * 1024 * 1024)
        .await?
        .complete()?;
    let mut status = parse(&bytes)?;
    status.operation = operation(&session.scope);
    Ok((status, index_bytes))
}

fn operation(scope: &super::Scope) -> Option<&'static str> {
    let git = &scope.git_dir;
    if git.join("rebase-merge").exists() || git.join("rebase-apply/rebasing").exists() {
        Some("rebase")
    } else if git.join("rebase-apply").exists() {
        Some("am")
    } else {
        [
            ("MERGE_HEAD", "merge"),
            ("CHERRY_PICK_HEAD", "cherry-pick"),
            ("REVERT_HEAD", "revert"),
            ("BISECT_START", "bisect"),
        ]
        .into_iter()
        .find_map(|(file, operation)| git.join(file).exists().then_some(operation))
    }
}

pub fn parse(bytes: &[u8]) -> Result<Status, Error> {
    let mut branch = None;
    let mut head = None;
    let mut files = Vec::new();
    let mut entries = bytes
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty());
    while let Some(entry) = entries.next() {
        if let Some(value) = entry.strip_prefix(b"# branch.head ") {
            branch = (value != b"(detached)").then(|| label(value));
            continue;
        }
        if let Some(value) = entry.strip_prefix(b"# branch.oid ") {
            if value != b"(initial)" {
                head = Some(super::oid(value)?);
            }
            continue;
        }
        let mut file = LocalFile {
            id: files.len(),
            path: String::new(),
            original_path: None,
            index: None,
            worktree: None,
            conflict: false,
            untracked: false,
            submodule: false,
            raw: Vec::new(),
            original: None,
        };
        match entry[0] {
            b'#' | b'!' => continue,
            b'?' => {
                file.untracked = true;
                file.raw = entry.strip_prefix(b"? ").ok_or(Error::GitFailed)?.to_vec();
            }
            kind @ (b'1' | b'2' | b'u') => {
                let fields = match kind {
                    b'1' => 9,
                    b'2' => 10,
                    _ => 11,
                };
                let mut parts = entry.splitn(fields, |byte| *byte == b' ');
                let xy = parts
                    .nth(1)
                    .filter(|part| part.len() == 2)
                    .ok_or(Error::GitFailed)?;
                let sub = parts.next().ok_or(Error::GitFailed)?;
                file.submodule = sub.starts_with(b"S");
                file.raw = parts.nth(fields - 4).ok_or(Error::GitFailed)?.to_vec();
                if kind == b'2' {
                    let original = entries.next().ok_or(Error::GitFailed)?;
                    file.original_path = Some(label(original));
                    file.original = Some(original.to_vec());
                }
                file.conflict = kind == b'u';
                file.index = (xy[0] != b'.').then_some(xy[0] as char);
                file.worktree = (xy[1] != b'.').then_some(xy[1] as char);
            }
            _ => return Err(Error::GitFailed),
        }
        if file.raw.is_empty() {
            return Err(Error::GitFailed);
        }
        file.path = label(&file.raw);
        files.push(file);
    }
    Ok(Status {
        version: String::new(),
        index_version: String::new(),
        branch,
        head,
        operation: None,
        files,
    })
}
