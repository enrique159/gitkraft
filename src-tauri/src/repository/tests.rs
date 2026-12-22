use super::*;
use std::{
    fs,
    process::Command,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("gitkraft-{}-{stamp}", std::process::id()));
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
