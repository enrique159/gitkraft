use crate::git;
use std::{
    ffi::{OsStr, OsString},
    future::{poll_fn, Future},
    path::Path,
    process::Stdio,
    sync::Arc,
    task::Poll,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, sync::Semaphore, time::timeout};

use super::Error;

pub struct Output {
    pub bytes: Vec<u8>,
    pub code: Option<i32>,
    pub truncated: bool,
}

impl Output {
    pub fn complete(self) -> Result<Vec<u8>, Error> {
        if self.truncated {
            Err(Error::LimitReached)
        } else if self.code == Some(0) {
            Ok(self.bytes)
        } else {
            Err(Error::GitFailed)
        }
    }
}

#[derive(Clone)]
pub struct Git {
    slots: Arc<Semaphore>,
    closed: Arc<Semaphore>,
}

impl Git {
    pub fn new(slots: Arc<Semaphore>) -> Self {
        Self {
            slots,
            closed: Arc::new(Semaphore::new(0)),
        }
    }

    pub fn close(&self) {
        self.closed.close();
    }

    pub async fn run<S: AsRef<OsStr>>(
        &self,
        root: &Path,
        args: &[S],
        limit: usize,
        pin_worktree: bool,
    ) -> Result<Output, Error> {
        let closed = std::pin::pin!(self.closed.acquire());
        let read = std::pin::pin!(async {
            let _permit = self.slots.acquire().await.map_err(|_| Error::Cancelled)?;
            timeout(
                Duration::from_secs(10),
                run(root, args, limit, pin_worktree),
            )
            .await
            .map_err(|_| Error::GitTimeout)?
        });
        let (mut closed, mut read) = (closed, read);
        poll_fn(|cx| {
            if closed.as_mut().poll(cx).is_ready() {
                Poll::Ready(Err(Error::Cancelled))
            } else {
                read.as_mut().poll(cx)
            }
        })
        .await
    }
}

async fn run<S: AsRef<OsStr>>(
    root: &Path,
    args: &[S],
    limit: usize,
    pin_worktree: bool,
) -> Result<Output, Error> {
    let path = git::executable().ok_or(Error::GitUnavailable)?;
    let mut command = Command::new(path);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(key);
        }
    }
    if pin_worktree {
        command.env("GIT_WORK_TREE", root);
    }
    let mut child = command
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .args([
            "--no-pager",
            "--no-optional-locks",
            "--no-replace-objects",
            "--literal-pathspecs",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Error::GitFailed)?;
    let mut bytes = Vec::new();
    child
        .stdout
        .take()
        .ok_or(Error::GitFailed)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| Error::GitFailed)?;
    let truncated = bytes.len() > limit;
    let code = if truncated {
        bytes.truncate(limit);
        child.kill().await.map_err(|_| Error::GitFailed)?;
        None
    } else {
        child.wait().await.map_err(|_| Error::GitFailed)?.code()
    };
    Ok(Output {
        bytes,
        code,
        truncated,
    })
}

pub fn args(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}
