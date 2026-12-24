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
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::Semaphore,
    time::timeout,
};

use super::Error;

pub struct Output {
    pub bytes: Vec<u8>,
    pub stderr: Vec<u8>,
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
        self.window(root, args, limit, pin_worktree, 0).await
    }

    pub async fn window<S: AsRef<OsStr>>(
        &self,
        root: &Path,
        args: &[S],
        limit: usize,
        pin_worktree: bool,
        skip: u64,
    ) -> Result<Output, Error> {
        let closed = std::pin::pin!(self.closed.acquire());
        let read = std::pin::pin!(async {
            let _permit = self.slots.acquire().await.map_err(|_| Error::Cancelled)?;
            timeout(
                Duration::from_secs(10),
                run(
                    root,
                    args,
                    RunConfig {
                        limit,
                        pin_worktree,
                        input: None,
                        remote: false,
                        literal_pathspecs: true,
                        skip,
                    },
                ),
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

    pub async fn remote<S: AsRef<OsStr>>(
        &self,
        root: &Path,
        args: &[S],
        pin_worktree: bool,
    ) -> Result<Output, Error> {
        let _permit = self.slots.acquire().await.map_err(|_| Error::Cancelled)?;
        timeout(
            Duration::from_secs(300),
            run(
                root,
                args,
                RunConfig {
                    limit: 64 * 1024,
                    pin_worktree,
                    input: Some(&[]),
                    remote: true,
                    literal_pathspecs: true,
                    skip: 0,
                },
            ),
        )
        .await
        .map_err(|_| Error::GitTimeout)?
    }

    // A confirmed write remains bound to its original worktree when the view closes.
    pub async fn write<S: AsRef<OsStr>>(
        &self,
        root: &Path,
        args: &[S],
        input: &[u8],
    ) -> Result<Output, Error> {
        let _permit = self.slots.acquire().await.map_err(|_| Error::Cancelled)?;
        timeout(
            Duration::from_secs(300),
            run(
                root,
                args,
                RunConfig {
                    limit: 65536,
                    pin_worktree: true,
                    input: Some(input),
                    remote: false,
                    literal_pathspecs: true,
                    skip: 0,
                },
            ),
        )
        .await
        .map_err(|_| Error::GitTimeout)?
    }

    // Operation commands use validated refs and no user supplied pathspecs.
    // Git's stash implementation invokes clean internally with `.`; the global
    // literal-pathspecs option would turn that into a literal dot and leave
    // included untracked files in the worktree.
    pub async fn write_operation<S: AsRef<OsStr>>(
        &self,
        root: &Path,
        args: &[S],
        input: &[u8],
    ) -> Result<Output, Error> {
        let _permit = self.slots.acquire().await.map_err(|_| Error::Cancelled)?;
        timeout(
            Duration::from_secs(300),
            run(
                root,
                args,
                RunConfig {
                    limit: 65536,
                    pin_worktree: true,
                    input: Some(input),
                    remote: false,
                    literal_pathspecs: false,
                    skip: 0,
                },
            ),
        )
        .await
        .map_err(|_| Error::GitTimeout)?
    }

    pub async fn run_input<S: AsRef<OsStr>>(
        &self,
        root: &Path,
        args: &[S],
        input: &[u8],
        limit: usize,
        pin_worktree: bool,
    ) -> Result<Output, Error> {
        let closed = std::pin::pin!(self.closed.acquire());
        let read = std::pin::pin!(async {
            let _permit = self.slots.acquire().await.map_err(|_| Error::Cancelled)?;
            timeout(
                Duration::from_secs(10),
                run(
                    root,
                    args,
                    RunConfig {
                        limit,
                        pin_worktree,
                        input: Some(input),
                        remote: false,
                        literal_pathspecs: true,
                        skip: 0,
                    },
                ),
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

struct RunConfig<'a> {
    limit: usize,
    pin_worktree: bool,
    input: Option<&'a [u8]>,
    remote: bool,
    literal_pathspecs: bool,
    skip: u64,
}

async fn run<S: AsRef<OsStr>>(
    root: &Path,
    args: &[S],
    config: RunConfig<'_>,
) -> Result<Output, Error> {
    let RunConfig {
        limit,
        pin_worktree,
        input,
        remote,
        literal_pathspecs,
        skip,
    } = config;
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
    if remote {
        command
            .env(
                "GIT_SSH_COMMAND",
                "ssh -o BatchMode=yes -o StrictHostKeyChecking=yes",
            )
            .env("GIT_SSL_NO_VERIFY", "0")
            .env("GIT_ASKPASS", "")
            .env("SSH_ASKPASS", "")
            .args([
                "-c",
                "credential.interactive=false",
                "-c",
                "http.sslVerify=true",
            ]);
    }
    command
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("GIT_EDITOR", ":")
        .env("GIT_SEQUENCE_EDITOR", ":")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env(
            "GIT_ALLOW_PROTOCOL",
            if remote { "https:ssh:file" } else { "" },
        )
        .args(["--no-pager", "--no-optional-locks", "--no-replace-objects"]);
    if literal_pathspecs {
        command.arg("--literal-pathspecs");
    }
    let mut child = command
        .args(["-c", "core.fsmonitor=false"])
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Error::GitFailed)?;
    let stdout = child.stdout.take().ok_or(Error::GitFailed)?;
    let mut bytes = Vec::new();
    let mut stderr = Vec::new();
    let capture_write = input.is_some();
    let total;
    if let Some(input) = input {
        let mut stdin = child.stdin.take().ok_or(Error::GitFailed)?;
        let mut error_stream = child.stderr.take().ok_or(Error::GitFailed)?;
        let error_task = tokio::spawn(async move {
            let mut retained = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let count = error_stream
                    .read(&mut buffer)
                    .await
                    .map_err(|_| Error::GitFailed)?;
                if count == 0 {
                    break;
                }
                let keep = (4096usize.saturating_sub(retained.len())).min(count);
                retained.extend_from_slice(&buffer[..keep]);
            }
            Ok::<Vec<u8>, Error>(retained)
        });
        let write = async {
            stdin.write_all(input).await.map_err(|_| Error::GitFailed)?;
            drop(stdin);
            Ok::<(), Error>(())
        };
        let read_stdout = async {
            let mut total = 0u64;
            let mut buffer = [0; 8192];
            let mut stdout = stdout;
            loop {
                let count = stdout
                    .read(&mut buffer)
                    .await
                    .map_err(|_| Error::GitFailed)?;
                if count == 0 {
                    break;
                }
                total += count as u64;
                let keep = limit.saturating_sub(bytes.len()).min(count);
                bytes.extend_from_slice(&buffer[..keep]);
            }
            Ok::<u64, Error>(total)
        };
        let (write_result, stdout_result) = {
            let mut write = std::pin::pin!(write);
            let mut read_stdout = std::pin::pin!(read_stdout);
            let mut write_result = None;
            let mut stdout_result = None;
            poll_fn(|cx| {
                if write_result.is_none() {
                    if let Poll::Ready(result) = write.as_mut().poll(cx) {
                        write_result = Some(result);
                    }
                }
                if stdout_result.is_none() {
                    if let Poll::Ready(result) = read_stdout.as_mut().poll(cx) {
                        stdout_result = Some(result);
                    }
                }
                if write_result.is_some() && stdout_result.is_some() {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            })
            .await;
            (
                write_result.ok_or(Error::GitFailed)?,
                stdout_result.ok_or(Error::GitFailed)?,
            )
        };
        write_result?;
        total = stdout_result?;
        stderr = error_task.await.map_err(|_| Error::GitFailed)??;
    } else {
        let mut stdout = stdout;
        if skip > 0 {
            let skipped = tokio::io::copy(&mut (&mut stdout).take(skip), &mut tokio::io::sink())
                .await
                .map_err(|_| Error::GitFailed)?;
            if skipped != skip {
                return Err(Error::StateChanged);
            }
        }
        stdout
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| Error::GitFailed)?;
        total = bytes.len() as u64;
    }
    let truncated = total > limit as u64;
    let code = if truncated && !capture_write {
        bytes.truncate(limit);
        child.kill().await.map_err(|_| Error::GitFailed)?;
        None
    } else {
        child.wait().await.map_err(|_| Error::GitFailed)?.code()
    };
    Ok(Output {
        bytes,
        stderr,
        code,
        truncated,
    })
}

pub fn args(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}
