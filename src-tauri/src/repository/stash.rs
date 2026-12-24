use super::{
    label, oid,
    operations::{section, Section},
    Error, Repositories, Session,
};
use serde::Serialize;
use tauri::{State, Window};

#[derive(Clone, Serialize, PartialEq)]
pub struct Entry {
    pub id: String,
    pub subject: String,
}

#[derive(Clone, Serialize, PartialEq)]
pub struct List {
    pub version: String,
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

pub async fn list(s: &Session) -> Result<List, Error> {
    let data = s
        .run(
            &["stash", "list", "-n", "101", "-z", "--format=%H%x00%gs"],
            512 * 1024,
        )
        .await?
        .complete()?;
    let mut fields = data.split(|b| *b == 0);
    let mut entries = Vec::new();
    while let Some(raw) = fields.next().filter(|raw| !raw.is_empty()) {
        entries.push(Entry {
            id: oid(raw)?,
            subject: label(fields.next().ok_or(Error::GitFailed)?),
        });
    }
    let truncated = entries.len() > 100;
    entries.truncate(100);
    let mut saved = s.stashes.lock().await;
    if let Some(last) = saved
        .as_ref()
        .filter(|l| l.entries == entries && l.truncated == truncated)
    {
        return Ok(last.clone());
    }
    let next = List {
        version: s.next_id(),
        entries,
        truncated,
    };
    *saved = Some(next.clone());
    Ok(next)
}

#[tauri::command]
pub async fn list_stashes(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
) -> Result<List, Error> {
    let s = repos.session(&window, &repo_id).await?;
    let _guard = s.write.lock().await;
    list(&s).await
}

pub async fn selected(s: &Session, version: &str, position: usize) -> Result<Entry, Error> {
    let current = list(s).await?;
    if version != current.version {
        return Err(Error::StateChanged);
    }
    current
        .entries
        .get(position)
        .cloned()
        .ok_or(Error::InvalidRequest)
}

pub async fn detail(s: &Session, id: &str) -> Result<Vec<Section>, Error> {
    let index = format!("{id}^2");
    let base = format!("{id}^1");
    let mut parts = vec![
        section(s, "Staged", &["diff", &base, &index]).await?,
        section(s, "Unstaged", &["diff", &index, id]).await?,
    ];
    let extra = format!("{id}^3");
    if s.run(&["rev-parse", "--verify", "--quiet", &extra], 128)
        .await?
        .code
        == Some(0)
    {
        parts.push(
            section(
                s,
                "Untracked",
                &["diff-tree", "--root", "-r", "--no-commit-id", &extra],
            )
            .await?,
        );
    }
    Ok(parts)
}

#[tauri::command]
pub async fn get_stash(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    version: String,
    position: usize,
) -> Result<Vec<Section>, Error> {
    let s = repos.session(&window, &repo_id).await?;
    let _guard = s.write.lock().await;
    let entry = selected(&s, &version, position).await?;
    detail(&s, &entry.id).await
}
