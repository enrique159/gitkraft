use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

#[derive(Debug, PartialEq, Serialize)]
pub struct GitInfo {
    version: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum GitError {
    #[serde(rename = "GIT_UNAVAILABLE")]
    Unavailable,
    #[serde(rename = "GIT_FAILED")]
    Failed,
    #[serde(rename = "GIT_TIMEOUT")]
    Timeout,
}

// Ignore relative PATH entries and the current directory, including when
// launching the desktop bundle outside a terminal.
fn candidates() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    let paths = [
        "/opt/homebrew/bin/git",
        "/usr/local/bin/git",
        "/usr/bin/git",
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    let paths = ["/usr/bin/git", "/usr/local/bin/git", "/bin/git"];
    #[cfg(unix)]
    return paths.into_iter().map(PathBuf::from).collect();

    #[cfg(windows)]
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(|key| {
            let root = PathBuf::from(std::env::var_os(key)?);
            let suffix = if key == "LOCALAPPDATA" {
                "Programs/Git/cmd/git.exe"
            } else {
                "Git/cmd/git.exe"
            };
            root.is_absolute().then(|| root.join(suffix))
        })
        .collect()
}

pub fn executable() -> Option<PathBuf> {
    candidates().into_iter().find(|path| path.is_file())
}

pub async fn check() -> Result<GitInfo, GitError> {
    let path = executable().ok_or(GitError::Unavailable)?;
    timeout(Duration::from_secs(5), probe(&path))
        .await
        .map_err(|_| GitError::Timeout)?
}

async fn probe(path: &Path) -> Result<GitInfo, GitError> {
    let mut command = Command::new(path);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let mut child = command
        .arg("--version")
        .current_dir(path.parent().ok_or(GitError::Unavailable)?)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| GitError::Unavailable)?;

    let mut bytes = Vec::new();
    child
        .stdout
        .take()
        .ok_or(GitError::Failed)?
        .take(257)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| GitError::Failed)?;
    if bytes.len() > 256 || !child.wait().await.map_err(|_| GitError::Failed)?.success() {
        return Err(GitError::Failed);
    }
    parse_version(&bytes)
}

fn parse_version(bytes: &[u8]) -> Result<GitInfo, GitError> {
    // Vendor builds can append a suffix like ".windows.1" or " (Apple Git-153)".
    let version = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| text.strip_prefix("git version "))
        .and_then(|value| value.split_ascii_whitespace().next())
        .filter(|value| {
            let mut fields = value.split('.');
            (0..2).all(|_| {
                fields
                    .next()
                    .is_some_and(|field| field.parse::<u32>().is_ok())
            }) && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-+".contains(&c))
        })
        .ok_or(GitError::Failed)?;
    Ok(GitInfo {
        version: version.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_platform_versions() {
        for (line, version) in [
            ("git version 2.47.1\n", "2.47.1"),
            ("git version 2.49.0 (Apple Git-154)", "2.49.0"),
            ("git version 2.48.1.windows.1\r\n", "2.48.1.windows.1"),
        ] {
            assert_eq!(parse_version(line.as_bytes()).unwrap().version, version);
        }
    }

    #[test]
    fn rejects_invalid_output() {
        for line in ["", "git version ", "git version unknown", "secret message"] {
            assert_eq!(parse_version(line.as_bytes()), Err(GitError::Failed));
        }
    }

    #[test]
    fn missing_binary_is_reported() {
        let path = std::env::current_exe().unwrap().join("git");
        let result = tauri::async_runtime::block_on(probe(&path));
        assert_eq!(result, Err(GitError::Unavailable));
    }

    #[test]
    fn matches_ipc_examples() {
        let sample: serde_json::Value =
            serde_json::from_str(include_str!("../../src/shared/ipc/fixtures.json")).unwrap();
        let info = parse_version(b"git version 2.47.1").unwrap();
        assert_eq!(serde_json::to_value(info).unwrap(), sample["success"]);
        assert_eq!(
            serde_json::to_value(GitError::Unavailable).unwrap(),
            sample["missing"]
        );
    }
}
