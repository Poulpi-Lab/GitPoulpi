//! A git command that runs on this machine or through a [`GitRunner`]
//! (`crate::runner`), with the part of `std::process::Command`'s shape the
//! backend uses: environment, pipes, `output`, `spawn`.
//!
//! On this machine it *is* a `std::process::Command` (every call is the
//! one it always was); through a runner it is a [`GitRequest`].

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::Arc;

use crate::runner::{GitRequest, GitRunner, RemoteProcess};

/// What a pipe of the command is.
#[derive(Debug)]
pub(crate) enum Pipe {
    Piped,
    Null,
    #[allow(dead_code)]
    Inherit,
    /// stdin read from a file (`index-pack --stdin` of a pack).
    File(std::fs::File),
}

impl Pipe {
    fn stdio(self) -> Stdio {
        match self {
            Pipe::Piped => Stdio::piped(),
            Pipe::Null => Stdio::null(),
            Pipe::Inherit => Stdio::inherit(),
            Pipe::File(f) => Stdio::from(f),
        }
    }

    fn is_piped(&self) -> bool {
        matches!(self, Pipe::Piped | Pipe::File(_))
    }
}

/// A git command (see the module docs).
pub(crate) enum GitCommand {
    Local(Command),
    Remote(RemoteCommand),
}

/// The remote form: the request and the pipes as set (`None`: the default
/// of `output` or `spawn`).
pub(crate) struct RemoteCommand {
    pub runner: Arc<dyn GitRunner>,
    pub request: GitRequest,
    stdin: Option<Pipe>,
    stdout: Option<Pipe>,
    stderr: Option<Pipe>,
}

impl RemoteCommand {
    pub fn new(runner: Arc<dyn GitRunner>, request: GitRequest) -> Self {
        Self {
            runner,
            request,
            stdin: None,
            stdout: None,
            stderr: None,
        }
    }

    fn with_pipes(&self, output: bool) -> GitRequest {
        // `output` defaults: stdin closed, stdout and stderr captured;
        // `spawn` defaults: inherited, which a remote process cannot have
        // (nothing is read from it and its output is dropped).
        let piped = |p: &Option<Pipe>, default: bool| p.as_ref().map_or(default, Pipe::is_piped);
        let mut request = self.request.clone();
        request.stdin = piped(&self.stdin, false);
        request.stdout = piped(&self.stdout, output);
        request.stderr = piped(&self.stderr, output);
        request
    }

    pub(crate) fn env(&mut self, key: &OsStr, value: &OsStr) {
        let key = key.to_string_lossy().into_owned();
        self.request.env_remove.retain(|k| *k != key);
        self.request.env.retain(|(k, _)| *k != key);
        self.request
            .env
            .push((key, value.to_string_lossy().into_owned()));
    }

    pub(crate) fn env_remove(&mut self, key: &OsStr) {
        let key = key.to_string_lossy().into_owned();
        self.request.env.retain(|(k, _)| *k != key);
        if !self.request.env_remove.contains(&key) {
            self.request.env_remove.push(key);
        }
    }

    /// Starts it with the pipes `output` uses (stdout and stderr captured),
    /// for the async callers.
    pub fn spawn_captured(&mut self) -> std::io::Result<GitChild> {
        let request = self.with_pipes(true);
        GitChild::remote(&self.runner, request)
    }

    /// A file given as stdin is copied into the remote process's stdin from
    /// a thread of its own.
    fn feed_file(&mut self, child: &mut GitChild) {
        if let Some(Pipe::File(_)) = &self.stdin {
            let Some(Pipe::File(mut file)) = self.stdin.take() else {
                return;
            };
            if let Some(mut pipe) = child.stdin.take() {
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut file, &mut pipe);
                });
            }
        }
    }

    /// The value set for `key`, if any.
    pub fn get_env(&self, key: &str) -> Option<&str> {
        self.request
            .env
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

impl GitCommand {
    pub fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        match self {
            GitCommand::Local(c) => {
                c.env(key, value);
            }
            GitCommand::Remote(r) => r.env(key.as_ref(), value.as_ref()),
        }
        self
    }

    pub fn stdin(&mut self, pipe: Pipe) -> &mut Self {
        match self {
            GitCommand::Local(c) => {
                c.stdin(pipe.stdio());
            }
            GitCommand::Remote(r) => r.stdin = Some(pipe),
        }
        self
    }

    pub fn stdout(&mut self, pipe: Pipe) -> &mut Self {
        match self {
            GitCommand::Local(c) => {
                c.stdout(pipe.stdio());
            }
            GitCommand::Remote(r) => r.stdout = Some(pipe),
        }
        self
    }

    pub fn stderr(&mut self, pipe: Pipe) -> &mut Self {
        match self {
            GitCommand::Local(c) => {
                c.stderr(pipe.stdio());
            }
            GitCommand::Remote(r) => r.stderr = Some(pipe),
        }
        self
    }

    /// Runs it to its end, capturing stdout and stderr (`Command::output`).
    pub fn output(&mut self) -> std::io::Result<Output> {
        match self {
            GitCommand::Local(c) => c.output(),
            GitCommand::Remote(r) => {
                let request = r.with_pipes(true);
                let runner = Arc::clone(&r.runner);
                let mut child = GitChild::remote(&runner, request)?;
                r.feed_file(&mut child);
                child.wait_with_output()
            }
        }
    }

    /// Starts it (`Command::spawn`).
    pub fn spawn(&mut self) -> std::io::Result<GitChild> {
        match self {
            GitCommand::Local(c) => Ok(GitChild::local(c.spawn()?)),
            GitCommand::Remote(r) => {
                let request = r.with_pipes(false);
                let mut child = GitChild::remote(&r.runner, request)?;
                r.feed_file(&mut child);
                Ok(child)
            }
        }
    }
}

/// A started git command (the shape of `std::process::Child`).
pub(crate) struct GitChild {
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Option<Box<dyn Read + Send>>,
    pub stderr: Option<Box<dyn Read + Send>>,
    inner: ChildInner,
}

enum ChildInner {
    Local(std::process::Child),
    Remote {
        process: Box<dyn RemoteProcess>,
        runner: Arc<dyn GitRunner>,
    },
}

impl GitChild {
    fn local(mut child: std::process::Child) -> Self {
        Self {
            stdin: child
                .stdin
                .take()
                .map(|p| Box::new(p) as Box<dyn Write + Send>),
            stdout: child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
            stderr: child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
            inner: ChildInner::Local(child),
        }
    }

    fn remote(runner: &Arc<dyn GitRunner>, request: GitRequest) -> std::io::Result<Self> {
        let child = runner.spawn(request)?;
        Ok(Self {
            stdin: child.stdin,
            stdout: child.stdout,
            stderr: child.stderr,
            inner: ChildInner::Remote {
                process: child.process,
                runner: Arc::clone(runner),
            },
        })
    }

    pub fn wait(&mut self) -> std::io::Result<ExitStatus> {
        // Like `Child::wait`: stdin is closed first so git sees its end.
        drop(self.stdin.take());
        match &mut self.inner {
            ChildInner::Local(c) => c.wait(),
            ChildInner::Remote { process, .. } => process.wait(),
        }
    }

    pub fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        match &mut self.inner {
            ChildInner::Local(c) => c.try_wait(),
            ChildInner::Remote { process, .. } => process.try_wait(),
        }
    }

    pub fn kill(&mut self) -> std::io::Result<()> {
        match &mut self.inner {
            ChildInner::Local(c) => c.kill(),
            ChildInner::Remote { process, .. } => process.kill(),
        }
    }

    /// A kill handle usable from another thread (remote children only; a
    /// local one is killed through its process tree guard instead).
    pub fn killer(&self) -> Option<Box<dyn Fn() + Send + Sync>> {
        match &self.inner {
            ChildInner::Local(_) => None,
            ChildInner::Remote { process, .. } => Some(process.killer()),
        }
    }

    /// Reads stdout and stderr to their end and waits
    /// (`Child::wait_with_output`). A remote process's messages have their
    /// paths made readable here.
    pub fn wait_with_output(mut self) -> std::io::Result<Output> {
        drop(self.stdin.take());
        let stderr = self.stderr.take().map(|mut pipe| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = pipe.read_to_end(&mut buf);
                buf
            })
        });
        let mut stdout = Vec::new();
        if let Some(mut pipe) = self.stdout.take() {
            pipe.read_to_end(&mut stdout)?;
        }
        let mut stderr = stderr
            .map(|t| t.join().unwrap_or_default())
            .unwrap_or_default();
        let status = self.wait()?;
        if let ChildInner::Remote { runner, .. } = &self.inner {
            if !stderr.is_empty() {
                stderr = runner
                    .map_message(&String::from_utf8_lossy(&stderr))
                    .into_bytes();
            }
        }
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }
}

/// An exit status with `code` (or killed by `signal`), for a process that
/// ran elsewhere.
pub fn exit_status(code: Option<i32>, signal: Option<i32>) -> ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        match (code, signal) {
            (Some(code), _) => ExitStatus::from_raw((code & 0xff) << 8),
            (None, Some(sig)) => ExitStatus::from_raw(sig & 0x7f),
            (None, None) => ExitStatus::from_raw(1 << 8),
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        let raw = match (code, signal) {
            (Some(code), _) => code as u32,
            (None, Some(sig)) => 128 + sig as u32,
            (None, None) => 1,
        };
        ExitStatus::from_raw(raw)
    }
}

/// Kills a remote child when dropped while armed (a canceled async call).
struct KillOnDrop(Option<Box<dyn Fn() + Send + Sync>>);

impl KillOnDrop {
    fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(kill) = self.0.take() {
            kill();
        }
    }
}

/// Runs a remote command to its end without blocking the executor: a thread
/// waits for it; dropping the future kills it (and what it started), as the
/// process tree guard does for a local one. `on_stderr`, when given, gets
/// each chunk of stderr as it arrives (clone progress); the output's stderr
/// still holds all of it.
pub(crate) async fn remote_output(
    mut cmd: RemoteCommand,
    mut on_stderr: Option<&mut (dyn FnMut(&str) + Send)>,
) -> std::io::Result<Output> {
    let mut child = cmd.spawn_captured()?;
    let mut guard = KillOnDrop(child.killer());
    let runner = Arc::clone(&cmd.runner);
    let (chunk_tx, mut chunk_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    let mut stderr_pipe = child.stderr.take();
    std::thread::spawn(move || {
        let reader = stderr_pipe.take().map(|mut pipe| {
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match pipe.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if chunk_tx.send(buf[..n].to_vec()).is_err() {
                                break;
                            }
                        }
                    }
                }
            })
        });
        let mut stdout = Vec::new();
        let read = match child.stdout.take() {
            Some(mut pipe) => pipe.read_to_end(&mut stdout).map(|_| ()),
            None => Ok(()),
        };
        if let Some(r) = reader {
            let _ = r.join();
        }
        let result = read
            .and_then(|()| child.wait())
            .map(|status| (status, stdout));
        let _ = done_tx.send(result);
    });
    let mut stderr = Vec::new();
    while let Some(chunk) = chunk_rx.recv().await {
        if let Some(cb) = on_stderr.as_mut() {
            cb(&String::from_utf8_lossy(&chunk));
        }
        stderr.extend_from_slice(&chunk);
    }
    let (status, stdout) = done_rx
        .await
        .map_err(|_| std::io::Error::other("the git waiter stopped"))??;
    guard.disarm();
    if !stderr.is_empty() {
        stderr = runner
            .map_message(&String::from_utf8_lossy(&stderr))
            .into_bytes();
    }
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_built_exit_status_keeps_its_code() {
        assert!(exit_status(Some(0), None).success());
        assert_eq!(exit_status(Some(1), None).code(), Some(1));
        assert_eq!(exit_status(Some(128), None).code(), Some(128));
        assert!(!exit_status(None, Some(9)).success());
        assert!(!exit_status(None, None).success());
    }
}
