use super::{
    check_write,
    collaboration::{self, CommitPreview},
    diff,
    identity::{self, Identity},
    label, native_path, oid,
    process::args,
    scope::{small_file, trim_newline},
    stash, status, text, Error, Preferences, Repositories, Session,
};
use serde::{Deserialize, Serialize};
use std::{ffi::OsString, path::Path};
use tauri::{State, Window};

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    SaveStash {
        message: String,
        include_untracked: bool,
    },
    ApplyStash {
        version: String,
        position: usize,
        restore_index: bool,
    },
    DropStash {
        version: String,
        position: usize,
    },
    Merge {
        source: String,
        id: String,
    },
    Rebase {
        source: String,
        id: String,
    },
    CherryPick {
        id: String,
        parent: Option<String>,
    },
    Revert {
        id: String,
        parent: Option<String>,
    },
    Amend {
        message: Option<String>,
        include_index: bool,
    },
    RecoverBranch {
        name: String,
        id: String,
    },
    Reset {
        mode: String,
        id: String,
    },
    Continue,
    Abort,
}

#[derive(Clone, Serialize, PartialEq)]
pub struct Section {
    title: String,
    content: String,
    truncated: bool,
}

pub async fn section(s: &Session, title: &str, command: &[&str]) -> Result<Section, Error> {
    let mut cmd = command.to_vec();
    cmd.extend([
        "--patch",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-relative",
        "--submodule=short",
        "--",
    ]);
    let out = s.run(&cmd, 512 * 1024).await?;
    if !out.truncated && out.code != Some(0) {
        return Err(Error::GitFailed);
    }
    Ok(Section {
        title: title.into(),
        content: text(&out.bytes),
        truncated: out.truncated,
    })
}

#[derive(Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    token: String,
    branch: Option<String>,
    head: Option<String>,
    operation: Option<&'static str>,
    target: Option<String>,
    published: bool,
    paths: Vec<String>,
    excluded: Vec<String>,
    sections: Vec<Section>,
    incoming: Vec<CommitPreview>,
    outgoing: Vec<CommitPreview>,
    more: bool,
    #[serde(skip)]
    command: Vec<OsString>,
    #[serde(skip)]
    input: Vec<u8>,
    #[serde(skip)]
    revisions: Vec<String>,
    #[serde(skip)]
    markers: Vec<(String, Vec<u8>)>,
}
pub struct Pending {
    action: Action,
    version: String,
    preview: Preview,
    identity: Identity,
}

#[tauri::command]
pub async fn review_operation(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, Preferences>,
    repo_id: String,
    expected_version: String,
    action: Action,
) -> Result<Preview, Error> {
    let s = repos.session(&window, &repo_id).await?;
    let identity = preferences.identity().await;
    review(&s, expected_version, action, identity).await
}

pub async fn review(
    s: &Session,
    version: String,
    action: Action,
    identity: Identity,
) -> Result<Preview, Error> {
    let _guard = s.write.lock().await;
    let mut pending = s.review.lock().await;
    *pending = None;
    let mut preview = prepare(s, &version, &action, &identity).await?;
    preview.token = s.next_id();
    let result = preview.clone();
    *pending = Some(Pending {
        action,
        version,
        preview,
        identity,
    });
    Ok(result)
}

#[tauri::command]
pub async fn execute_operation(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    token: String,
) -> Result<status::Status, Error> {
    let s = repos.session(&window, &repo_id).await?;
    execute(&s, &token).await
}

pub async fn execute(s: &Session, token: &str) -> Result<status::Status, Error> {
    let _guard = s.write.lock().await;
    let pending = s
        .review
        .lock()
        .await
        .take()
        .filter(|p| p.preview.token == token)
        .ok_or(Error::StateChanged)?;
    let mut now = prepare(s, &pending.version, &pending.action, &pending.identity).await?;
    now.token = token.into();
    if now != pending.preview {
        return Err(Error::StateChanged);
    }
    s.validate().await?;
    let result = s
        .git
        .write_operation(&s.scope.root, &now.command, &now.input)
        .await;
    let state = status::read_locked(s).await?;
    let output = result?;
    if output.code != Some(0) {
        if state.files.iter().any(|f| f.conflict)
            || state.operation.is_some() && state.operation != now.operation
        {
            return Err(Error::Paused);
        }
        check_write(output)?;
    }
    Ok(state)
}

// A read-only check must not invalidate the status version used by an open dialog.
pub async fn checked(s: &Session, version: &str) -> Result<status::Status, Error> {
    let (now, index) = status::scan(s).await?;
    let snap = s.status.lock().await;
    let old = snap
        .as_ref()
        .filter(|v| v.version == version)
        .ok_or(Error::StateChanged)?;
    if old.head != now.head
        || old.branch != now.branch
        || old.operation != now.operation
        || old.files != now.files
        || old.index_bytes != index
    {
        return Err(Error::StateChanged);
    }
    Ok(now)
}

fn checked_message(value: &str, optional: bool) -> Result<(), Error> {
    if value.len() > 65536 || value.contains('\0') || (!optional && value.trim().is_empty()) {
        return Err(Error::InvalidRequest);
    }
    Ok(())
}

async fn published(s: &Session, head: &str) -> Result<bool, Error> {
    let data = s
        .run(
            &[
                "for-each-ref",
                "--count=1",
                "--contains",
                head,
                "--format=%(objectname)",
                "refs/remotes",
            ],
            128,
        )
        .await?
        .complete()?;
    Ok(!data.is_empty())
}

fn markers(git: &Path) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut data = Vec::new();
    for name in [
        "MERGE_HEAD",
        "ORIG_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "REBASE_HEAD",
        "MERGE_MSG",
        "MERGE_AUTOSTASH",
        "sequencer/head",
        "sequencer/todo",
        "sequencer/abort-safety",
        "rebase-merge/head-name",
        "rebase-merge/orig-head",
        "rebase-merge/onto",
        "rebase-merge/msgnum",
        "rebase-merge/end",
        "rebase-merge/git-rebase-todo",
        "rebase-merge/autostash",
        "rebase-apply/head-name",
        "rebase-apply/orig-head",
        "rebase-apply/next",
        "rebase-apply/last",
        "rebase-apply/onto",
    ] {
        let path = git.join(name);
        if path.exists() {
            if !path.canonicalize().is_ok_and(|p| p == path) {
                return Err(Error::ScopeChanged);
            }
            data.push((name.into(), small_file(&path, 256 * 1024)?));
        }
    }
    Ok(data)
}

async fn branch_target(s: &Session, name: &str, id: &str) -> Result<(), Error> {
    oid(id.as_bytes())?;
    if !(name.starts_with("refs/heads/") || name.starts_with("refs/remotes/"))
        || name.len() > 4096
        || name.contains('\0')
    {
        return Err(Error::InvalidRequest);
    }
    let out = s
        .run(&["show-ref", "--verify", "--hash", "--", name], 128)
        .await?;
    if out.code != Some(0) || trim_newline(&out.bytes) != id.as_bytes() {
        return Err(Error::StateChanged);
    }
    Ok(())
}

// Detect even ignored files that a checkout could overwrite during rebase.
async fn check_destinations(s: &Session, from: &str, to: &str) -> Result<(), Error> {
    let names = s
        .run(
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                "--name-only",
                "--diff-filter=A",
                "-z",
                from,
                to,
                "--",
            ],
            4 * 1024 * 1024,
        )
        .await?
        .complete()?;
    let root = s.scope.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        for raw in names.split(|b| *b == 0).filter(|p| !p.is_empty()) {
            let mut path = root.clone();
            let relative = native_path(raw)?;
            for part in relative.components() {
                if !matches!(part, std::path::Component::Normal(_)) {
                    return Err(Error::ScopeChanged);
                }
                path.push(part);
                match path.symlink_metadata() {
                    Ok(m) if !m.is_dir() || path == root.join(&relative) => {
                        return Err(Error::Collision)
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                    Err(_) => return Err(Error::ScopeChanged),
                    _ => {}
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| Error::GitFailed)?
}

async fn prepare(
    s: &Session,
    version: &str,
    action: &Action,
    identity: &Identity,
) -> Result<Preview, Error> {
    let now = checked(s, version).await?;
    let head = now.head.as_deref().ok_or(Error::NoChanges)?;
    let mut p = Preview {
        head: now.head.clone(),
        branch: now.branch.clone(),
        operation: now.operation,
        ..Default::default()
    };
    let recovering = matches!(action, Action::Continue | Action::Abort);
    if !recovering && (now.operation.is_some() || now.files.iter().any(|f| f.conflict)) {
        return Err(Error::Conflict);
    }
    if matches!(
        action,
        Action::Merge { .. }
            | Action::Rebase { .. }
            | Action::CherryPick { .. }
            | Action::Revert { .. }
            | Action::ApplyStash { .. }
    ) && now.files.iter().any(|f| !f.untracked)
    {
        return Err(Error::LocalChanges);
    }
    let creates = matches!(
        action,
        Action::Merge { .. }
            | Action::Rebase { .. }
            | Action::CherryPick { .. }
            | Action::Revert { .. }
            | Action::Amend { .. }
            | Action::Continue
    );
    if creates && !identity::complete(identity) {
        return Err(Error::IdentityRequired);
    }
    if creates || matches!(action, Action::SaveStash { .. }) {
        if let (Some(name), Some(email)) = (&identity.name, &identity.email) {
            p.command.extend(args(&[
                "-c",
                "user.useConfigOnly=true",
                "-c",
                &format!("user.name={name}"),
                "-c",
                &format!("user.email={email}"),
            ]));
        }
    }
    p.command.extend(args(&[
        "-c",
        "rerere.enabled=false",
        "-c",
        "commit.gpgSign=false",
        "-c",
        "merge.autoStash=false",
        "-c",
        "rebase.autoStash=false",
        "-c",
        "rebase.updateRefs=false",
        "-c",
        "submodule.recurse=false",
    ]));
    match action {
        Action::SaveStash {
            message,
            include_untracked,
        } => {
            checked_message(message, true)?;
            if now.files.iter().any(|f| f.submodule) {
                return Err(Error::InvalidRequest);
            }
            for f in &now.files {
                if f.untracked && !include_untracked {
                    p.excluded.push(f.path.clone());
                    continue;
                }
                p.paths.push(f.path.clone());
                if f.worktree.is_some() || f.untracked {
                    p.revisions
                        .push(diff::worktree_revision(s, &f.raw, f.original.as_deref()).await?);
                }
            }
            if p.paths.is_empty() {
                return Err(Error::NoChanges);
            }
            p.sections
                .push(section(s, "Staged", &["diff", "--cached"]).await?);
            p.sections.push(section(s, "Unstaged", &["diff"]).await?);
            p.command.extend(args(&["stash", "push"]));
            if *include_untracked {
                p.command.push("--include-untracked".into());
            }
            if !message.trim().is_empty() {
                p.command.extend(args(&["-m", message]));
            }
        }
        Action::ApplyStash {
            version, position, ..
        }
        | Action::DropStash { version, position } => {
            let entry = stash::selected(s, version, *position).await?;
            p.target = Some(format!(
                "stash@{{{position}}} · {} · {}",
                entry.id, entry.subject
            ));
            p.sections = stash::detail(s, &entry.id).await?;
            if let Action::ApplyStash { restore_index, .. } = action {
                let extra = format!("{}^3", entry.id);
                if p.sections.len() == 3 {
                    let names = s
                        .run(&["ls-tree", "-rz", "--name-only", &extra], 4 * 1024 * 1024)
                        .await?
                        .complete()?;
                    for raw in names.split(|b| *b == 0).filter(|r| !r.is_empty()) {
                        if s.scope
                            .root
                            .join(native_path(raw)?)
                            .symlink_metadata()
                            .is_ok()
                        {
                            return Err(Error::Collision);
                        }
                    }
                }
                p.command.extend(args(&["stash", "apply"]));
                if *restore_index {
                    p.command.push("--index".into())
                }
                p.command.push(entry.id.into());
            } else {
                p.command
                    .extend(args(&["stash", "drop", &format!("stash@{{{position}}}")]));
            }
        }
        Action::Merge { source, id } | Action::Rebase { source, id } => {
            if now.branch.is_none() {
                return Err(Error::BranchBlocked);
            }
            branch_target(s, source, id).await?;
            if head == id {
                return Err(Error::NoChanges);
            }
            let (incoming, a) = collaboration::commit_previews(s, id, Some(head)).await?;
            let (outgoing, b) = collaboration::commit_previews(s, head, Some(id)).await?;
            if incoming.is_empty() {
                return Err(Error::NoChanges);
            }
            p.target = Some(format!("{source} · {id}"));
            p.incoming = incoming;
            p.outgoing = outgoing;
            p.more = a || b;
            check_destinations(s, head, id).await?;
            if matches!(action, Action::Merge { .. }) {
                p.command.extend(args(&[
                    "merge",
                    "--ff",
                    "--no-edit",
                    "--no-autostash",
                    "--no-overwrite-ignore",
                    "--",
                    id,
                ]));
            } else {
                p.published = published(s, head).await?;
                p.command.extend(args(&[
                    "rebase",
                    "--no-autostash",
                    "--no-update-refs",
                    "--no-fork-point",
                    id,
                ]));
            }
        }
        Action::CherryPick { id, parent } | Action::Revert { id, parent } => {
            oid(id.as_bytes())?;
            let data = s
                .run(&["rev-list", "--parents", "-n", "1", id, "--"], 65536)
                .await?
                .complete()?;
            let mut fields = trim_newline(&data).split(|b| *b == b' ');
            if fields.next() != Some(id.as_bytes()) {
                return Err(Error::InvalidRequest);
            }
            let parents = fields.map(oid).collect::<Result<Vec<_>, _>>()?;
            let picking = matches!(action, Action::CherryPick { .. });
            p.command.extend(args(&[
                if picking { "cherry-pick" } else { "revert" },
                "--no-edit",
            ]));
            let base = if parents.len() > 1 {
                let n = parents
                    .iter()
                    .position(|v| Some(v) == parent.as_ref())
                    .ok_or(Error::InvalidRequest)?;
                p.command.extend(args(&["-m", &(n + 1).to_string()]));
                parents.get(n)
            } else {
                parents.first()
            };
            p.target = Some(id.clone());
            let mut cmd = vec!["diff-tree", "--no-commit-id", "-r"];
            if let Some(base) = base {
                cmd.push(base);
            } else {
                cmd.push("--root");
            }
            cmd.push(id);
            if !picking {
                cmd.push("-R")
            }
            p.sections
                .push(section(s, "Cambios a aplicar", &cmd).await?);
            if p.sections[0].content.is_empty() {
                return Err(Error::NoChanges);
            }
            p.command.push(id.into());
        }
        Action::Amend {
            message,
            include_index,
        } => {
            let staged = now.files.iter().any(|f| f.index.is_some());
            if (*include_index && !staged) || (!include_index && message.is_none()) {
                return Err(Error::NoChanges);
            }
            p.published = published(s, head).await?;
            let old = s
                .run(
                    &[
                        "show",
                        "-s",
                        "--no-show-signature",
                        "--no-notes",
                        "--format=%B",
                        head,
                        "--",
                    ],
                    65537,
                )
                .await?
                .complete()?;
            p.sections.push(Section {
                title: "Mensaje actual".into(),
                content: text(trim_newline(&old)),
                truncated: false,
            });
            if *include_index {
                p.sections
                    .push(section(s, "Cambios que se incorporarán", &["diff", "--cached"]).await?);
            }
            p.command.extend(args(&["commit", "--amend"]));
            if !include_index {
                p.command.push("--only".into());
            }
            if let Some(msg) = message {
                checked_message(msg, false)?;
                if !include_index && p.sections[0].content.trim() == msg.trim() {
                    return Err(Error::NoChanges);
                }
                p.command.extend(args(&["--file", "-"]));
                p.input = msg.as_bytes().to_vec();
                p.sections.push(Section {
                    title: "Nuevo mensaje".into(),
                    content: msg.clone(),
                    truncated: false,
                });
            } else {
                p.command.push("--no-edit".into());
            }
        }
        Action::RecoverBranch { name, id } => {
            if name.len() > 255 {
                return Err(Error::InvalidRequest);
            }
            let id = oid(id.as_bytes())?;
            let valid = s.run(&["check-ref-format", "--branch", name], 4096).await?;
            if valid.code != Some(0) || valid.truncated {
                return Err(Error::InvalidRequest);
            }
            let reference = format!("refs/heads/{name}");
            let existing = s
                .run(&["show-ref", "--verify", "--quiet", &reference], 128)
                .await?;
            match existing.code {
                Some(1) => {}
                Some(0) => return Err(Error::InvalidRequest),
                _ => return Err(Error::GitFailed),
            }
            let revision = format!("{id}^{{commit}}");
            let resolved = s
                .run(
                    &["rev-parse", "--verify", "--end-of-options", &revision],
                    128,
                )
                .await?
                .complete()?;
            if oid(trim_newline(&resolved))? != id {
                return Err(Error::StateChanged);
            }
            p.target = Some(format!("{name} · {id}"));
            p.sections.push(Section {
                title: "Rama nueva".into(),
                content: format!(
                    "{name} apuntará a {id}. La rama actual, el índice y los archivos se conservan."
                ),
                truncated: false,
            });
            p.command.extend(args(&["branch", name, &id]));
        }
        Action::Reset { mode, id } => {
            let id = oid(id.as_bytes())?;
            let git_mode = match mode.as_str() {
                "soft" => "--soft",
                "mixed" => "--mixed",
                "hard" => "--hard",
                _ => return Err(Error::InvalidRequest),
            };
            if now.branch.is_none() {
                return Err(Error::BranchBlocked);
            }
            let revision = format!("{id}^{{commit}}");
            let resolved = s
                .run(
                    &["rev-parse", "--verify", "--end-of-options", &revision],
                    128,
                )
                .await?
                .complete()?;
            if oid(trim_newline(&resolved))? != id {
                return Err(Error::StateChanged);
            }
            if id == head {
                return Err(Error::NoChanges);
            }
            check_destinations(s, head, &id).await?;
            if mode == "hard" && !now.files.is_empty() {
                return Err(Error::LocalChanges);
            }
            p.published = published(s, head).await?;
            p.target = Some(format!("{git_mode} · {id}"));
            match mode.as_str() {
                "soft" => {
                    p.sections.push(
                        section(
                            s,
                            "Índice después del reset soft",
                            &["diff", "--cached", &id],
                        )
                        .await?,
                    );
                    p.sections
                        .push(section(s, "Cambios unstaged que se conservan", &["diff"]).await?);
                    p.excluded.extend(
                        now.files
                            .iter()
                            .filter(|file| file.untracked)
                            .map(|file| file.path.clone()),
                    );
                }
                "mixed" => {
                    p.sections.push(
                        section(
                            s,
                            "Cambios unstaged después del reset mixed",
                            &["diff", &id],
                        )
                        .await?,
                    );
                    p.excluded.extend(
                        now.files
                            .iter()
                            .filter(|file| file.untracked)
                            .map(|file| file.path.clone()),
                    );
                }
                "hard" => p.sections.push(
                    section(s, "Cambios del directorio de trabajo", &["diff", head, &id]).await?,
                ),
                _ => return Err(Error::InvalidRequest),
            }
            p.command.extend(args(&["reset", git_mode, &id]));
        }
        Action::Continue | Action::Abort => {
            let op = now
                .operation
                .filter(|op| matches!(*op, "merge" | "rebase" | "cherry-pick" | "revert"))
                .ok_or(Error::InvalidRequest)?;
            let abort = matches!(action, Action::Abort);
            if !abort && now.files.iter().any(|f| f.conflict) {
                return Err(Error::Conflict);
            }
            let git = s.scope.git_dir.clone();
            p.markers = tauri::async_runtime::spawn_blocking(move || markers(&git))
                .await
                .map_err(|_| Error::GitFailed)??;
            let marker = |key: &str| {
                p.markers
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| label(trim_newline(v)))
            };
            let original = marker("rebase-merge/orig-head")
                .or_else(|| marker("rebase-apply/orig-head"))
                .or_else(|| marker("ORIG_HEAD"))
                .or_else(|| marker("sequencer/head"))
                .unwrap_or_else(|| head.into());
            if abort {
                oid(original.as_bytes())?;
                let branch = marker("rebase-merge/head-name")
                    .or_else(|| marker("rebase-apply/head-name"))
                    .or(now.branch)
                    .unwrap_or_else(|| "HEAD separado".into());
                if branch.starts_with("refs/heads/") {
                    branch_target(s, &branch, &original).await?;
                }
                p.target = Some(format!("{branch} · {original}"));
                if original != head {
                    p.sections.push(
                        section(s, "Vuelta al punto de partida", &["diff", head, &original])
                            .await?,
                    );
                }
            } else {
                p.target = marker("REBASE_HEAD")
                    .or_else(|| marker("MERGE_HEAD"))
                    .or_else(|| marker("CHERRY_PICK_HEAD"))
                    .or_else(|| marker("REVERT_HEAD"));
            }
            for f in &now.files {
                if f.untracked {
                    p.excluded.push(f.path.clone());
                    continue;
                }
                p.paths.push(f.path.clone());
                if f.worktree.is_some() || f.conflict {
                    p.revisions
                        .push(diff::worktree_revision(s, &f.raw, None).await?);
                }
            }
            p.sections
                .push(section(s, "Índice y cambios locales", &["diff", head]).await?);
            p.command
                .extend(args(&[op, if abort { "--abort" } else { "--continue" }]));
        }
    }
    Ok(p)
}
