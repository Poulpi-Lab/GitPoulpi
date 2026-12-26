//! The link to GitPoulpi's daemon.
//!
//! The window is a client of its session's daemon exactly like the terminal UI: [`Backend`] starts a
//! [`gitpoulpi_link::DaemonLink`] (which finds the session's running daemon through its discovery file
//! or starts one inside this process), so a terminal UI, the CLI and this window on the same session
//! see each other's changes live. Reads go through the link's own connection ([`Backend::call`]);
//! what the daemon pushes arrives as typed events of [`DaemonLink::drain`], which the window takes
//! when the link's own [`host::DesktopHost`] wakes it (`app::live`); writes are link actions
//! (`transfer`).

pub mod activity;
pub mod commit_ops;
pub mod default_remote;
pub mod file_history;
mod history;
pub mod host;
pub mod local_jobs;
mod queries;
pub mod refs_ops;
pub mod repo_make;
pub mod repo_ops;
pub mod staging;
pub mod transfer;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};

use gitpoulpi_core::domain::{OperationKind, RepoRef};
use gitpoulpi_link::{DaemonLink, Reply, Requester};
use serde::de::DeserializeOwned;

pub use history::{Refresh, Walk};
pub use host::{DesktopHost, Notifier};

struct Open {
    link: DaemonLink,
    repo: RepoRef,
    requester: Requester,
    /// The host of this link alone.
    host: Arc<DesktopHost>,
}

pub struct Backend {
    session: String,
    /// What the window waits on; it outlives a repository switch, each link's host bumps it.
    notifier: Arc<Notifier>,
    open: Mutex<Open>,
    /// The repository while the link is parked ([`Backend::park`]): what [`Backend::repo_root`] names.
    parked: Mutex<Option<RepoRef>>,
}

pub type Shared = Arc<Backend>;

/// The link started before the window existed, waiting for the tab that takes it ([`prestart`]).
static PRESTARTED: Mutex<Option<(String, PathBuf, Shared)>> = Mutex::new(None);

/// Starts the link of the repository the window will open on, before the window is built: the link reads
/// the repository on its own thread while the toolkit creates the window (about 0.3 s on a software
/// renderer), instead of starting only once the window's constructor runs. [`Backend::start_in`] hands the
/// started link to the tab that asks for the same repository in the same session; a start that does not
/// open it leaves it to end with the process.
pub fn prestart(session: &str, repo_path: &Path) {
    let Some(root) = find_root(repo_path) else {
        return;
    };
    let Ok(started) = Backend::start_in(session.to_string(), &root) else {
        return;
    };
    *PRESTARTED.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((session.to_string(), root, started));
}

fn take_prestarted(session: &str, root: &Path) -> Option<Shared> {
    let mut slot = PRESTARTED.lock().unwrap_or_else(|e| e.into_inner());
    if !slot
        .as_ref()
        .is_some_and(|(s, r, _)| s == session && r == root)
    {
        return None;
    }
    slot.take().map(|(_, _, started)| started)
}

impl Backend {
    /// Opens the repository enclosing `repo_path` in the daemon of its default session (the session the
    /// terminal UI and the CLI use for it).
    pub fn start(repo_path: &Path) -> anyhow::Result<Shared> {
        let root = find_root(repo_path).ok_or_else(|| anyhow::anyhow!("not a git repository"))?;
        let session = gitpoulpi_config::default_session_name_from_root(&root);
        Self::start_in(session, &root)
    }

    /// [`Backend::start`] in a named session (`--session`).
    pub fn start_in(session: String, repo_path: &Path) -> anyhow::Result<Shared> {
        let root = find_root(repo_path).ok_or_else(|| anyhow::anyhow!("not a git repository"))?;
        if let Some(started) = take_prestarted(&session, &root) {
            return Ok(started);
        }
        let notifier = Arc::new(Notifier::default());
        let open = open_link(&session, &root, &notifier);
        Ok(Arc::new(Self {
            session,
            notifier,
            open: Mutex::new(open),
            parked: Mutex::new(None),
        }))
    }

    /// A link that belongs to no repository, for the Home tab: it shows the session's jobs and carries the
    /// requests that make a repository (clone, init), as the terminal UI's no-repository window does.
    pub fn start_home(session: String) -> Shared {
        let notifier = Arc::new(Notifier::default());
        let root = PathBuf::from(gitpoulpi_link::no_repository::NO_REPOSITORY);
        let repo = RepoRef {
            id: gitpoulpi_core::domain::RepoId::from_path(&root),
            root,
        };
        let open = open_repo_link(&session, repo, &notifier);
        Arc::new(Self {
            session,
            notifier,
            open: Mutex::new(open),
            parked: Mutex::new(None),
        })
    }

    fn open(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Switches to the repository enclosing `root`; `false` when there is none. The old link ends.
    pub fn set_repo(&self, root: &Path) -> bool {
        match find_root(root) {
            Some(r) => {
                *self.open() = open_link(&self.session, &r, &self.notifier);
                true
            }
            None => false,
        }
    }

    pub fn repo_root(&self) -> PathBuf {
        if let Some(repo) = self.parked_repo().as_ref() {
            return repo.root.clone();
        }
        self.open().repo.root.clone()
    }

    fn parked_repo(&self) -> MutexGuard<'_, Option<RepoRef>> {
        self.parked.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Parks the link while the repository's folder must be left alone (a worktree being removed: on
    /// Windows a folder a refresh reads cannot be deleted). The repository's link ends, so nothing reads
    /// the folder any more; a link of no repository stands in until [`Backend::unpark`]. The tab keeps its
    /// state; it simply hears nothing.
    pub fn park(&self) {
        let mut parked = self.parked_repo();
        if parked.is_some() {
            return;
        }
        let mut open = self.open();
        let root = PathBuf::from(gitpoulpi_link::no_repository::NO_REPOSITORY);
        let none = RepoRef {
            id: gitpoulpi_core::domain::RepoId::from_path(&root),
            root,
        };
        let was = std::mem::replace(
            &mut *open,
            open_repo_link(&self.session, none, &self.notifier),
        );
        *parked = Some(was.repo.clone());
        drop(was);
    }

    /// Opens the repository's link again after [`Backend::park`] (the removal failed and the folder is
    /// still a repository); the first refresh reloads everything.
    pub fn unpark(&self) {
        let Some(repo) = self.parked_repo().take() else {
            return;
        };
        *self.open() = open_repo_link(&self.session, repo, &self.notifier);
        self.notifier.bump();
    }

    /// Starts a fresh link on the repository after the old one stopped (Retry); the link starts a fresh
    /// embedded daemon too if the old one is gone, as the terminal UI's restart does.
    pub fn reconnect(&self) {
        let repo = self.open().repo.clone();
        // The daemon this process found may be the one that is gone: looked for (or started) again.
        ENSURED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|s| s != &self.session);
        *self.open() = open_repo_link(&self.session, repo, &self.notifier);
        self.notifier.bump();
    }

    /// The link is parked ([`Backend::park`]).
    pub fn is_parked(&self) -> bool {
        self.parked_repo().is_some()
    }

    /// The tab is out of the warm set (`app::tabs::warm`): its link gives back its copy of the Log and its
    /// cached file lists, and reads everything but the Log until [`Backend::wake_link`]
    /// ([`DaemonLink::park`]). Its events, jobs and agent requests go on, so the tab mark still follows the
    /// repository. Not [`Backend::park`], which ends the link while a worktree folder is removed.
    pub fn rest_link(&self) {
        self.with_link(|l| l.park());
    }

    /// The tab is warm again: its link reads everything at once ([`DaemonLink::resume`]).
    pub fn wake_link(&self) {
        self.with_link(|l| l.resume());
    }

    /// The link rests ([`Backend::rest_link`]).
    pub fn link_rests(&self) -> bool {
        self.with_link(|l| l.is_parked())
    }

    /// The link holds a copy of the last Log it read.
    pub fn link_holds_log(&self) -> bool {
        self.with_link(|l| l.holds_log_copy())
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    /// The host of the repository's link now.
    pub fn host(&self) -> Arc<DesktopHost> {
        self.open().host.clone()
    }

    /// What the window waits on for news of the link.
    pub fn notifier(&self) -> &Arc<Notifier> {
        &self.notifier
    }

    /// Runs `f` on the repository's link: the receivers to drain and the request methods.
    pub fn with_link<R>(&self, f: impl FnOnce(&DaemonLink) -> R) -> R {
        f(&self.open().link)
    }

    /// A handle to send requests on the link's connection with (the shared `rewrite_analysis` runs use it).
    pub fn requester(&self) -> Requester {
        self.open().requester.clone()
    }

    /// The latest progress of a history-rewrite job (a scan, an analysis, a preview) the link heard of.
    pub fn rewrite_progress(
        &self,
    ) -> Option<(u64, gitpoulpi_core::domain::rewrite::RewriteProgress)> {
        self.with_link(|l| l.activity_handle().rewrite_progress())
    }

    /// One request on the link's connection. The answer is a future any executor can poll: the link
    /// thread fills it and wakes the host, which wakes whoever waits.
    pub fn call<T: DeserializeOwned + Send + 'static>(
        &self,
        command: OperationKind,
        args: serde_json::Value,
    ) -> impl Future<Output = Result<T, String>> + Send + 'static {
        let reply = self.open().requester.call::<T>(command, args);
        Answer {
            reply,
            notifier: self.notifier.clone(),
        }
    }
}

/// The pending answer of one request.
struct Answer<T> {
    reply: Reply<T>,
    notifier: Arc<Notifier>,
}

impl<T> Future for Answer<T> {
    type Output = Result<T, String>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // Registered before the look, so an answer that lands in between wakes this poll again.
        self.notifier.register(cx.waker());
        match self.reply.take() {
            Some(result) => Poll::Ready(result.map_err(|e| host::failure_text(&e))),
            None => Poll::Pending,
        }
    }
}

fn open_link(session: &str, root: &Path, notifier: &Arc<Notifier>) -> Open {
    open_repo_link(session, RepoRef::from_root(root), notifier)
}

/// The sessions whose daemon this process found or started already.
static ENSURED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Makes sure the session's daemon is up before the first link of the session in this process starts. The
/// window runs several links of one session at once (the Home's and every tab's), and each link looks for
/// the daemon and starts an embedded one when there is none: two links starting together would start two
/// daemons, and the window's presence (what an agent's request is routed by) would sit on the one the
/// discovery file does not name. Once per session and process; a failure is the links' own to report.
fn ensure_session_daemon(session: &str) {
    let mut ensured = ENSURED.lock().unwrap_or_else(|e| e.into_inner());
    if ensured.iter().any(|s| s == session) {
        return;
    }
    let started = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map(|rt| rt.block_on(gitpoulpi_link::ensure_daemon(session)));
    if matches!(started, Ok(Ok(_))) {
        ensured.push(session.to_string());
    }
    crate::open_trace::mark(crate::open_trace::Mark::DaemonReady);
}

fn open_repo_link(session: &str, repo: RepoRef, notifier: &Arc<Notifier>) -> Open {
    ensure_session_daemon(session);
    let host = DesktopHost::new(notifier.clone());
    let link = gitpoulpi_link::start(session.to_string(), repo.clone(), host.clone());
    crate::open_trace::mark(crate::open_trace::Mark::LinkStarted);
    let requester = link.activity_handle().raw.requester();
    // A write to a host (a comment, a task tick) tells the other windows and sessions through it.
    gitpoulpi_link::hosting_notify::set_requester(requester.clone());
    Open {
        link,
        repo,
        requester,
        host,
    }
}

/// The nearest ancestor of `start` (itself included) holding a `.git` entry.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut dir = start;
    loop {
        if dir.join(".git").exists() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}
