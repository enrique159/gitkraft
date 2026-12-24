use super::{
    authorize, check_write, identity, oid, scope::trim_newline, status, visible, Error, Git,
    Preferences, Repositories, Repository, Scope, Session,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{ipc::Channel, State, Window};

const INVENTORY_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Reference {
    name: String,
    id: String,
    target: Option<String>,
    upstream: Option<String>,
    symbolic: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Remote {
    name: String,
    fetch_url: Option<String>,
    push_url: Option<String>,
    last_fetch: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    branch: Option<String>,
    head: Option<String>,
    refs: Vec<Reference>,
    remotes: Vec<Remote>,
    ahead: Option<u64>,
    behind: Option<u64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub(super) version: String,
    #[serde(flatten)]
    inventory: Inventory,
    #[serde(skip_serializing_if = "Option::is_none")]
    branch_tips: Option<Vec<BranchTip>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BranchTip {
    name: String,
    id: String,
    author: String,
    timestamp: Option<u64>,
    subject: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    CreateBranch {
        name: String,
        start: String,
    },
    SwitchBranch {
        name: String,
    },
    RenameBranch {
        name: String,
        destination: String,
    },
    DeleteBranch {
        name: String,
    },
    SetUpstream {
        name: String,
        upstream: Option<String>,
    },
    CreateTag {
        name: String,
        start: String,
        message: Option<String>,
    },
    DeleteTag {
        name: String,
    },
    AddRemote {
        name: String,
        url: String,
    },
    EditRemote {
        name: String,
        url: String,
    },
    RemoveRemote {
        name: String,
    },
    Fetch {
        name: String,
    },
    Integrate,
    Push {
        name: String,
        source: String,
        destination: String,
    },
}

async fn inventory(session: &Session) -> Result<Inventory, Error> {
    let head = session
        .run(&["rev-parse", "--verify", "-q", "HEAD"], 128)
        .await?;
    let head = match head.code {
        Some(0) => Some(oid(trim_newline(&head.bytes))?),
        Some(1) => None,
        _ => return Err(Error::GitFailed),
    };
    let branch = session.run(&["symbolic-ref", "-q", "HEAD"], 4096).await?;
    let branch = match branch.code {
        Some(0) => Some(utf8(trim_newline(&branch.bytes))?.to_owned()),
        Some(1) => None,
        _ => return Err(Error::GitFailed),
    };
    let data = session.run(&[
        "for-each-ref",
        "--format=%(refname)%00%(objectname)%00%(objecttype)%00%(*objectname)%00%(*objecttype)%00%(upstream)%00%(symref)",
        "refs/heads", "refs/remotes", "refs/tags",
    ], INVENTORY_LIMIT).await?.complete()?;
    let mut refs = Vec::new();
    for line in data.split(|b| *b == b'\n').filter(|line| !line.is_empty()) {
        let fields: Vec<_> = line.split(|b| *b == 0).collect();
        let [name, id, kind, peeled, peeled_kind, upstream, symbolic] = fields.as_slice() else {
            return Err(Error::GitFailed);
        };
        let Ok(name) = utf8(name) else { continue };
        let id = oid(id)?;
        let target = match (*kind, *peeled_kind) {
            (b"commit", _) => Some(id.clone()),
            (_, b"commit") => Some(oid(peeled)?),
            _ => None,
        };
        refs.push(Reference {
            name: name.into(),
            id,
            target,
            upstream: (!upstream.is_empty())
                .then(|| utf8(upstream).ok())
                .flatten()
                .map(str::to_owned),
            symbolic: !symbolic.is_empty(),
        });
    }
    let data = session
        .run(&["remote"], INVENTORY_LIMIT)
        .await?
        .complete()?;
    let mut remotes = Vec::new();
    for name in utf8(&data)?.lines().filter(|name| remote_name(name)) {
        remotes.push(Remote {
            name: name.into(),
            fetch_url: remote_url(session, name, false).await?,
            push_url: remote_url(session, name, true).await?,
            last_fetch: session.last_fetch.lock().await.get(name).copied(),
        });
    }
    let upstream = branch
        .as_ref()
        .and_then(|branch| refs.iter().find(|r| &r.name == branch)?.upstream.as_ref())
        .and_then(|name| refs.iter().find(|r| &r.name == name))
        .and_then(|r| r.target.as_deref());
    let (ahead, behind) = if let (Some(head), Some(upstream)) = (head.as_deref(), upstream) {
        let range = format!("{head}...{upstream}");
        let output = session
            .run(&["rev-list", "--left-right", "--count", &range, "--"], 128)
            .await?
            .complete()?;
        let mut counts = utf8(&output)?.split_whitespace();
        (
            counts.next().and_then(|n| n.parse().ok()),
            counts.next().and_then(|n| n.parse().ok()),
        )
    } else {
        (None, None)
    };
    Ok(Inventory {
        branch,
        head,
        refs,
        remotes,
        ahead,
        behind,
    })
}

fn utf8(bytes: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(bytes).map_err(|_| Error::InvalidRequest)
}

fn remote_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !name.contains("..")
        && !name.ends_with(['.', '-'])
}

fn transport(url: &str) -> bool {
    if url.is_empty()
        || url.len() > 4096
        || url.chars().any(char::is_control)
        || url.contains(['?', '#', '\\'])
        || url.starts_with("//")
    {
        return false;
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or_default();
        return !host.is_empty() && !host.contains(['@', '%', ' ']);
    }
    if let Some(rest) = url.strip_prefix("ssh://") {
        let authority = rest.split('/').next().unwrap_or_default();
        return !authority.is_empty()
            && !authority.contains(['%', ' '])
            && authority.split_once('@').is_none_or(|(user, host)| {
                !user.is_empty() && !user.contains(':') && !host.is_empty() && !host.contains('@')
            });
    }
    if Path::new(url).is_absolute() {
        return true;
    }
    // Git's scp-style SSH syntax.
    if let Some((host, path)) = url.split_once(':') {
        return !host.is_empty()
            && !host.starts_with('-')
            && !path.is_empty()
            && !path.starts_with(':')
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"@._-".contains(&b));
    }
    false
}

async fn remote_url(session: &Session, name: &str, push: bool) -> Result<Option<String>, Error> {
    let command = if push {
        vec!["remote", "get-url", "--push", "--all", "--", name]
    } else {
        vec!["remote", "get-url", "--all", "--", name]
    };
    let output = session.run(&command, 65_536).await?;
    let url = utf8(trim_newline(&output.bytes)).unwrap_or_default();
    Ok((output.code == Some(0) && !output.truncated && transport(url)).then(|| url.to_owned()))
}

async fn validate_ref(session: &Session, name: &str, prefix: &str) -> Result<(), Error> {
    let short = name.strip_prefix(prefix).ok_or(Error::InvalidRequest)?;
    if short.is_empty()
        || short.starts_with('-')
        || name.len() > 1024
        || name.chars().any(char::is_control)
    {
        return Err(Error::InvalidRequest);
    }
    let output = session.run(&["check-ref-format", name], 1024).await?;
    if output.code == Some(0) {
        Ok(())
    } else {
        Err(Error::InvalidRequest)
    }
}

fn existing<'a>(
    inventory: &'a Inventory,
    name: &str,
    prefix: &str,
) -> Result<&'a Reference, Error> {
    if !name.starts_with(prefix) {
        return Err(Error::InvalidRequest);
    }
    inventory
        .refs
        .iter()
        .find(|r| r.name == name && !r.symbolic)
        .ok_or(Error::StateChanged)
}

fn start_commit(inventory: &Inventory, start: &str) -> Result<String, Error> {
    let id = oid(start.as_bytes())?;
    if inventory.head.as_ref() == Some(&id)
        || inventory
            .refs
            .iter()
            .any(|r| r.target.as_ref() == Some(&id))
    {
        Ok(id)
    } else {
        Err(Error::StateChanged)
    }
}

async fn write(session: &Session, args: &[&str]) -> Result<(), Error> {
    session.validate().await?;
    check_write(
        session
            .git
            .run_input(&session.scope.root, args, &[], 8192, true)
            .await?,
    )
}

fn remote_result(output: super::Output, push: bool) -> Result<(), Error> {
    if output.code == Some(0) {
        return Ok(());
    }
    let diagnostic = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    if [
        "authentication failed",
        "could not read username",
        "permission denied (publickey",
        "terminal prompts disabled",
        "access denied",
        "http 401",
        "http 403",
        "returned error: 401",
        "returned error: 403",
    ]
    .iter()
    .any(|part| diagnostic.contains(part))
    {
        Err(Error::AuthRequired)
    } else if push
        && (output.bytes.starts_with(b"To ") && output.bytes.windows(2).any(|part| part == b"!\t")
            || diagnostic.contains("failed to push some refs"))
    {
        Err(Error::PushRejected)
    } else {
        Err(Error::RemoteFailed)
    }
}

async fn execute_network(
    session: &Session,
    remote: &Remote,
    command: &[&str],
    push: bool,
    progress: impl Fn(&'static str),
) -> Result<(), Error> {
    let reviewed = if push {
        &remote.push_url
    } else {
        &remote.fetch_url
    };
    if reviewed.is_none() {
        return Err(Error::InvalidRemote);
    }
    if remote_url(session, &remote.name, push).await? != *reviewed {
        return Err(Error::StateChanged);
    }
    session.validate().await?;
    progress("transferring");
    let result = session.git.remote(&session.scope.root, command, true).await;
    progress("refreshing");
    remote_result(result?, push)
}

async fn run_action(
    session: &Session,
    current: &Inventory,
    action: Action,
    identity: &identity::Identity,
    progress: impl Fn(&'static str),
) -> Result<(), Error> {
    const HEADS: &str = "refs/heads/";
    const TAGS: &str = "refs/tags/";
    const REMOTES: &str = "refs/remotes/";
    let remote = |name: &str| {
        current
            .remotes
            .iter()
            .find(|r| r.name == name)
            .ok_or(Error::InvalidRemote)
    };
    match action {
        Action::CreateBranch { name, start } => {
            validate_ref(session, &name, HEADS).await?;
            let start = start_commit(current, &start)?;
            write(
                session,
                &["branch", "--no-track", "--", &name[HEADS.len()..], &start],
            )
            .await
        }
        Action::SwitchBranch { name } => {
            existing(current, &name, HEADS)?;
            if status::read_locked(session).await?.operation.is_some() {
                return Err(Error::BranchBlocked);
            }
            write(
                session,
                &[
                    "switch",
                    "--no-guess",
                    "--no-overwrite-ignore",
                    "--",
                    &name[HEADS.len()..],
                ],
            )
            .await
            .map_err(|error| {
                if error == Error::GitFailed {
                    Error::BranchBlocked
                } else {
                    error
                }
            })
        }
        Action::RenameBranch { name, destination } => {
            existing(current, &name, HEADS)?;
            validate_ref(session, &destination, HEADS).await?;
            write(
                session,
                &[
                    "branch",
                    "-m",
                    "--",
                    &name[HEADS.len()..],
                    &destination[HEADS.len()..],
                ],
            )
            .await
        }
        Action::DeleteBranch { name } => {
            existing(current, &name, HEADS)?;
            write(session, &["branch", "-d", "--", &name[HEADS.len()..]])
                .await
                .map_err(|error| {
                    if error == Error::GitFailed {
                        Error::BranchBlocked
                    } else {
                        error
                    }
                })
        }
        Action::SetUpstream { name, upstream } => {
            existing(current, &name, HEADS)?;
            let flag = match upstream {
                Some(upstream) => {
                    existing(current, &upstream, REMOTES)?;
                    format!("--set-upstream-to={upstream}")
                }
                None => "--unset-upstream".into(),
            };
            write(session, &["branch", &flag, "--", &name[HEADS.len()..]]).await
        }
        Action::CreateTag {
            name,
            start,
            message,
        } => {
            validate_ref(session, &name, TAGS).await?;
            let start = start_commit(current, &start)?;
            let name_config = identity
                .name
                .as_ref()
                .map(|name| format!("user.name={name}"));
            let email_config = identity
                .email
                .as_ref()
                .map(|email| format!("user.email={email}"));
            let mut command = vec!["-c", "tag.gpgSign=false"];
            if let (Some(name), Some(email)) = (&name_config, &email_config) {
                if identity::complete(identity) {
                    command.extend(["-c", "user.useConfigOnly=true", "-c", name, "-c", email]);
                }
            }
            command.extend(["tag", "--no-sign"]);
            if let Some(message) = message.as_deref() {
                if message.trim().is_empty() || message.len() > 65_536 || message.contains('\0') {
                    return Err(Error::InvalidRequest);
                }
                command.extend(["-a", "-m", message]);
            }
            command.extend(["--", &name[TAGS.len()..], &start]);
            write(session, &command).await
        }
        Action::DeleteTag { name } => {
            let reference = existing(current, &name, TAGS)?;
            write(
                session,
                &["update-ref", "--no-deref", "-d", &name, &reference.id],
            )
            .await
        }
        action @ (Action::AddRemote { .. } | Action::EditRemote { .. }) => {
            let (name, url, editing) = match action {
                Action::AddRemote { name, url } => (name, url, false),
                Action::EditRemote { name, url } => (name, url, true),
                _ => return Err(Error::InvalidRequest),
            };
            if !remote_name(&name) || !transport(&url) {
                return Err(Error::InvalidRemote);
            }
            if editing != current.remotes.iter().any(|r| r.name == name) {
                return Err(Error::StateChanged);
            }
            let effective = session
                .run(&["ls-remote", "--get-url", "--", &url], 65_536)
                .await?
                .complete()?;
            if !utf8(trim_newline(&effective)).is_ok_and(transport) {
                return Err(Error::InvalidRemote);
            }
            let operation = if editing { "set-url" } else { "add" };
            write(session, &["remote", operation, "--", &name, &url]).await
        }
        Action::RemoveRemote { name } => {
            remote(&name)?;
            write(session, &["remote", "remove", "--", &name]).await?;
            session.last_fetch.lock().await.remove(&name);
            Ok(())
        }
        Action::Fetch { name } => {
            let target = remote(&name)?;
            let refspec = format!("+refs/heads/*:refs/remotes/{name}/*");
            execute_network(
                session,
                target,
                &[
                    "fetch",
                    "--no-prune",
                    "--no-prune-tags",
                    "--no-recurse-submodules",
                    "--no-write-fetch-head",
                    "--refmap=",
                    "--upload-pack=git-upload-pack",
                    "--",
                    &name,
                    &refspec,
                ],
                false,
                progress,
            )
            .await?;
            if let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) {
                session.last_fetch.lock().await.insert(name, now.as_secs());
            }
            Ok(())
        }
        Action::Integrate => {
            let Some(branch) = current.branch.as_deref() else {
                return Err(Error::BranchBlocked);
            };
            let branch = existing(current, branch, HEADS)?;
            let upstream = branch.upstream.as_deref().ok_or(Error::InvalidRequest)?;
            let upstream = existing(current, upstream, REMOTES)?;
            let id = upstream.target.as_deref().ok_or(Error::InvalidRequest)?;
            if current.ahead.unwrap_or(0) > 0 && current.behind.unwrap_or(0) > 0 {
                return Err(Error::Diverged);
            }
            let state = status::read_locked(session).await?;
            if state.operation.is_some() || state.files.iter().any(|file| file.conflict) {
                return Err(Error::BranchBlocked);
            }
            if state.head != current.head || inventory(session).await? != *current {
                return Err(Error::StateChanged);
            }
            write(
                session,
                &[
                    "-c",
                    "merge.autostash=false",
                    "merge",
                    "--ff-only",
                    "--no-autostash",
                    "--no-overwrite-ignore",
                    "--",
                    id,
                ],
            )
            .await
            .map_err(|error| {
                if error == Error::GitFailed {
                    Error::BranchBlocked
                } else {
                    error
                }
            })
        }
        Action::Push {
            name,
            source,
            destination,
        } => {
            let remote = remote(&name)?;
            let prefix = if source.starts_with(TAGS) {
                TAGS
            } else {
                HEADS
            };
            let source = existing(current, &source, prefix)?;
            validate_ref(session, &destination, prefix).await?;
            if prefix == TAGS && source.name != destination {
                return Err(Error::InvalidRequest);
            }
            let refspec = format!("{}:{destination}", source.id);
            let no_mirror = format!("remote.{name}.mirror=false");
            execute_network(
                session,
                remote,
                &[
                    "-c",
                    &no_mirror,
                    "push",
                    "--porcelain",
                    "--no-follow-tags",
                    "--recurse-submodules=no",
                    "--receive-pack=git-receive-pack",
                    "--",
                    &name,
                    &refspec,
                ],
                true,
                progress,
            )
            .await
        }
    }
}

pub(super) async fn snapshot(session: &Session) -> Result<Snapshot, Error> {
    let inventory = inventory(session).await?;
    let mut last = session.collaboration.lock().await;
    if let Some(previous) = last.as_ref().filter(|last| last.inventory == inventory) {
        return Ok(previous.clone());
    }
    let next = Snapshot {
        version: session.next_id(),
        inventory,
        branch_tips: None,
    };
    *last = Some(next.clone());
    Ok(next)
}

pub(super) async fn update(
    session: &Session,
    expected_version: &str,
    action: Action,
    identity: &identity::Identity,
    progress: impl Fn(&'static str),
) -> Result<Snapshot, Error> {
    let _guard = session.write.lock().await;
    let current = snapshot(session).await?;
    if current.version != expected_version {
        return Err(Error::StateChanged);
    }
    let result = run_action(session, &current.inventory, action, identity, progress).await;
    let refreshed = snapshot(session).await;
    result?;
    match refreshed {
        // A transfer that already started is bound to the original repository.
        Err(Error::Cancelled) => Ok(current),
        other => other,
    }
}

async fn branch_tips(session: &Session) -> Result<Vec<BranchTip>, Error> {
    let output = session.run(&[
        "for-each-ref",
        "--sort=-committerdate",
        "--format=%(refname)%00%(objectname)%00%(authorname)%00%(committerdate:unix)%00%(subject)",
        "refs/heads",
    ], INVENTORY_LIMIT).await?;
    if output.truncated {
        return Ok(Vec::new());
    }
    let data = output.complete()?;
    Ok(data
        .split(|byte| *byte == b'\n')
        .filter_map(|line| {
            let mut fields = line.splitn(5, |byte| *byte == 0);
            Some(BranchTip {
                name: utf8(fields.next()?).ok()?.to_owned(),
                id: oid(fields.next()?).ok()?,
                author: super::label(fields.next()?),
                timestamp: utf8(fields.next()?).ok()?.parse().ok(),
                subject: super::label(fields.next()?),
            })
        })
        .collect())
}

#[tauri::command]
pub async fn collaboration_state(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    include_branch_tips: Option<bool>,
) -> Result<Snapshot, Error> {
    let session = repos.session(&window, &repo_id).await?;
    let _guard = session.write.lock().await;
    let mut state = snapshot(&session).await?;
    if include_branch_tips == Some(true) {
        state.branch_tips = Some(branch_tips(&session).await?);
    }
    Ok(state)
}

#[tauri::command]
pub async fn update_collaboration(
    window: Window,
    repos: State<'_, Repositories>,
    repo_id: String,
    expected_version: String,
    preferences: State<'_, Preferences>,
    action: Action,
    progress: Channel<&'static str>,
) -> Result<Snapshot, Error> {
    let session = repos.session(&window, &repo_id).await?;
    let identity = preferences.identity().await;
    update(&session, &expected_version, action, &identity, |stage| {
        let _ = progress.send(stage);
    })
    .await
}

async fn clone_destination(git: &Git, folder: &Path, source: &str) -> Result<String, Error> {
    if !transport(source) {
        return Err(Error::InvalidRemote);
    }
    if !folder.canonicalize().is_ok_and(|actual| actual == folder) {
        return Err(Error::RepositoryUnavailable);
    }
    if folder
        .read_dir()
        .map_err(|_| Error::RepositoryUnavailable)?
        .next()
        .is_some()
    {
        return Err(Error::CloneDestinationNotEmpty);
    }
    match Scope::inspect(folder.to_owned()) {
        Ok(_) => return Err(Error::AlreadyRepository),
        Err(Error::NotRepository) => {}
        Err(error) => return Err(error),
    }
    let effective = git
        .run(
            folder,
            &["ls-remote", "--get-url", "--", source],
            65_536,
            false,
        )
        .await?
        .complete()?;
    let effective = utf8(trim_newline(&effective))?;
    if !transport(effective) {
        return Err(Error::InvalidRemote);
    }
    Ok(effective.to_owned())
}

pub(super) async fn clone_into(
    git: &Git,
    folder: &Path,
    source: &str,
    expected: &str,
) -> Result<(), Error> {
    if clone_destination(git, folder, source).await? != expected {
        return Err(Error::StateChanged);
    }
    let output = git
        .remote(
            folder,
            &[
                "clone",
                "--template=",
                "--no-local",
                "--no-recurse-submodules",
                "--upload-pack=git-upload-pack",
                "--",
                source,
                ".",
            ],
            false,
        )
        .await?;
    remote_result(output, false)
}

#[tauri::command]
pub async fn clone_repository(
    window: Window,
    repos: State<'_, Repositories>,
    preferences: State<'_, Preferences>,
    source: Option<String>,
    progress: Channel<&'static str>,
) -> Result<Option<Repository>, Error> {
    authorize(&window)?;
    let _opening = repos.opening.try_lock().map_err(|_| Error::Cancelled)?;
    let source = match source {
        Some(source) => source,
        None => {
            let Some(folder) = rfd::AsyncFileDialog::new()
                .set_parent(&window)
                .set_title("Elegir remoto local")
                .pick_folder()
                .await
            else {
                return Ok(None);
            };
            folder
                .path()
                .canonicalize()
                .map_err(|_| Error::RepositoryUnavailable)?
                .to_str()
                .ok_or(Error::InvalidRemote)?
                .to_owned()
        }
    };
    if !transport(&source) {
        return Err(Error::InvalidRemote);
    }
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title("Elegir carpeta vacía para el clon")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let folder = folder
        .path()
        .canonicalize()
        .map_err(|_| Error::RepositoryUnavailable)?;
    let git = Git::new(repos.slots.clone());
    let effective = clone_destination(&git, &folder, &source).await?;
    let confirmation = rfd::AsyncMessageDialog::new().set_parent(&window).set_title("¿Clonar este repositorio?")
        .set_description(format!("Origen efectivo\n{effective}\n\nDestino\n{}\n\nContinúa si confías en el origen. Git puede ejecutar herramientas configuradas en tu equipo.", visible(&folder)))
        .set_buttons(rfd::MessageButtons::OkCancelCustom("Clonar".into(), "Cancelar".into()))
        .show().await;
    if !matches!(confirmation, rfd::MessageDialogResult::Custom(ref label) if label == "Clonar") {
        return Ok(None);
    }
    let _ = progress.send("transferring");
    clone_into(&git, &folder, &source, &effective).await?;
    let _ = progress.send("refreshing");
    let scope = Scope::inspect(folder)?;
    let id = repos
        .serial
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .to_string();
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
    let session = Arc::new(session);
    if let Some(previous) = repos.active.lock().await.replace(session.clone()) {
        previous.git.close();
    }
    let _ = preferences.remember(&session).await;
    Ok(Some(Repository { id, name, root }))
}

pub type FetchTimes = BTreeMap<String, u64>;

#[derive(Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommitPreview {
    id: String,
    subject: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangePreview {
    remote_known: bool,
    outgoing: Vec<CommitPreview>,
    incoming: Vec<CommitPreview>,
    truncated: bool,
}

pub(super) async fn commit_previews(
    session: &Session,
    from: &str,
    exclude: Option<&str>,
) -> Result<(Vec<CommitPreview>, bool), Error> {
    let mut command = vec![
        "log",
        "--max-count=21",
        "--no-decorate",
        "--no-notes",
        "--no-show-signature",
        "--encoding=UTF-8",
        "-z",
        "--format=%H%x00%s",
        from,
    ];
    let excluded = exclude.map(|id| format!("^{id}"));
    command.extend(excluded.as_deref());
    command.push("--");
    let bytes = session.run(&command, 512 * 1024).await?.complete()?;
    let mut fields = super::history::NulFields::split_terminator_nul(bytes.as_slice());
    let mut commits = Vec::new();
    while let Some(id) = fields.next() {
        commits.push(CommitPreview {
            id: oid(id)?,
            subject: super::label(fields.next().ok_or(Error::GitFailed)?),
        });
    }
    let truncated = commits.len() > 20;
    commits.truncate(20);
    Ok((commits, truncated))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeRequest {
    repo_id: String,
    expected_version: String,
    name: String,
    source: String,
    destination: String,
    for_push: bool,
}

#[tauri::command]
pub async fn preview_exchange(
    window: Window,
    repos: State<'_, Repositories>,
    request: ExchangeRequest,
) -> Result<ExchangePreview, Error> {
    let ExchangeRequest {
        repo_id,
        expected_version,
        name,
        source,
        destination,
        for_push,
    } = request;
    let session = repos.session(&window, &repo_id).await?;
    let _guard = session.write.lock().await;
    let current = snapshot(&session).await?;
    if current.version != expected_version {
        return Err(Error::StateChanged);
    }
    let remote = current
        .inventory
        .remotes
        .iter()
        .find(|r| r.name == name)
        .ok_or(Error::InvalidRemote)?;
    let local = existing(&current.inventory, &source, "refs/heads/")?
        .target
        .as_deref()
        .ok_or(Error::InvalidRequest)?;
    validate_ref(&session, &destination, "refs/heads/").await?;
    let tracking = format!(
        "refs/remotes/{name}/{}",
        &destination["refs/heads/".len()..]
    );
    let tracked = if for_push && remote.fetch_url != remote.push_url {
        None
    } else {
        current
            .inventory
            .refs
            .iter()
            .find(|r| r.name == tracking && !r.symbolic)
            .and_then(|r| r.target.as_deref())
    };
    let (outgoing, outgoing_truncated) = commit_previews(&session, local, tracked).await?;
    let (incoming, incoming_truncated) = if let Some(tracked) = tracked {
        commit_previews(&session, tracked, Some(local)).await?
    } else {
        (Vec::new(), false)
    };
    Ok(ExchangePreview {
        remote_known: tracked.is_some(),
        incoming,
        outgoing,
        truncated: outgoing_truncated || incoming_truncated,
    })
}
