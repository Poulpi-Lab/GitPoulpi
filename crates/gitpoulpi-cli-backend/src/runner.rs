//! Where a git command runs.
//!
//! Every git command of this crate is built by `process::git` (or
//! `git_async`). By default it is a process on this machine, exactly as it
//! always was. A [`GitRunner`] runs it somewhere else instead, with the same
//! arguments, environment and stdin, handing back the same stdout, stderr and
//! exit status: git inside WSL on Windows (`crate::wsl`). `SystemGitBackend`
//! is one implementation for both; [`SystemGitBackend::with_runner`] picks
//! the runner, so no operation is written twice.
//!
//! **How the runner reaches a free function.** The operations are free
//! functions that only receive a repository root, so the backend makes its
//! runner *current* for the duration of each call: a thread-local scope for
//! the synchronous methods ([`enter`]), a task-local one for the async ones
//! ([`scope_async`]). The innermost scope wins, so a local backend's call
//! made inside a WSL backend's async call still runs locally. Inside one
//! call git is only started from the calling thread (sync) or the calling
//! future (async); helper threads only move bytes, which is what makes the
//! scopes sufficient. A new operation that started git from a thread of its
//! own would have to carry the runner there.
//!
//! [`SystemGitBackend::with_runner`]: crate::SystemGitBackend::with_runner

use std::cell::RefCell;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::Arc;

use gitpoulpi_core::Result;

/// One git command to run: what `process::git` built.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitRequest {
    /// Everything after `git` (the global options and config overrides
    /// included).
    pub args: Vec<String>,
    /// The working directory, as this machine names it.
    pub cwd: PathBuf,
    /// Variables to set.
    pub env: Vec<(String, String)>,
    /// Variables to remove.
    pub env_remove: Vec<String>,
    /// Whether stdin, stdout and stderr are pipes (else nothing / discarded).
    pub stdin: bool,
    pub stdout: bool,
    pub stderr: bool,
}

/// A started remote git process.
pub trait RemoteProcess: Send {
    /// Waits for the end; the status carries the exit code.
    fn wait(&mut self) -> std::io::Result<ExitStatus>;
    /// The status when it ended, else `None`.
    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>>;
    /// Kills git and every process it started.
    fn kill(&mut self) -> std::io::Result<()>;
    /// A handle that kills it from another thread (a canceled async call).
    fn killer(&self) -> Box<dyn Fn() + Send + Sync>;
}

/// The pipes and the handle of a started remote git process (the shape of
/// `std::process::Child`).
pub struct RemoteChild {
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Option<Box<dyn Read + Send>>,
    pub stderr: Option<Box<dyn Read + Send>>,
    pub process: Box<dyn RemoteProcess>,
}

/// Runs git commands somewhere other than this machine's process table, and
/// translates the paths between the two views.
pub trait GitRunner: Send + Sync {
    /// A short id for logs and timings (`wsl`).
    fn kind(&self) -> &'static str;

    /// Fails with the typed reason when the runner cannot run anything (the
    /// program is missing, the helper cannot start).
    fn ready(&self) -> Result<()>;

    /// Starts `request` (its paths still in this machine's form: the runner
    /// maps the working directory, path arguments and path variables).
    fn spawn(&self, request: GitRequest) -> std::io::Result<RemoteChild>;

    /// A path of this machine as git there names it.
    fn to_git_path(&self, host: &Path) -> Result<String>;

    /// A path git printed, as this machine names it (a relative path is left
    /// as it is).
    fn to_host_path(&self, git: &str) -> PathBuf;

    /// A message of git's (stderr) with the paths in it made readable here.
    fn map_message(&self, text: &str) -> String;

    /// The `(major, minor)` of the git it runs.
    fn git_version(&self) -> Option<(u32, u32)>;
}

/// The error inside the `io::Error` of a runner that cannot run anything,
/// so `process::spawn_failed` reports the typed reason
/// (`Error::WslUnavailable`) instead of a plain spawn failure.
#[derive(Debug, Clone)]
pub struct RunnerUnavailable(pub gitpoulpi_core::domain::WslUnavailableReason);

impl std::fmt::Display for RunnerUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.message())
    }
}

impl std::error::Error for RunnerUnavailable {}

thread_local! {
    /// The synchronous scopes, innermost last. `None` entries are explicit
    /// "on this machine" scopes (a local backend's call).
    static SCOPES: RefCell<Vec<Option<Arc<dyn GitRunner>>>> = const { RefCell::new(Vec::new()) };
}

tokio::task_local! {
    static TASK_RUNNER: Option<Arc<dyn GitRunner>>;
}

/// The runner in force on this thread / task: `None` runs git on this
/// machine.
pub fn current() -> Option<Arc<dyn GitRunner>> {
    if let Some(top) = SCOPES.with(|s| s.borrow().last().cloned()) {
        return top;
    }
    TASK_RUNNER.try_with(|r| r.clone()).ok().flatten()
}

/// Makes `runner` current on this thread until the guard is dropped.
pub fn enter(runner: Option<Arc<dyn GitRunner>>) -> Scope {
    SCOPES.with(|s| s.borrow_mut().push(runner));
    Scope {
        _not_send: std::marker::PhantomData,
    }
}

/// The guard of [`enter`]. Not `Send`: it must be dropped on its thread.
pub struct Scope {
    _not_send: std::marker::PhantomData<*const ()>,
}

impl Drop for Scope {
    fn drop(&mut self) {
        SCOPES.with(|s| {
            s.borrow_mut().pop();
        });
    }
}

/// Runs `fut` with `runner` current for every poll, on whatever thread.
pub async fn scope_async<F: std::future::Future>(
    runner: Option<Arc<dyn GitRunner>>,
    fut: F,
) -> F::Output {
    // A synchronous scope left on the polling thread by the caller must not
    // shadow this one: the task-local is read only when no sync scope is
    // active, and backend async calls are not made from inside a sync call.
    TASK_RUNNER.scope(runner, fut).await
}

/// A path git printed, as this machine names it, under the current runner.
pub fn host_path(git: &str) -> PathBuf {
    match current() {
        Some(r) => r.to_host_path(git),
        None => PathBuf::from(git),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;
    impl GitRunner for Fake {
        fn kind(&self) -> &'static str {
            "fake"
        }
        fn ready(&self) -> Result<()> {
            Ok(())
        }
        fn spawn(&self, _: GitRequest) -> std::io::Result<RemoteChild> {
            Err(std::io::Error::other("fake"))
        }
        fn to_git_path(&self, host: &Path) -> Result<String> {
            Ok(format!("/fake{}", host.display()))
        }
        fn to_host_path(&self, git: &str) -> PathBuf {
            PathBuf::from(git.trim_start_matches("/fake"))
        }
        fn map_message(&self, text: &str) -> String {
            text.into()
        }
        fn git_version(&self) -> Option<(u32, u32)> {
            None
        }
    }

    #[test]
    fn the_innermost_scope_wins_and_ends_with_its_guard() {
        assert!(current().is_none());
        let fake: Arc<dyn GitRunner> = Arc::new(Fake);
        {
            let _outer = enter(Some(Arc::clone(&fake)));
            assert_eq!(current().map(|r| r.kind()), Some("fake"));
            assert_eq!(host_path("/fake/x"), PathBuf::from("/x"));
            {
                let _inner = enter(None);
                assert!(current().is_none(), "an explicit local scope");
                assert_eq!(host_path("/fake/x"), PathBuf::from("/fake/x"));
            }
            assert!(current().is_some());
        }
        assert!(current().is_none());
        // Another thread never sees this thread's scope.
        let _scope = enter(Some(fake));
        std::thread::spawn(|| assert!(current().is_none()))
            .join()
            .unwrap();
    }

    #[test]
    fn an_async_scope_follows_the_task() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .build()
            .unwrap();
        let fake: Arc<dyn GitRunner> = Arc::new(Fake);
        let seen = rt.block_on(async move {
            scope_async(Some(fake), async {
                let before = current().map(|r| r.kind());
                tokio::task::yield_now().await;
                let after = current().map(|r| r.kind());
                let local = {
                    let _l = enter(None);
                    current().is_none()
                };
                (before, after, local)
            })
            .await
        });
        assert_eq!(seen, (Some("fake"), Some("fake"), true));
    }
}
