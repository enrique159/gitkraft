use super::{label, oid, process::args, scope::small_file, Error, Repositories, Session};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use tauri::{State, Window};

const PAGE_SIZE: usize = 100;
const HISTORY_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
struct Refs {
    tips: BTreeMap<String, Vec<String>>,
    head: Option<String>,
    shallow: BTreeSet<String>,
}

pub struct Query {
    refs: Refs,
    version: String,
    cursor: Option<String>,
    offset: usize,
    anchor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRow {
    pub id: String,
    pub parents: Vec<String>,
    pub subject: String,
    pub author: String,
    pub date: String,
    pub refs: Vec<String>,
    pub shallow: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    version: String,
    cursor: Option<String>,
    rows: Vec<CommitRow>,
}

async fn references(session: &Session) -> Result<Refs, Error> {
    let head = session
        .run(&["rev-parse", "--verify", "-q", "HEAD^{commit}"], 128)
        .await?;
    let head = match head.code {
        Some(0) => Some(oid(super::scope::trim_newline(&head.bytes))?),
        Some(1) => None,
        _ => return Err(Error::GitFailed),
    };
    let bytes = session.run(&[
        "for-each-ref", "--format=%(objectname)%00%(objecttype)%00%(*objectname)%00%(*objecttype)%00%(refname)",
        "refs/heads", "refs/remotes", "refs/tags",
    ], HISTORY_LIMIT).await?.complete()?;
    let mut tips = BTreeMap::<String, Vec<String>>::new();
    for line in bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        let fields: Vec<_> = line.split(|byte| *byte == 0).collect();
        let [id, kind, peeled, peeled_kind, name] = fields.as_slice() else {
            return Err(Error::GitFailed);
        };
        let target = match (*kind, *peeled_kind) {
            (b"commit", _) => oid(id)?,
            (_, b"commit") => oid(peeled)?,
            _ => continue,
        };
        let name = label(name);
        let name = name
            .strip_prefix("refs/heads/")
            .or_else(|| name.strip_prefix("refs/remotes/"))
            .map(str::to_owned)
            .unwrap_or_else(|| name.replace("refs/tags/", "tag: "));
        tips.entry(target).or_default().push(name);
    }
    if let Some(head) = &head {
        tips.entry(head.clone())
            .or_default()
            .insert(0, "HEAD".into());
    }
    let shallow_file = session.scope.common_dir.join("shallow");
    let shallow = if shallow_file.exists() {
        small_file(&shallow_file, HISTORY_LIMIT)?
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(oid)
            .collect::<Result<_, _>>()?
    } else {
        BTreeSet::new()
    };
    Ok(Refs {
        tips,
        head,
        shallow,
    })
}

pub async fn list(
    session: &Session,
    cursor: Option<&str>,
    known_version: Option<&str>,
) -> Result<Page, Error> {
    graph(session, cursor, known_version, None).await
}

pub async fn graph(
    session: &Session,
    cursor: Option<&str>,
    known_version: Option<&str>,
    anchor: Option<&str>,
) -> Result<Page, Error> {
    let anchor = match anchor {
        Some(anchor) => Some(commit_id(session, anchor).await?),
        None => None,
    };
    let mut query = session.history.lock().await;
    let refs = references(session).await?;
    if let Some(cursor) = cursor {
        if !query.as_ref().is_some_and(|query| {
            query.refs == refs && query.anchor == anchor && query.cursor.as_deref() == Some(cursor)
        }) {
            return Err(Error::StateChanged);
        }
    } else if let Some(current) = query.as_ref().filter(|query| {
        query.refs == refs
            && query.anchor == anchor
            && Some(query.version.as_str()) == known_version
    }) {
        // A focus refresh can check refs without replaying the graph or invalidating a cursor.
        return Ok(Page {
            version: current.version.clone(),
            cursor: current.cursor.clone(),
            rows: vec![],
        });
    } else {
        let previous = query.take();
        let mut next = Query {
            refs,
            version: session.next_id(),
            cursor: None,
            offset: 0,
            anchor,
        };
        let page = load_page(session, &mut next).await;
        *query = if page.is_ok() { Some(next) } else { previous };
        return page;
    }
    load_page(session, query.as_mut().ok_or(Error::StateChanged)?).await
}

async fn load_page(session: &Session, query: &mut Query) -> Result<Page, Error> {
    let mut rows = Vec::new();
    if query.anchor.is_some() || !query.refs.tips.is_empty() {
        let skip = format!("--skip={}", query.offset);
        let limit = format!("--max-count={}", PAGE_SIZE + 1);
        let mut command = args(&[
            "log",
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
        ]);
        if let Some(anchor) = &query.anchor {
            command.push(anchor.into());
        } else {
            command.extend(query.refs.tips.keys().map(Into::into));
        }
        command.push("--".into());
        let data = session.run(&command, HISTORY_LIMIT).await?.complete()?;
        let mut fields = data.split_terminator_nul();
        while let Some(id) = fields.next() {
            let id = oid(id)?;
            let mut next = || fields.next().ok_or(Error::GitFailed);
            let parents = parents(next()?)?;
            let author = label(next()?);
            let date = label(next()?);
            let subject = label(next()?);
            rows.push(CommitRow {
                parents,
                author,
                date,
                subject,
                refs: query.refs.tips.get(&id).cloned().unwrap_or_default(),
                shallow: query.refs.shallow.contains(&id),
                id,
            });
        }
    }
    let more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    query.offset += rows.len();
    query.cursor = more.then(|| session.next_id());
    Ok(Page {
        version: query.version.clone(),
        cursor: query.cursor.clone(),
        rows,
    })
}

pub trait NulFields {
    fn split_terminator_nul(&self) -> impl Iterator<Item = &[u8]>;
}
impl NulFields for [u8] {
    fn split_terminator_nul(&self) -> impl Iterator<Item = &[u8]> {
        self.strip_suffix(&[0])
            .unwrap_or(self)
            .split(|byte| *byte == 0)
            .take(if self.is_empty() { 0 } else { usize::MAX })
    }
}

pub fn parents(bytes: &[u8]) -> Result<Vec<String>, Error> {
    bytes
        .split(|byte| *byte == b' ')
        .filter(|value| !value.is_empty())
        .map(oid)
        .collect()
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitFile {
    pub id: usize,
    path: String,
    original_path: Option<String>,
    status: char,
    #[serde(skip)]
    pub raw: Vec<u8>,
    #[serde(skip)]
    pub original: Option<Vec<u8>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    id: String,
    pub version: String,
    author: String,
    date: String,
    message: String,
    parents: Vec<String>,
    parent: Option<String>,
    shallow: bool,
    pub files: Vec<CommitFile>,
}

pub struct CommitSnapshot {
    pub version: String,
    pub id: String,
    pub parent: Option<String>,
    pub files: Vec<CommitFile>,
}

pub async fn commit(session: &Session, id: &str, parent: Option<&str>) -> Result<Commit, Error> {
    let id = oid(id.as_bytes())?;
    let mut snapshot = session.commit.lock().await;
    let bytes = session
        .run(
            &[
                "show",
                "-s",
                "--no-show-signature",
                "--no-notes",
                "--encoding=UTF-8",
                "-z",
                "--format=%H%x00%P%x00%an%x00%aI%x00%B",
                &id,
                "--",
            ],
            HISTORY_LIMIT,
        )
        .await?
        .complete()?;
    let mut fields = bytes.split_terminator_nul();
    let mut next = || fields.next().ok_or(Error::GitFailed);
    if oid(next()?)? != id {
        return Err(Error::InvalidRequest);
    }
    let parents = parents(next()?)?;
    let author = label(next()?);
    let date = label(next()?);
    let message = super::text(next()?);
    let shallow = session
        .history
        .lock()
        .await
        .as_ref()
        .is_some_and(|query| query.refs.shallow.contains(&id));
    let parent = match parent {
        Some(parent) if parents.iter().any(|id| id == parent) => Some(parent.to_owned()),
        Some(_) => return Err(Error::InvalidRequest),
        None => parents.first().cloned(),
    };
    let files = if shallow {
        Vec::new()
    } else {
        changed_files(session, &id, parent.as_deref()).await?
    };
    let version = session.next_id();
    *snapshot = Some(CommitSnapshot {
        version: version.clone(),
        id: id.clone(),
        parent: parent.clone(),
        files: files.clone(),
    });
    Ok(Commit {
        id,
        version,
        author,
        date,
        message,
        parents,
        parent,
        shallow,
        files,
    })
}

pub fn diff_tree(id: &str, parent: Option<&str>, mode: &str) -> Vec<std::ffi::OsString> {
    let mut command = args(&[
        "diff-tree",
        "--no-commit-id",
        "-r",
        "-z",
        "--find-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-relative",
        "--ignore-submodules=dirty",
        mode,
    ]);
    if let Some(parent) = parent {
        command.push(parent.into());
    } else {
        command.push("--root".into());
    }
    command.push(id.into());
    command
}

async fn changed_files(
    session: &Session,
    id: &str,
    base: Option<&str>,
) -> Result<Vec<CommitFile>, Error> {
    let mut command = diff_tree(id, base, "--name-status");
    command.push("--".into());
    let data = session.run(&command, HISTORY_LIMIT).await?.complete()?;
    let mut fields = data.split_terminator_nul();
    let mut files = Vec::new();
    while let Some(kind) = fields.next() {
        let status = *kind.first().ok_or(Error::GitFailed)? as char;
        let first = fields.next().ok_or(Error::GitFailed)?;
        let (raw, original) = if matches!(status, 'R' | 'C') {
            (fields.next().ok_or(Error::GitFailed)?, Some(first))
        } else {
            (first, None)
        };
        files.push(CommitFile {
            id: files.len(),
            path: label(raw),
            original_path: original.map(label),
            status,
            raw: raw.to_vec(),
            original: original.map(<[u8]>::to_vec),
        });
    }
    Ok(files)
}

async fn commit_id(session: &Session, id: &str) -> Result<String, Error> {
    let id = oid(id.as_bytes())?;
    let revision = format!("{id}^{{commit}}");
    let output = session
        .run(
            &["rev-parse", "--verify", "--end-of-options", &revision],
            128,
        )
        .await?;
    oid(super::scope::trim_newline(&output.complete()?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    version: String,
    base: String,
    target: String,
    files: Vec<CommitFile>,
}

pub(super) async fn compare(
    session: &Session,
    base: &str,
    target: &str,
) -> Result<Comparison, Error> {
    let mut snapshot = session.comparison.lock().await;
    let base = commit_id(session, base).await?;
    let target = commit_id(session, target).await?;
    let files = changed_files(session, &target, Some(&base)).await?;
    let version = session.next_id();
    *snapshot = Some(CommitSnapshot {
        id: target.clone(),
        version: version.clone(),
        parent: Some(base.clone()),
        files: files.clone(),
    });
    Ok(Comparison {
        version,
        base,
        target,
        files,
    })
}

#[tauri::command]
pub async fn compare_revisions(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    base: String,
    target: String,
) -> Result<Comparison, Error> {
    compare(&*repos.session(&window, &repo_id).await?, &base, &target).await
}

pub struct Search {
    term: String,
    query: Query,
}

pub(super) async fn search(
    session: &Session,
    term: &str,
    cursor: Option<&str>,
) -> Result<Page, Error> {
    let term = term.trim().to_lowercase();
    if term.is_empty() || term.len() > 1024 {
        return Err(Error::InvalidRequest);
    }
    let refs = references(session).await?;
    let mut current = session.search.lock().await;
    if let Some(cursor) = cursor {
        if !current.as_ref().is_some_and(|current| {
            current.term == term
                && current.query.refs == refs
                && current.query.cursor.as_deref() == Some(cursor)
        }) {
            return Err(Error::StateChanged);
        }
    } else {
        *current = Some(Search {
            term: term.clone(),
            query: Query {
                refs,
                version: session.next_id(),
                cursor: None,
                offset: 0,
                anchor: None,
            },
        });
    }
    let query = &mut current.as_mut().ok_or(Error::StateChanged)?.query;
    let mut rows = Vec::new();
    // Bound work per call. A cursor can accompany a page with no matches.
    for _ in 0..4 {
        let page = load_page(session, query).await?;
        rows.extend(page.rows.into_iter().filter(|row| {
            [&row.subject, &row.author, &row.id]
                .into_iter()
                .chain(&row.refs)
                .any(|value| value.to_lowercase().contains(&term))
        }));
        if !rows.is_empty() || page.cursor.is_none() {
            break;
        }
    }
    Ok(Page {
        version: query.version.clone(),
        cursor: query.cursor.clone(),
        rows,
    })
}

#[tauri::command]
pub async fn search_history(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    term: String,
    cursor: Option<String>,
) -> Result<Page, Error> {
    search(
        &*repos.session(&window, &repo_id).await?,
        &term,
        cursor.as_deref(),
    )
    .await
}
