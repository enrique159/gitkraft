use super::*;
use std::{
    fs,
    io::Write,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("gitkraft-{}-{stamp}-{serial}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let fixture = Self(path.canonicalize().unwrap());
        fixture.git(&["init", "--initial-branch=main"]);
        fixture
    }

    fn command(&self, args: &[&str]) -> std::process::Output {
        let mut command =
            Command::new(crate::git::executable().expect("Git is required for fixtures"));
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("GIT_") {
                command.env_remove(key);
            }
        }
        command
            .current_dir(&self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.0.join("no-global-config"))
            .env("GIT_AUTHOR_DATE", "2026-01-01T12:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T12:00:00Z")
            .args([
                "--literal-pathspecs",
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self.command(args);
        assert!(
            output.status.success(),
            "fixture Git command failed: {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn write(&self, path: &str, contents: &[u8]) {
        fs::write(self.0.join(path), contents).unwrap();
    }

    async fn open(&self) -> Session {
        Session::open(
            "fixture".into(),
            Scope::inspect(self.0.clone()).unwrap(),
            Arc::new(Semaphore::new(2)),
        )
        .await
        .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture_identity() -> identity::Identity {
    identity::Identity::new("GitKraft Fixture".into(), "fixture@example.invalid".into()).unwrap()
}

fn operation_token(preview: &operations::Preview) -> String {
    serde_json::to_value(preview).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn empty_repository_and_untracked_preview() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        let start = Instant::now();
        let session = fixture.open().await;
        let status = status::read(&session).await.unwrap();
        eprintln!("empty open and status: {:?}", start.elapsed());
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.head, None);
        assert!(status.files.is_empty());
        history::list(&session, None, None).await.unwrap();
        fixture.write("nuevo", b"example\n");
        fixture.write("datos.bin", &[0, 1, 2]);
        let status = status::read(&session).await.unwrap();
        assert_eq!(status.files.len(), 2);
        for file in &status.files {
            assert!(file.untracked);
            let result = diff::read(&session, diff::Side::Untracked, &status.version, file.id, 1)
                .await
                .unwrap();
            assert_eq!(
                result.kind,
                if file.path == "nuevo" {
                    "untracked"
                } else {
                    "binary"
                }
            );
        }
        fixture.git(&["add", "nuevo"]);
        let staged = status::read(&session).await.unwrap();
        let file = staged
            .files
            .iter()
            .find(|file| file.path == "nuevo")
            .unwrap();
        let result = diff::read(&session, diff::Side::Index, &staged.version, file.id, 1)
            .await
            .unwrap();
        assert!(result.text.contains("+example"));
    });
}

#[test]
fn initializes_a_nested_repository_with_an_explicit_branch() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        let path = fixture.0.join("created-here");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("keep.txt"), b"existing data\n").unwrap();
        let git = Git::new(Arc::new(Semaphore::new(2)));
        initialize_git(&git, &path, "work-start").await.unwrap();
        let scope = Scope::inspect(path.clone()).unwrap();
        assert_eq!(scope.root, path);
        let session = Session::open("initial".into(), scope, Arc::new(Semaphore::new(2)))
            .await
            .unwrap();
        let status = status::read(&session).await.unwrap();
        assert_eq!(status.branch.as_deref(), Some("work-start"));
        assert_eq!(status.head, None);
        assert_eq!(
            fs::read(session.scope.root.join("keep.txt")).unwrap(),
            b"existing data\n"
        );
    });
}

#[test]
fn recent_repositories_are_enabled_by_default_and_global_settings_persist() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        let session = fixture.open().await;
        let path = fixture.0.join("preferences.json");
        let preferences = Preferences::load(path.clone());
        let initial = preferences.settings().await;
        assert!(initial.remember_repositories);
        assert!(initial.repositories.is_empty());
        assert!(initial.identity.name.is_none());
        preferences
            .set_remember(true, Some(&session))
            .await
            .unwrap();
        preferences
            .set_identity("GitKraft Fixture".into(), "fixture@example.invalid".into())
            .await
            .unwrap();
        let remembered = Preferences::load(path.clone()).settings().await;
        assert!(remembered.remember_repositories);
        assert_eq!(remembered.repositories.len(), 1);
        assert_eq!(remembered.repositories[0].root, visible(&fixture.0));
        assert_eq!(
            remembered.identity.name.as_deref(),
            Some("GitKraft Fixture")
        );
        assert_eq!(
            remembered.identity.email.as_deref(),
            Some("fixture@example.invalid")
        );
        preferences.remove(0).await.unwrap();
        assert!(preferences.settings().await.repositories.is_empty());
        preferences.set_remember(false, None).await.unwrap();
        assert!(!preferences.settings().await.remember_repositories);
        let _ = fs::remove_file(path);
    });
}

#[test]
fn reads_both_sides_literally_without_modifying_repository() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        #[cfg(unix)]
        let path = "-résumé []\nnotes.txt";
        #[cfg(windows)]
        let path = "-résumé [] notes.txt";
        fixture.write(path, b"Version A\n");
        fixture.git(&["add", "--", path]);
        fixture.git(&["commit", "-m", "First"]);
        fixture.write(path, b"Version B\n");
        fixture.git(&["add", "--", path]);
        fixture.write(path, b"Version C\n");
        let index = fs::read(fixture.0.join(".git/index")).unwrap();
        let refs = fixture.git(&["show-ref"]);
        let start = Instant::now();
        let session = fixture.open().await;
        let status = status::read(&session).await.unwrap();
        eprintln!("mixed open and status: {:?}", start.elapsed());
        let [file] = status.files.as_slice() else {
            panic!("expected one path")
        };
        assert_eq!(file.raw, path.as_bytes());
        assert_eq!((file.index, file.worktree), (Some('M'), Some('M')));
        let start = Instant::now();
        let staged = diff::read(&session, diff::Side::Index, &status.version, file.id, 1)
            .await
            .unwrap();
        eprintln!("staged diff: {:?}", start.elapsed());
        let working = diff::read(&session, diff::Side::Worktree, &status.version, file.id, 1)
            .await
            .unwrap();
        assert!(staged.text.contains("-Version A\n+Version B"));
        assert!(working.text.contains("-Version B\n+Version C"));
        status::read(&session).await.unwrap();
        assert!(matches!(
            diff::read(&session, diff::Side::Index, &status.version, file.id, 1).await,
            Err(Error::StateChanged)
        ));
        assert_eq!(index, fs::read(fixture.0.join(".git/index")).unwrap());
        assert_eq!(refs, fixture.git(&["show-ref"]));
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), b"Version C\n");
    });
}

#[test]
fn opens_commits_and_preserves_merge_parents_across_pages() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"root\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "Root"]);
        let root = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.git(&["switch", "-c", "side"]);
        fixture.write("second", b"side\n");
        fixture.git(&["add", "second"]);
        fixture.git(&["commit", "-m", "Side"]);
        fixture.git(&["switch", "main"]);
        fixture.write("file", b"main\n");
        fixture.git(&["commit", "-am", "Main"]);
        fixture.git(&["merge", "--no-ff", "--no-edit", "side"]);
        let merge = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        for _ in 0..99 {
            fixture.git(&["commit", "--allow-empty", "-m", "After merge"]);
        }
        let session = fixture.open().await;
        let start = Instant::now();
        let first =
            serde_json::to_value(history::list(&session, None, None).await.unwrap()).unwrap();
        eprintln!("first history page: {:?}", start.elapsed());
        assert_eq!(first["rows"].as_array().unwrap().len(), 100);
        assert_eq!(first["rows"][99]["id"], merge);
        let parents = first["rows"][99]["parents"].as_array().unwrap();
        let cursor = first["cursor"].as_str().unwrap();
        let second =
            serde_json::to_value(history::list(&session, Some(cursor), None).await.unwrap())
                .unwrap();
        assert_eq!(second["rows"].as_array().unwrap().len(), 3);
        assert_eq!(second["rows"][2]["id"], root);
        for parent in parents {
            assert!(second["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["id"] == *parent));
            let detail = history::commit(&session, &merge, parent.as_str())
                .await
                .unwrap();
            let patch = diff::read(&session, diff::Side::Commit, &detail.version, 0, 1)
                .await
                .unwrap();
            assert!(patch.text.contains("+side") || patch.text.contains("+main"));
        }
        let detail = history::commit(&session, &root, None).await.unwrap();
        let patch = diff::read(&session, diff::Side::Commit, &detail.version, 0, 1)
            .await
            .unwrap();
        assert!(patch.text.contains("+root"));
        assert!(matches!(
            history::list(&session, Some(cursor), None).await,
            Err(Error::StateChanged)
        ));
    });
}

#[test]
fn verifies_parent_scope_and_linked_worktree() {
    let fixture = Fixture::new();
    let plain = fixture.0.join("nested");
    fs::create_dir(&plain).unwrap();
    assert_eq!(Scope::inspect(plain).unwrap().root, fixture.0);
    assert_eq!(
        Scope::inspect(fixture.0.join("does-not-exist")).err(),
        Some(Error::RepositoryUnavailable)
    );
    fixture.git(&["commit", "--allow-empty", "-m", "Root"]);
    fixture.git(&["worktree", "add", "-b", "linked", "linked"]);
    let scope = Scope::inspect(fixture.0.join("linked")).unwrap();
    assert_eq!(scope.root, fixture.0.join("linked"));
    assert_eq!(scope.common_dir, fixture.0.join(".git"));
    tauri::async_runtime::block_on(async {
        let session = Session::open("linked".into(), scope, Arc::new(Semaphore::new(2)))
            .await
            .unwrap();
        assert_eq!(
            status::read(&session).await.unwrap().branch.as_deref(),
            Some("linked")
        );
        session.git.close();
        assert!(matches!(
            status::read(&session).await,
            Err(Error::Cancelled)
        ));
    });
}

#[test]
fn reports_a_merge_conflict_without_resolving_it() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"base\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "Base"]);
        fixture.git(&["switch", "-c", "side"]);
        fixture.write("file", b"side\n");
        fixture.git(&["commit", "-am", "Side"]);
        fixture.git(&["switch", "main"]);
        fixture.write("file", b"main\n");
        fixture.git(&["commit", "-am", "Main"]);
        let merge = fixture.command(&["merge", "--no-edit", "side"]);
        assert_eq!(merge.status.code(), Some(1));
        let marker = fixture.0.join(".git/MERGE_HEAD");
        assert!(marker.is_file());
        let index = fs::read(fixture.0.join(".git/index")).unwrap();
        let session = fixture.open().await;
        let status = status::read(&session).await.unwrap();
        assert_eq!(status.operation, Some("merge"));
        let [file] = status.files.as_slice() else {
            panic!("expected one conflict")
        };
        assert!(file.conflict);
        let diff = diff::read(&session, diff::Side::Conflict, &status.version, file.id, 1)
            .await
            .unwrap();
        assert_eq!(diff.kind, "conflict");
        assert_eq!(index, fs::read(fixture.0.join(".git/index")).unwrap());
        assert!(marker.is_file());
    });
}

#[test]
fn stage_revalidates_the_reviewed_worktree_and_unstage_preserves_disk() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"base\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "Base"]);
        fixture.write("file", b"version A\n");
        let session = fixture.open().await;
        let initial = status::read(&session).await.unwrap();
        let [file] = initial.files.as_slice() else {
            panic!("expected one changed path")
        };
        let preview = diff::read(&session, diff::Side::Worktree, &initial.version, file.id, 1)
            .await
            .unwrap();
        fixture.write("file", b"version B\n");
        let stale = mutate_files(
            &session,
            FileMutationRequest {
                repo_id: session.id.clone(),
                expected_version: initial.version.clone(),
                files: vec![FileSelection {
                    file_id: file.id,
                    revision: preview.revision,
                }],
            },
            true,
        )
        .await;
        assert_eq!(stale.err(), Some(Error::StateChanged));
        assert!(fixture.git(&["diff", "--cached", "--name-only"]).is_empty());

        let current = status::read(&session).await.unwrap();
        let file = current.files.first().unwrap();
        let preview = diff::read(&session, diff::Side::Worktree, &current.version, file.id, 1)
            .await
            .unwrap();
        mutate_files(
            &session,
            FileMutationRequest {
                repo_id: session.id.clone(),
                expected_version: current.version,
                files: vec![FileSelection {
                    file_id: file.id,
                    revision: preview.revision,
                }],
            },
            true,
        )
        .await
        .unwrap();

        fixture.write("file", b"version C\n");
        let mixed = status::read(&session).await.unwrap();
        let file = mixed.files.first().unwrap();
        assert_eq!((file.index, file.worktree), (Some('M'), Some('M')));
        let working = diff::read(&session, diff::Side::Worktree, &mixed.version, file.id, 1)
            .await
            .unwrap();
        mutate_files(
            &session,
            FileMutationRequest {
                repo_id: session.id.clone(),
                expected_version: mixed.version,
                files: vec![FileSelection {
                    file_id: file.id,
                    revision: working.revision,
                }],
            },
            false,
        )
        .await
        .unwrap();
        let after = status::read(&session).await.unwrap();
        let [file] = after.files.as_slice() else {
            panic!("expected one remaining worktree change")
        };
        assert_eq!((file.index, file.worktree), (None, Some('M')));
        assert_eq!(fs::read(fixture.0.join("file")).unwrap(), b"version C\n");
    });
}

#[test]
fn discard_restores_the_worktree_from_the_index_and_rejects_stale_previews() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"base\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "Base"]);
        fixture.write("file", b"prepared\n");
        fixture.git(&["add", "file"]);
        fixture.write("file", b"pending\n");
        let session = fixture.open().await;
        let reviewed = status::read(&session).await.unwrap();
        let [file] = reviewed.files.as_slice() else {
            panic!("expected one partially staged path")
        };
        assert_eq!((file.index, file.worktree), (Some('M'), Some('M')));
        let preview = diff::read(
            &session,
            diff::Side::Worktree,
            &reviewed.version,
            file.id,
            1,
        )
        .await
        .unwrap();
        let revision = preview.revision.unwrap();

        fixture.write("file", b"changed after review\n");
        let stale = discard_worktree(
            &session,
            DiscardWorktreeRequest {
                repo_id: session.id.clone(),
                expected_version: reviewed.version,
                file_id: file.id,
                revision: revision.clone(),
            },
        )
        .await;
        assert_eq!(stale.err(), Some(Error::StateChanged));
        assert_eq!(
            fs::read(fixture.0.join("file")).unwrap(),
            b"changed after review\n"
        );
        assert_eq!(fixture.git(&["show", ":file"]), "prepared\n");

        let current = status::read(&session).await.unwrap();
        let [file] = current.files.as_slice() else {
            panic!("expected the changed path")
        };
        let preview = diff::read(&session, diff::Side::Worktree, &current.version, file.id, 1)
            .await
            .unwrap();
        let status = discard_worktree(
            &session,
            DiscardWorktreeRequest {
                repo_id: session.id.clone(),
                expected_version: current.version,
                file_id: file.id,
                revision: preview.revision.unwrap(),
            },
        )
        .await
        .unwrap();
        assert_eq!(fs::read(fixture.0.join("file")).unwrap(), b"prepared\n");
        assert_eq!(fixture.git(&["show", ":file"]), "prepared\n");
        let [file] = status.files.as_slice() else {
            panic!("expected the staged version to remain")
        };
        assert_eq!((file.index, file.worktree), (Some('M'), None));

        fixture.write("untracked", b"keep me\n");
        let current = status::read(&session).await.unwrap();
        let file = current.files.iter().find(|file| file.untracked).unwrap();
        let preview = diff::read(
            &session,
            diff::Side::Untracked,
            &current.version,
            file.id,
            1,
        )
        .await
        .unwrap();
        let rejected = discard_worktree(
            &session,
            DiscardWorktreeRequest {
                repo_id: session.id.clone(),
                expected_version: current.version,
                file_id: file.id,
                revision: preview.revision.unwrap(),
            },
        )
        .await;
        assert_eq!(rejected.err(), Some(Error::InvalidRequest));
        assert_eq!(fs::read(fixture.0.join("untracked")).unwrap(), b"keep me\n");
    });
}

#[test]
fn commit_uses_only_the_index_and_keeps_the_worktree_version() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"version A\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "Base"]);
        fixture.write("file", b"version B\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["config", "--local", "user.name", "Repository Identity"]);
        fixture.git(&[
            "config",
            "--local",
            "user.email",
            "repository@example.invalid",
        ]);
        fixture.write("file", b"version C\n");
        let session = fixture.open().await;
        let current = status::read(&session).await.unwrap();
        let [file] = current.files.as_slice() else {
            panic!("expected one partially staged path")
        };
        assert_eq!((file.index, file.worktree), (Some('M'), Some('M')));
        let result = create_commit_session(
            &session,
            CommitRequest {
                repo_id: session.id.clone(),
                expected_head: current.head,
                expected_index_version: current.index_version,
                message: "Save the prepared version\n".into(),
            },
            &fixture_identity(),
        )
        .await
        .unwrap();
        assert!(!result.commit_id.is_empty());
        assert_eq!(fixture.git(&["show", "HEAD:file"]), "version B\n");
        assert_eq!(
            fixture
                .git(&["show", "-s", "--format=%an <%ae>", "HEAD"])
                .trim(),
            "GitKraft Fixture <fixture@example.invalid>"
        );
        assert_eq!(
            fixture
                .git(&["config", "--local", "--get", "user.name"])
                .trim(),
            "Repository Identity"
        );
        assert_eq!(
            fixture
                .git(&["config", "--local", "--get", "user.email"])
                .trim(),
            "repository@example.invalid"
        );
        assert_eq!(fs::read(fixture.0.join("file")).unwrap(), b"version C\n");
        let [file] = result.status.files.as_slice() else {
            panic!("expected the later edit to remain pending")
        };
        assert_eq!((file.index, file.worktree), (None, Some('M')));
    });
}

#[test]
fn creates_the_first_commit_without_a_head() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("first.txt", b"first commit\n");
        fixture.git(&["add", "first.txt"]);
        let session = fixture.open().await;
        let current = status::read(&session).await.unwrap();
        assert_eq!(current.head, None);
        let result = create_commit_session(
            &session,
            CommitRequest {
                repo_id: session.id.clone(),
                expected_head: None,
                expected_index_version: current.index_version,
                message: "First saved change\n".into(),
            },
            &fixture_identity(),
        )
        .await
        .unwrap();
        assert_eq!(fixture.git(&["show", "HEAD:first.txt"]), "first commit\n");
        assert_eq!(result.status.files.len(), 0);
        assert_eq!(
            result.status.head.as_deref(),
            Some(result.commit_id.as_str())
        );
    });
}

#[cfg(unix)]
#[test]
fn rejected_commit_keeps_the_index_and_global_identity() {
    use std::os::unix::fs::PermissionsExt;

    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"prepared\n");
        fixture.git(&["add", "file"]);
        let session = fixture.open().await;
        let identity = fixture_identity();
        let staged = fixture.git(&["diff", "--cached", "--", "file"]);
        let hook = fixture.0.join(".git/hooks/pre-commit");
        fs::write(&hook, b"#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        let current = status::read(&session).await.unwrap();
        let result = create_commit_session(
            &session,
            CommitRequest {
                repo_id: session.id.clone(),
                expected_head: current.head,
                expected_index_version: current.index_version,
                message: "Keep this draft\n".into(),
            },
            &identity,
        )
        .await;
        assert_eq!(result.err(), Some(Error::GitFailed));
        assert_eq!(staged, fixture.git(&["diff", "--cached", "--", "file"]));
        assert!(!fixture
            .command(&["rev-parse", "--verify", "HEAD"])
            .status
            .success());
        assert_eq!(identity.name.as_deref(), Some("GitKraft Fixture"));
        assert_eq!(identity.email.as_deref(), Some("fixture@example.invalid"));
    });
}

async fn collaborate(
    session: &Session,
    action: collaboration::Action,
) -> Result<collaboration::Snapshot, Error> {
    let current = collaboration::snapshot(session).await?;
    collaboration::update(
        session,
        &current.version,
        action,
        &fixture_identity(),
        |_| {},
    )
    .await
}

#[test]
fn collaboration_exchanges_commits_and_single_tag_and_preserves_divergence() {
    use collaboration::Action;
    tauri::async_runtime::block_on(async {
        let workspace = Fixture::new();
        let remote = workspace.0.join("remoto bare");
        let url = remote.to_str().unwrap();
        workspace.git(&["init", "--bare", "--initial-branch=main", url]);

        let a = Fixture::new();
        a.write("base", b"base\n");
        a.git(&["add", "base"]);
        a.git(&["commit", "-m", "base"]);
        let sa = a.open().await;
        collaborate(
            &sa,
            Action::AddRemote {
                name: "origin".into(),
                url: url.into(),
            },
        )
        .await
        .unwrap();
        let publish_branch = || Action::Push {
            name: "origin".into(),
            source: "refs/heads/main".into(),
            destination: "refs/heads/main".into(),
        };
        collaborate(&sa, publish_branch()).await.unwrap();

        let b = Fixture::new();
        fs::remove_dir_all(b.0.join(".git")).unwrap();
        collaboration::clone_into(&sa.git, &b.0, url, url)
            .await
            .unwrap();
        let sb = b.open().await;
        assert_eq!(b.git(&["rev-parse", "HEAD"]), a.git(&["rev-parse", "HEAD"]));
        let initial = a.git(&["rev-parse", "HEAD"]).trim().to_owned();

        let old = collaboration::snapshot(&sa).await.unwrap();
        collaborate(
            &sa,
            Action::CreateBranch {
                name: "refs/heads/topic".into(),
                start: initial.clone(),
            },
        )
        .await
        .unwrap();
        assert!(matches!(
            collaboration::update(
                &sa,
                &old.version,
                Action::DeleteBranch {
                    name: "refs/heads/topic".into()
                },
                &fixture_identity(),
                |_| {}
            )
            .await,
            Err(Error::StateChanged)
        ));
        collaborate(
            &sa,
            Action::SwitchBranch {
                name: "refs/heads/topic".into(),
            },
        )
        .await
        .unwrap();
        collaborate(
            &sa,
            Action::RenameBranch {
                name: "refs/heads/topic".into(),
                destination: "refs/heads/renamed".into(),
            },
        )
        .await
        .unwrap();
        collaborate(
            &sa,
            Action::SwitchBranch {
                name: "refs/heads/main".into(),
            },
        )
        .await
        .unwrap();
        collaborate(
            &sa,
            Action::DeleteBranch {
                name: "refs/heads/renamed".into(),
            },
        )
        .await
        .unwrap();

        let fetch = || Action::Fetch {
            name: "origin".into(),
        };
        collaborate(&sa, fetch()).await.unwrap();
        collaborate(
            &sa,
            Action::SetUpstream {
                name: "refs/heads/main".into(),
                upstream: Some("refs/remotes/origin/main".into()),
            },
        )
        .await
        .unwrap();

        a.git(&["config", "user.name", "Tag fixture"]);
        a.git(&["config", "user.email", "tag@example.invalid"]);
        collaborate(
            &sa,
            Action::CreateTag {
                name: "refs/tags/v1".into(),
                start: initial.clone(),
                message: Some("release".into()),
            },
        )
        .await
        .unwrap();
        collaborate(
            &sa,
            Action::CreateTag {
                name: "refs/tags/local".into(),
                start: initial.clone(),
                message: None,
            },
        )
        .await
        .unwrap();
        let publish_tag = || Action::Push {
            name: "origin".into(),
            source: "refs/tags/v1".into(),
            destination: "refs/tags/v1".into(),
        };
        collaborate(&sa, publish_tag()).await.unwrap();
        assert!(workspace
            .git(&["--git-dir", url, "tag", "--list"])
            .eq("v1\n"));
        let published_tag = workspace.git(&["--git-dir", url, "rev-parse", "refs/tags/v1"]);
        collaborate(
            &sa,
            Action::DeleteTag {
                name: "refs/tags/v1".into(),
            },
        )
        .await
        .unwrap();
        collaborate(
            &sa,
            Action::CreateTag {
                name: "refs/tags/v1".into(),
                start: initial,
                message: None,
            },
        )
        .await
        .unwrap();
        assert!(matches!(
            collaborate(&sa, publish_tag()).await,
            Err(Error::PushRejected)
        ));
        assert_eq!(
            workspace.git(&["--git-dir", url, "rev-parse", "refs/tags/v1"]),
            published_tag
        );

        a.write("shared", b"shared\n");
        a.git(&["add", "shared"]);
        a.git(&["commit", "-m", "share via GitKraft"]);
        collaborate(&sa, publish_branch()).await.unwrap();
        collaborate(&sb, fetch()).await.unwrap();
        collaborate(&sb, Action::Integrate).await.unwrap();
        assert_eq!(a.git(&["rev-parse", "HEAD"]), b.git(&["rev-parse", "HEAD"]));
        assert!(b.git(&["tag", "--list"]).contains("v1"));

        a.write("from-a", b"A\n");
        a.git(&["add", "from-a"]);
        a.git(&["commit", "-m", "divergence A"]);
        b.write("from-b", b"B\n");
        b.git(&["add", "from-b"]);
        b.git(&["commit", "-m", "divergence B"]);
        b.write("local", b"staged\n");
        b.git(&["add", "local"]);
        b.write("local", b"working\n");
        let stage = b.git(&["show", ":local"]);
        let head = b.git(&["rev-parse", "HEAD"]);
        // B reviews publication before A advances the remote.
        let reviewed = collaboration::snapshot(&sb).await.unwrap();
        collaborate(&sa, publish_branch()).await.unwrap();
        assert!(matches!(
            collaboration::update(
                &sb,
                &reviewed.version,
                publish_branch(),
                &fixture_identity(),
                |_| {}
            )
            .await,
            Err(Error::PushRejected)
        ));
        collaborate(&sb, fetch()).await.unwrap();
        assert!(matches!(
            collaborate(&sb, Action::Integrate).await,
            Err(Error::Diverged)
        ));
        assert_eq!(b.git(&["rev-parse", "HEAD"]), head);
        assert_eq!(
            workspace.git(&["--git-dir", url, "rev-parse", "main"]),
            a.git(&["rev-parse", "HEAD"])
        );
        assert_eq!(b.git(&["show", ":local"]), stage);
        assert_eq!(fs::read(b.0.join("local")).unwrap(), b"working\n");
    });
}

#[test]
fn searches_beyond_graph_page_and_compares_in_both_directions() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file", b"base\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "unique needle"]);
        let base = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.write("file", b"target\n");
        fixture.git(&["add", "file"]);
        fixture.git(&["commit", "-m", "target"]);
        let target = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        let mut previous = target.clone();
        for n in 0..105 {
            previous = fixture
                .git(&[
                    "commit-tree",
                    "HEAD^{tree}",
                    "-p",
                    &previous,
                    "-m",
                    &format!("commit {n}"),
                ])
                .trim()
                .to_owned();
        }
        fixture.git(&["update-ref", "refs/heads/main", &previous]);
        let session = fixture.open().await;
        let graph =
            serde_json::to_value(history::list(&session, None, None).await.unwrap()).unwrap();
        assert!(!graph["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == base));
        let search_started = Instant::now();
        let search =
            serde_json::to_value(history::search(&session, "NEEDLE", None).await.unwrap()).unwrap();
        eprintln!(
            "H3 search through 107 commits: {:?}",
            search_started.elapsed()
        );
        assert_eq!(search["rows"][0]["id"], base);
        let context = serde_json::to_value(
            history::graph(&session, None, None, Some(&base))
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(context["rows"][0]["id"], base);

        for (left, right, removed, added) in [
            (&base, &target, "-base", "+target"),
            (&target, &base, "-target", "+base"),
        ] {
            let compare_started = Instant::now();
            let compare =
                serde_json::to_value(history::compare(&session, left, right).await.unwrap())
                    .unwrap();
            let version = compare["version"].as_str().unwrap();
            let patch = diff::read(&session, diff::Side::Comparison, version, 0, 1)
                .await
                .unwrap()
                .text;
            eprintln!(
                "H3 comparison and single-file patch: {:?}",
                compare_started.elapsed()
            );
            assert!(patch.lines().any(|line| line == removed));
            assert!(patch.lines().any(|line| line == added));
        }
    });
}

#[test]
fn applies_only_the_reviewed_text_hunk_and_rejects_a_stale_review() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        let base = (1..=30).map(|n| format!("line {n}\n")).collect::<String>();
        fixture.write("file.txt", base.as_bytes());
        fixture.git(&["add", "file.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        let mut changed = base.lines().map(str::to_owned).collect::<Vec<_>>();
        changed[1] = "first change".into();
        changed[27] = "second change".into();
        fixture.write("file.txt", format!("{}\n", changed.join("\n")).as_bytes());
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let review = diff::read(&session, diff::Side::Worktree, &state.version, 0, 1)
            .await
            .unwrap();
        assert_eq!(review.hunks.len(), 2, "separated edits form two hunks");
        let selected = review.hunks[0].id.clone();
        hunks::apply(&session, &selected, hunks::Action::Stage)
            .await
            .unwrap();
        let staged = fixture.git(&["show", ":file.txt"]);
        let working = fs::read_to_string(fixture.0.join("file.txt")).unwrap();
        assert!(staged.contains("first change"));
        assert!(!staged.contains("second change"));
        assert!(working.contains("second change"));

        let mixed = status::read(&session).await.unwrap();
        let staged_diff = diff::read(&session, diff::Side::Index, &mixed.version, 0, 1)
            .await
            .unwrap();
        assert_eq!(staged_diff.hunks.len(), 1);
        hunks::apply(&session, &staged_diff.hunks[0].id, hunks::Action::Unstage)
            .await
            .unwrap();
        assert!(fixture
            .git(&["diff", "--cached", "--", "file.txt"])
            .is_empty());
        assert!(fixture
            .git(&["diff", "--", "file.txt"])
            .contains("first change"));

        let pending = status::read(&session).await.unwrap();
        let pending_diff = diff::read(&session, diff::Side::Worktree, &pending.version, 0, 1)
            .await
            .unwrap();
        assert_eq!(pending_diff.hunks.len(), 2);
        hunks::apply(&session, &pending_diff.hunks[0].id, hunks::Action::Discard)
            .await
            .unwrap();
        let after_discard = fs::read_to_string(fixture.0.join("file.txt")).unwrap();
        assert!(!after_discard.contains("first change"));
        assert!(after_discard.contains("second change"));

        let current = status::read(&session).await.unwrap();
        let index_before_stale = fixture.git(&["show", ":file.txt"]);
        let review = diff::read(&session, diff::Side::Worktree, &current.version, 0, 1)
            .await
            .unwrap();
        let stale = review.hunks[0].id.clone();
        fixture.write("file.txt", b"external update\n");
        assert_eq!(
            hunks::apply(&session, &stale, hunks::Action::Stage)
                .await
                .err(),
            Some(Error::StateChanged)
        );
        assert_eq!(fixture.git(&["show", ":file.txt"]), index_before_stale);
        assert_eq!(
            fs::read(fixture.0.join("file.txt")).unwrap(),
            b"external update\n"
        );
    });
}

#[test]
fn reflog_worktrees_and_guided_reset_preserve_the_reviewed_state() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("sample.txt", b"base\n");
        fixture.git(&["add", "sample.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        let base = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.write("sample.txt", b"recoverable\n");
        fixture.git(&["add", "sample.txt"]);
        fixture.git(&["commit", "-m", "recoverable commit"]);
        let lost = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.git(&["reset", "--hard", &base]);

        let session = fixture.open().await;
        let page = advanced::reflog(&session, None).await.unwrap();
        assert!(page.entries.iter().any(|entry| entry.id == lost));

        let state = status::read(&session).await.unwrap();
        let rescue = operations::review(
            &session,
            state.version,
            operations::Action::RecoverBranch {
                name: "recovered".into(),
                id: lost.clone(),
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&rescue))
            .await
            .unwrap();
        assert_eq!(
            fixture.git(&["rev-parse", "refs/heads/recovered"]).trim(),
            lost
        );
        assert_eq!(fixture.git(&["rev-parse", "HEAD"]).trim(), base);
        assert_eq!(fixture.git(&["show", "HEAD:sample.txt"]), "base\n");

        fixture.git(&["branch", "next", &lost]);
        let state = status::read(&session).await.unwrap();
        let reset = operations::review(
            &session,
            state.version,
            operations::Action::Reset {
                mode: "soft".into(),
                id: lost.clone(),
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&reset))
            .await
            .unwrap();
        assert_eq!(fixture.git(&["rev-parse", "HEAD"]).trim(), lost);
        assert_eq!(fixture.git(&["show", ":sample.txt"]), "base\n");
        assert_eq!(fixture.git(&["show", "HEAD:sample.txt"]), "recoverable\n");

        let state = status::read(&session).await.unwrap();
        let reset = operations::review(
            &session,
            state.version,
            operations::Action::Reset {
                mode: "mixed".into(),
                id: base.clone(),
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&reset))
            .await
            .unwrap();
        assert_eq!(fixture.git(&["rev-parse", "HEAD"]).trim(), base);
        assert_eq!(fixture.git(&["show", "HEAD:sample.txt"]), "base\n");

        let state = status::read(&session).await.unwrap();
        let reset = operations::review(
            &session,
            state.version,
            operations::Action::Reset {
                mode: "hard".into(),
                id: lost.clone(),
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&reset))
            .await
            .unwrap();
        assert_eq!(fixture.git(&["show", "HEAD:sample.txt"]), "recoverable\n");

        let linked_path = fixture.0.with_file_name("gitkraft-linked-worktree");
        let linked = linked_path.to_str().unwrap();
        fixture.git(&["worktree", "add", "-b", "linked", linked, &base]);
        let list = advanced::worktrees(&session).await.unwrap();
        assert_eq!(list.entries.len(), 2);
        assert!(list.entries.iter().any(|item| item.current));
        assert!(list
            .entries
            .iter()
            .any(|item| item.branch.as_deref() == Some("refs/heads/linked") && item.clean));
        fs::write(
            linked_path.join("only-linked.txt"),
            b"private to worktree\n",
        )
        .unwrap();
        assert!(!fixture.0.join("only-linked.txt").exists());
        let list = advanced::worktrees(&session).await.unwrap();
        let linked_entry = list
            .entries
            .iter()
            .find(|item| item.branch.as_deref() == Some("refs/heads/linked"))
            .unwrap();
        assert!(!linked_entry.clean);
        let rejected =
            advanced::remove_worktree_session(&session, &list.version, linked_entry.id).await;
        assert!(matches!(rejected, Err(Error::LocalChanges)));
        assert!(linked_path.join("only-linked.txt").exists());
        fs::remove_file(linked_path.join("only-linked.txt")).unwrap();
        let list = advanced::worktrees(&session).await.unwrap();
        let linked_id = list
            .entries
            .iter()
            .find(|item| item.branch.as_deref() == Some("refs/heads/linked"))
            .unwrap()
            .id;
        let result = advanced::remove_worktree_session(&session, &list.version, linked_id)
            .await
            .unwrap();
        assert_eq!(result.entries.len(), 1);
        assert!(!linked_path.exists());
    });
}

#[test]
#[ignore = "manual H5 performance baseline; set GITKRAFT_H5_LARGE=1 for the large fixture"]
fn measure_h5_history_and_file_queries_in_a_synthetic_repository() {
    tauri::async_runtime::block_on(async {
        fn summary(mut samples: Vec<Duration>) -> (Duration, Duration) {
            samples.sort_unstable();
            let median = samples[samples.len() / 2];
            let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
            (median, p95)
        }

        let fixture = Fixture::new();
        let large_sample = std::env::var_os("GITKRAFT_H5_LARGE").is_some();
        let commit_count = std::env::var("GITKRAFT_H5_COMMITS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(10_000usize);
        let tracked_file_count = std::env::var("GITKRAFT_H5_FILES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(5_001usize);
        assert!(commit_count >= 3);
        assert!(tracked_file_count >= if large_sample { 2 } else { 1 });

        let main_updates = if large_sample {
            commit_count - 3
        } else {
            commit_count - 1
        };
        let sample_path = if large_sample {
            "history/sample.txt"
        } else {
            "sample.txt"
        };
        let sample_blob_count = main_updates + 1;
        let mut stream = String::with_capacity(commit_count * 180 + tracked_file_count * 50);
        eprintln!(
            "H5 fixture: building fast-import data for {commit_count} commits and {tracked_file_count} files"
        );
        for index in 0..sample_blob_count {
            let mark = index + 1;
            let content = format!("version {index}\n");
            stream.push_str(&format!(
                "blob\nmark :{mark}\ndata {}\n{}\n",
                content.len(),
                content
            ));
        }
        let merge_base_blob = if large_sample {
            let mark = commit_count - 1;
            let content = "base\n";
            stream.push_str(&format!(
                "blob\nmark :{mark}\ndata {}\n{}\n",
                content.len(),
                content
            ));
            let mark = commit_count;
            let content = "merged side branch\n";
            stream.push_str(&format!(
                "blob\nmark :{mark}\ndata {}\n{}\n",
                content.len(),
                content
            ));
            Some((commit_count - 1, commit_count))
        } else {
            None
        };
        let first_commit = commit_count + 1;
        let subject = "H5 base";
        stream.push_str(&format!(
            "commit refs/heads/main\nmark :{first_commit}\nauthor Fixture <fixture@example.invalid> 1700000000 +0000\ncommitter Fixture <fixture@example.invalid> 1700000000 +0000\ndata {}\n{}\n",
            subject.len(),
            subject
        ));
        stream.push_str(&format!("M 100644 :1 {sample_path}\n"));
        if let Some((base_blob, _)) = merge_base_blob {
            stream.push_str(&format!("M 100644 :{base_blob} history/merge.txt\n"));
        }
        let additional_files = tracked_file_count - if large_sample { 2 } else { 1 };
        for index in 0..additional_files {
            let path = if large_sample {
                format!("bulk/{:03}/file-{index:05}.txt", index / 500)
            } else {
                format!("file-{index:05}.txt")
            };
            stream.push_str(&format!("M 100644 :1 {path}\n"));
        }
        stream.push('\n');
        let mut parent = first_commit;
        for index in 1..=main_updates {
            let blob = index + 1;
            let commit = commit_count + index + 1;
            let subject = format!("H5 revision {index}");
            stream.push_str(&format!(
                "commit refs/heads/main\nmark :{commit}\nauthor Fixture <fixture@example.invalid> 1700000000 +0000\ncommitter Fixture <fixture@example.invalid> 1700000000 +0000\ndata {}\n{}\nfrom :{parent}\nM 100644 :{blob} {sample_path}\n\n",
                subject.len(),
                subject
            ));
            parent = commit;
        }

        if let Some((_, side_blob)) = merge_base_blob {
            let side_commit = 2 * commit_count - 1;
            let merge_commit = 2 * commit_count;
            let side_subject = "H5 synthetic side branch";
            stream.push_str(&format!(
                "commit refs/heads/h5-side\nmark :{side_commit}\nauthor Fixture <fixture@example.invalid> 1700000000 +0000\ncommitter Fixture <fixture@example.invalid> 1700000000 +0000\ndata {}\n{}\nfrom :{first_commit}\nM 100644 :{side_blob} history/merge.txt\n\n",
                side_subject.len(),
                side_subject
            ));
            let merge_subject = "H5 synthetic merge";
            stream.push_str(&format!(
                "commit refs/heads/main\nmark :{merge_commit}\nauthor Fixture <fixture@example.invalid> 1700000000 +0000\ncommitter Fixture <fixture@example.invalid> 1700000000 +0000\ndata {}\n{}\nfrom :{parent}\nmerge :{side_commit}\nM 100644 :{side_blob} history/merge.txt\n\n",
                merge_subject.len(),
                merge_subject
            ));
        }

        eprintln!(
            "H5 fixture: importing {commit_count} commits and {tracked_file_count} tracked files ({}-byte fast-import stream)",
            stream.len()
        );

        let mut command = Command::new(crate::git::executable().unwrap());
        command
            .current_dir(&fixture.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", fixture.0.join("no-global-config"))
            .args(["fast-import", "--quiet"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        let mut child = command.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stream.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "fast-import failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        eprintln!("H5 fixture: fast-import completed; checking repository dimensions");

        assert_eq!(
            fixture
                .git(&["rev-list", "--count", "main"])
                .trim()
                .parse::<usize>()
                .unwrap(),
            commit_count
        );
        assert_eq!(
            fixture
                .git(&["ls-tree", "-r", "--name-only", "-z", "main"])
                .split('\0')
                .filter(|path| !path.is_empty())
                .count(),
            tracked_file_count
        );

        if large_sample {
            assert_eq!(
                fixture
                    .git(&["rev-list", "--merges", "--count", "main"])
                    .trim(),
                "1"
            );
            fixture.git(&["reset", "--hard", "main"]);
            for index in 0..1_000 {
                let path = format!("bulk/{:03}/file-{index:05}.txt", index / 500);
                fs::write(fixture.0.join(path), format!("modified {index}\n")).unwrap();
            }
        }

        eprintln!("H5 fixture ready; starting warm backend queries");

        let warmup = fixture.open().await;
        warmup.git.close();
        let mut open_samples = Vec::new();
        for _ in 0..30 {
            let start = Instant::now();
            let session = fixture.open().await;
            open_samples.push(start.elapsed());
            session.git.close();
        }
        let session = fixture.open().await;
        let mut status_samples = Vec::new();
        let status = status::read(&session).await.unwrap();
        assert_eq!(
            status.files.len(),
            if large_sample {
                1_000
            } else {
                tracked_file_count
            }
        );
        let _ = status::read(&session).await.unwrap();
        for _ in 0..30 {
            let start = Instant::now();
            let _ = status::read(&session).await.unwrap();
            status_samples.push(start.elapsed());
        }
        let _ = history::list(&session, None, None).await.unwrap();
        let mut graph_samples = Vec::new();
        for _ in 0..30 {
            let start = Instant::now();
            let _ = history::list(&session, None, None).await.unwrap();
            graph_samples.push(start.elapsed());
        }
        let page = history::list(&session, None, None).await.unwrap();
        let latest = serde_json::to_value(page).unwrap()["rows"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let file_commit = if large_sample {
            fixture.git(&["rev-parse", "HEAD^"]).trim().to_owned()
        } else {
            latest
        };
        let commit = history::commit(&session, &file_commit, None).await.unwrap();
        let file = commit.files.first().unwrap();
        let file_context = advanced::FileContext::Commit {
            version: commit.version,
            file_id: file.id,
        };
        let mut file_history_samples = Vec::new();
        let file_history = advanced::file_history(&session, file_context.clone(), None)
            .await
            .unwrap();
        for _ in 0..30 {
            let start = Instant::now();
            let _ = advanced::file_history(&session, file_context.clone(), None)
                .await
                .unwrap();
            file_history_samples.push(start.elapsed());
        }
        assert_eq!(file_history.rows.len(), 100);
        let blame = advanced::blame(&session, &file_context).await.unwrap();
        assert_eq!(blame.lines.len(), 1);
        let mut blame_samples = Vec::new();
        for _ in 0..30 {
            let start = Instant::now();
            let _ = advanced::blame(&session, &file_context).await.unwrap();
            blame_samples.push(start.elapsed());
        }
        let reflog = advanced::reflog(&session, None).await.unwrap();
        let mut reflog_samples = Vec::new();
        for _ in 0..30 {
            let start = Instant::now();
            let _ = advanced::reflog(&session, None).await.unwrap();
            reflog_samples.push(start.elapsed());
        }
        let worktrees = advanced::worktrees(&session).await.unwrap();
        let mut worktree_samples = Vec::new();
        for _ in 0..30 {
            let start = Instant::now();
            let _ = advanced::worktrees(&session).await.unwrap();
            worktree_samples.push(start.elapsed());
        }
        assert!(!reflog.entries.is_empty());
        assert_eq!(worktrees.entries.len(), 1);
        let open_summary = summary(open_samples);
        let status_summary = summary(status_samples);
        let graph_summary = summary(graph_samples);
        let file_history_summary = summary(file_history_samples);
        let blame_summary = summary(blame_samples);
        let reflog_summary = summary(reflog_samples);
        let worktree_summary = summary(worktree_samples);
        eprintln!(
            "H5 {} commits / {} files; 30 warm samples; med/p95 open={:?}/{:?}, status={:?}/{:?}, graph100={:?}/{:?}, file_history100={:?}/{:?}, blame={:?}/{:?}, reflog={:?}/{:?}, worktrees={:?}/{:?}",
            commit_count,
            tracked_file_count,
            open_summary.0,
            open_summary.1,
            status_summary.0,
            status_summary.1,
            graph_summary.0,
            graph_summary.1,
            file_history_summary.0,
            file_history_summary.1,
            blame_summary.0,
            blame_summary.1,
            reflog_summary.0,
            reflog_summary.1,
            worktree_summary.0,
            worktree_summary.1,
        );
    });
}

#[test]
fn file_history_follows_renames_and_blame_attributes_lines() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write(
            "old name.txt",
            b"first line\nsecond line\nthird line\nfourth line\n",
        );
        fixture.git(&["add", "old name.txt"]);
        fixture.git(&["commit", "-m", "initial file"]);
        let initial = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.git(&["mv", "old name.txt", "new name.txt"]);
        fixture.write(
            "new name.txt",
            b"first line\nchanged line\nthird line\nfourth line\n",
        );
        fixture.git(&["add", "new name.txt"]);
        fixture.git(&["commit", "-m", "rename and edit"]);
        let latest = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        let session = fixture.open().await;
        let commit = history::commit(&session, &latest, None).await.unwrap();
        let file = commit.files.first().unwrap();
        let context = advanced::FileContext::Commit {
            version: commit.version,
            file_id: file.id,
        };
        let page = advanced::file_history(&session, context, None)
            .await
            .unwrap();
        assert_eq!(page.rows.len(), 2);
        assert_eq!(page.rows[0].id, latest);
        assert_eq!(page.rows[1].id, initial);

        let commit = history::commit(&session, &latest, None).await.unwrap();
        let blame = advanced::blame(
            &session,
            &advanced::FileContext::Commit {
                version: commit.version,
                file_id: commit.files[0].id,
            },
        )
        .await
        .unwrap();
        assert_eq!(blame.lines.len(), 4);
        assert_eq!(blame.lines[0].content, "first line");
        assert_eq!(blame.lines[1].content, "changed line");
        assert_eq!(blame.lines[0].id, initial);
        assert_eq!(blame.lines[1].id, latest);
    });
}

#[test]
fn pages_large_untracked_text_without_gaps_or_duplicate_bytes() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        let content = (0..18_000)
            .map(|n| format!("line-{n:05}-abcdefghijklmnopqrstuvwxyz0123456789\n"))
            .collect::<String>();
        fixture.write("large.txt", content.as_bytes());
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let first = diff::read(&session, diff::Side::Untracked, &state.version, 0, 1)
            .await
            .unwrap();
        assert!(first.can_expand);
        assert!(first.truncated);
        let mut combined = first.text;
        let mut offset = first.next_offset.unwrap();
        let mut pages = 1;
        loop {
            let page = diff::page(
                &session,
                diff::Side::Untracked,
                &state.version,
                0,
                1,
                offset,
            )
            .await
            .unwrap();
            combined.push_str(&page.text);
            pages += 1;
            if !page.can_expand {
                break;
            }
            offset = page.next_offset.unwrap();
        }
        assert!(pages > 1);
        assert_eq!(combined, content);
    });
}

#[test]
fn stash_review_restores_staged_and_unstaged_separately_and_drop_is_explicit() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file.txt", b"base\n");
        fixture.git(&["add", "file.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        fixture.write("file.txt", b"staged\n");
        fixture.git(&["add", "file.txt"]);
        fixture.write("file.txt", b"working\n");
        fixture.write("new.txt", b"untracked\n");
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let preview = operations::review(
            &session,
            state.version,
            operations::Action::SaveStash {
                message: "reviewed stash".into(),
                include_untracked: false,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        assert!(serde_json::to_value(&preview).unwrap()["excluded"]
            .as_array()
            .unwrap()
            .iter()
            .any(|path| path == "new.txt"));
        let clean = operations::execute(&session, &operation_token(&preview))
            .await
            .unwrap();
        assert!(clean.files.iter().all(|file| file.untracked));
        assert_eq!(fs::read(fixture.0.join("new.txt")).unwrap(), b"untracked\n");
        let list = stash::list(&session).await.unwrap();
        assert_eq!(list.entries.len(), 1);
        let detail = stash::detail(&session, &list.entries[0].id).await.unwrap();
        let detail = serde_json::to_value(&detail).unwrap();
        assert!(detail[0]["content"].as_str().unwrap().contains("staged"));
        assert!(detail[1]["content"].as_str().unwrap().contains("working"));

        let apply = operations::review(
            &session,
            clean.version,
            operations::Action::ApplyStash {
                version: list.version.clone(),
                position: 0,
                restore_index: true,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        let restored = operations::execute(&session, &operation_token(&apply))
            .await
            .unwrap();
        assert!(fixture
            .git(&["diff", "--cached", "--", "file.txt"])
            .contains("+staged"));
        assert!(fixture
            .git(&["diff", "--", "file.txt"])
            .contains("+working"));
        let updated_list = stash::list(&session).await.unwrap();
        let drop = operations::review(
            &session,
            restored.version,
            operations::Action::DropStash {
                version: updated_list.version,
                position: 0,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&drop))
            .await
            .unwrap();
        assert!(stash::list(&session).await.unwrap().entries.is_empty());
    });
}

#[test]
fn stash_can_include_untracked_files_when_explicitly_requested() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("tracked.txt", b"base\n");
        fixture.git(&["add", "tracked.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        fixture.write("new.txt", b"new file\n");
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let preview = operations::review(
            &session,
            state.version,
            operations::Action::SaveStash {
                message: "include new files".into(),
                include_untracked: true,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&preview))
            .await
            .unwrap();
        assert!(!fixture.0.join("new.txt").exists());
        let list = stash::list(&session).await.unwrap();
        let detail =
            serde_json::to_value(stash::detail(&session, &list.entries[0].id).await.unwrap())
                .unwrap();
        assert_eq!(detail.as_array().unwrap().len(), 3);
        assert!(detail[2]["content"].as_str().unwrap().contains("new file"));
    });
}

#[test]
fn merge_review_combines_diverged_branches_and_local_changes_block_integration() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("base.txt", b"base\n");
        fixture.git(&["add", "base.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        fixture.git(&["branch", "side"]);
        fixture.write("main.txt", b"main\n");
        fixture.git(&["add", "main.txt"]);
        fixture.git(&["commit", "-m", "main"]);
        fixture.git(&["checkout", "side"]);
        fixture.write("side.txt", b"side\n");
        fixture.git(&["add", "side.txt"]);
        fixture.git(&["commit", "-m", "side"]);
        fixture.git(&["checkout", "main"]);
        let target = fixture
            .git(&["rev-parse", "refs/heads/side"])
            .trim()
            .to_owned();
        let session = fixture.open().await;
        fixture.write("base.txt", b"local pending\n");
        let changed = status::read(&session).await.unwrap();
        assert_eq!(
            operations::review(
                &session,
                changed.version.clone(),
                operations::Action::Merge {
                    source: "refs/heads/side".into(),
                    id: target.clone()
                },
                fixture_identity(),
            )
            .await
            .err(),
            Some(Error::LocalChanges)
        );
        fixture.git(&["checkout", "--", "base.txt"]);
        let state = status::read(&session).await.unwrap();
        let preview = operations::review(
            &session,
            state.version,
            operations::Action::Merge {
                source: "refs/heads/side".into(),
                id: target,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        let details = serde_json::to_value(&preview).unwrap();
        assert!(!details["incoming"].as_array().unwrap().is_empty());
        assert!(!details["outgoing"].as_array().unwrap().is_empty());
        let merged = operations::execute(&session, &operation_token(&preview))
            .await
            .unwrap();
        assert_eq!(merged.operation, None);
        assert_eq!(
            fixture
                .git(&["rev-list", "--parents", "-n", "1", "HEAD"])
                .trim()
                .split(' ')
                .count(),
            3
        );
    });
}

#[test]
fn rebase_pause_can_be_reopened_resolved_and_continued() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file.txt", b"base\n");
        fixture.git(&["add", "file.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        fixture.git(&["branch", "topic"]);
        fixture.git(&["checkout", "topic"]);
        fixture.write("file.txt", b"topic\n");
        fixture.git(&["commit", "-am", "topic"]);
        fixture.git(&["checkout", "main"]);
        fixture.write("file.txt", b"main\n");
        fixture.git(&["commit", "-am", "main"]);
        let target = fixture
            .git(&["rev-parse", "refs/heads/topic"])
            .trim()
            .to_owned();
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let preview = operations::review(
            &session,
            state.version,
            operations::Action::Rebase {
                source: "refs/heads/topic".into(),
                id: target,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        assert_eq!(
            operations::execute(&session, &operation_token(&preview))
                .await
                .err(),
            Some(Error::Paused)
        );
        let paused = status::read(&session).await.unwrap();
        assert_eq!(paused.operation, Some("rebase"));
        let file_id = paused.files.iter().find(|file| file.conflict).unwrap().id;
        let conflict = conflicts::inspect(&session, &paused.version, file_id)
            .await
            .unwrap();
        assert_eq!(conflict.kind, "text");
        assert!(conflict.base.is_some() && conflict.ours.is_some() && conflict.theirs.is_some());
        fixture.write("file.txt", b"external update\n");
        let stale_save = conflicts::save_locked(
            &session,
            &conflicts::ResolutionRequest {
                repo_id: "fixture".into(),
                expected_version: paused.version.clone(),
                file_id,
                expected_revision: conflict.result_revision.clone(),
                content: "must not overwrite\n".into(),
            },
        )
        .await;
        assert_eq!(stale_save.err(), Some(Error::StateChanged));
        assert_eq!(
            fs::read(fixture.0.join("file.txt")).unwrap(),
            b"external update\n"
        );
        let updated_status = status::read(&session).await.unwrap();
        let fresh_conflict = conflicts::inspect(&session, &updated_status.version, file_id)
            .await
            .unwrap();
        let saved = conflicts::save_locked(
            &session,
            &conflicts::ResolutionRequest {
                repo_id: "fixture".into(),
                expected_version: updated_status.version,
                file_id,
                expected_revision: fresh_conflict.result_revision,
                content: "resolved\n".into(),
            },
        )
        .await
        .unwrap();
        assert!(saved.files.iter().any(|file| file.conflict));
        let updated_conflict = conflicts::inspect(&session, &saved.version, file_id)
            .await
            .unwrap();
        assert_eq!(updated_conflict.result, "resolved\n");
        let resolved = conflicts::mark_locked(
            &session,
            &conflicts::MarkRequest {
                repo_id: "fixture".into(),
                expected_version: saved.version,
                file_id,
                expected_revision: updated_conflict.result_revision,
                deleted: false,
            },
        )
        .await
        .unwrap();
        assert!(resolved.files.iter().all(|file| !file.conflict));
        let resume = operations::review(
            &session,
            resolved.version,
            operations::Action::Continue,
            fixture_identity(),
        )
        .await
        .unwrap();
        let finished = operations::execute(&session, &operation_token(&resume))
            .await
            .unwrap();
        assert_eq!(finished.operation, None);
        assert_eq!(fixture.git(&["show", "HEAD:file.txt"]), "resolved\n");
    });
}

#[test]
fn binary_conflict_can_select_a_complete_side_before_rebase_continues() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file.bin", &[0, 1, 2]);
        fixture.git(&["add", "file.bin"]);
        fixture.git(&["commit", "-m", "base"]);
        fixture.git(&["branch", "topic"]);
        fixture.git(&["checkout", "topic"]);
        fixture.write("file.bin", &[0, 2, 3]);
        fixture.git(&["commit", "-am", "topic binary"]);
        fixture.git(&["checkout", "main"]);
        fixture.write("file.bin", &[0, 3, 4]);
        fixture.git(&["commit", "-am", "main binary"]);
        let target = fixture
            .git(&["rev-parse", "refs/heads/topic"])
            .trim()
            .to_owned();
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let rebase = operations::review(
            &session,
            state.version,
            operations::Action::Rebase {
                source: "refs/heads/topic".into(),
                id: target,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        assert_eq!(
            operations::execute(&session, &operation_token(&rebase))
                .await
                .err(),
            Some(Error::Paused)
        );
        let paused = status::read(&session).await.unwrap();
        let file_id = paused.files.iter().find(|file| file.conflict).unwrap().id;
        let view = conflicts::inspect(&session, &paused.version, file_id)
            .await
            .unwrap();
        assert_eq!(view.kind, "binary");
        let chosen = conflicts::choose_locked(
            &session,
            &conflicts::ChooseRequest {
                repo_id: "fixture".into(),
                expected_version: paused.version,
                file_id,
                expected_revision: view.result_revision,
                side: "theirs".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(fs::read(fixture.0.join("file.bin")).unwrap(), [0, 3, 4]);
        let chosen_view = conflicts::inspect(&session, &chosen.version, file_id)
            .await
            .unwrap();
        let resolved = conflicts::mark_locked(
            &session,
            &conflicts::MarkRequest {
                repo_id: "fixture".into(),
                expected_version: chosen.version,
                file_id,
                expected_revision: chosen_view.result_revision,
                deleted: false,
            },
        )
        .await
        .unwrap();
        let resume = operations::review(
            &session,
            resolved.version,
            operations::Action::Continue,
            fixture_identity(),
        )
        .await
        .unwrap();
        let finished = operations::execute(&session, &operation_token(&resume))
            .await
            .unwrap();
        assert_eq!(finished.operation, None);
    });
}

#[test]
fn rebase_can_be_reopened_and_aborted_after_reviewing_the_return() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("file.txt", b"base\n");
        fixture.git(&["add", "file.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        fixture.git(&["branch", "topic"]);
        fixture.git(&["checkout", "topic"]);
        fixture.write("file.txt", b"topic\n");
        fixture.git(&["commit", "-am", "topic"]);
        fixture.git(&["checkout", "main"]);
        fixture.write("file.txt", b"main\n");
        fixture.git(&["commit", "-am", "main"]);
        let original = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        let target = fixture
            .git(&["rev-parse", "refs/heads/topic"])
            .trim()
            .to_owned();
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let start = operations::review(
            &session,
            state.version,
            operations::Action::Rebase {
                source: "refs/heads/topic".into(),
                id: target,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        assert_eq!(
            operations::execute(&session, &operation_token(&start))
                .await
                .err(),
            Some(Error::Paused)
        );
        drop(session);

        let reopened = fixture.open().await;
        let state = status::read(&reopened).await.unwrap();
        assert_eq!(state.operation, Some("rebase"));
        let abort = operations::review(
            &reopened,
            state.version,
            operations::Action::Abort,
            fixture_identity(),
        )
        .await
        .unwrap();
        let preview = serde_json::to_value(&abort).unwrap();
        assert!(preview["sections"]
            .as_array()
            .unwrap()
            .iter()
            .any(|section| section["title"] == "Vuelta al punto de partida"));
        let returned = operations::execute(&reopened, &operation_token(&abort))
            .await
            .unwrap();
        assert_eq!(returned.operation, None);
        assert_eq!(returned.head.as_deref(), Some(original.as_str()));
        assert_eq!(fixture.git(&["show", "HEAD:file.txt"]), "main\n");
    });
}

#[test]
fn cherry_pick_revert_and_amend_keep_message_and_index_choices_independent() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        fixture.write("base.txt", b"base\n");
        fixture.git(&["add", "base.txt"]);
        fixture.git(&["commit", "-m", "base"]);
        let base = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.git(&["branch", "feature"]);
        fixture.git(&["checkout", "feature"]);
        fixture.write("feature.txt", b"feature\n");
        fixture.git(&["add", "feature.txt"]);
        fixture.git(&["commit", "-m", "feature change"]);
        let feature = fixture.git(&["rev-parse", "HEAD"]).trim().to_owned();
        fixture.git(&["checkout", "main"]);
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let pick = operations::review(
            &session,
            state.version,
            operations::Action::CherryPick {
                id: feature.clone(),
                parent: Some(base),
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&pick))
            .await
            .unwrap();
        assert_eq!(fixture.git(&["show", "HEAD:feature.txt"]), "feature\n");

        fixture.write("amended.txt", b"included by amend\n");
        fixture.git(&["add", "amended.txt"]);
        let staged = status::read(&session).await.unwrap();
        let files_only = operations::review(
            &session,
            staged.version,
            operations::Action::Amend {
                message: None,
                include_index: true,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&files_only))
            .await
            .unwrap();
        assert_eq!(
            fixture.git(&["show", "-s", "--format=%s", "HEAD"]).trim(),
            "feature change"
        );
        assert_eq!(
            fixture.git(&["show", "HEAD:amended.txt"]),
            "included by amend\n"
        );

        fixture.write("pending.txt", b"stay staged\n");
        fixture.git(&["add", "pending.txt"]);
        let staged = status::read(&session).await.unwrap();
        let message_only = operations::review(
            &session,
            staged.version,
            operations::Action::Amend {
                message: Some("renamed commit".into()),
                include_index: false,
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&message_only))
            .await
            .unwrap();
        assert_eq!(
            fixture.git(&["show", "-s", "--format=%s", "HEAD"]).trim(),
            "renamed commit"
        );
        assert_eq!(fixture.git(&["show", ":pending.txt"]), "stay staged\n");

        fixture.git(&["commit", "-m", "keep unrelated staged content"]);
        let state = status::read(&session).await.unwrap();
        let revert = operations::review(
            &session,
            state.version,
            operations::Action::Revert {
                id: feature,
                parent: Some(fixture.git(&["rev-parse", "HEAD~2"]).trim().to_owned()),
            },
            fixture_identity(),
        )
        .await
        .unwrap();
        operations::execute(&session, &operation_token(&revert))
            .await
            .unwrap();
        assert!(!fixture.0.join("feature.txt").exists());
    });
}

#[test]
#[ignore = "manual release measurement"]
fn measure_local_diff() {
    tauri::async_runtime::block_on(async {
        let fixture = Fixture::new();
        let data = "0123456789abcdef0123456789abcde\n".repeat(3200);
        fixture.write("sample", data.as_bytes());
        fixture.git(&["add", "sample"]);
        fixture.git(&["commit", "-m", "Base"]);
        fixture.write("sample", data.replacen("0123", "abcd", 1).as_bytes());
        let session = fixture.open().await;
        let state = status::read(&session).await.unwrap();
        let mut times = Vec::new();
        for i in 0..31 {
            let start = Instant::now();
            let diff = diff::read(&session, diff::Side::Worktree, &state.version, 0, 1)
                .await
                .unwrap();
            assert!(diff.text.contains("+abcd"));
            if i > 0 {
                times.push(start.elapsed());
            }
        }
        times.sort();
        eprintln!(
            "100 KiB Rust n=30 median {:?} p95 {:?}",
            (times[14] + times[15]) / 2,
            times[28]
        );
    });
}
