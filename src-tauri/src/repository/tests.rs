use super::*;
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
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
