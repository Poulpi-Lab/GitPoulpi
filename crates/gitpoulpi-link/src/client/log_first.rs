//! The Log's first page on the first load of a repository: exact, or provisional while the exact one
//! is still being walked.
//!
//! git gives its exact topological order only after it has walked the whole history, unless a
//! commit-graph file with generation numbers says otherwise. A repository just cloned has no such file,
//! and for a few hundred thousand commits the exact first page takes seconds. So the first load asks for
//! the exact page as it always did, and when that has not answered after [`provisional_after`] (short
//! without a commit-graph file, longer with one), it asks the daemon for the quick page beside it
//! (`LogOptions::provisional`: a walk by commit date that streams, in an order where no loaded parent
//! comes before a loaded child). That page is shown, flagged `RefreshOutcome::log_provisional`, while the
//! exact request goes on; when it lands ([`ExactLog::finish`]) the link reads the Log again, which is
//! answered from the exact answer the request left in the memo, and the window swaps the pages.
//!
//! Nothing here runs for a repository whose exact page comes quickly (it answers before the deadline): a
//! small repository never sees a provisional page, nor a flicker, and a normal open with a commit-graph
//! file (the exact page in a quarter of a second) never asks for the second walk.
//!
//! While the exact page is pending the refreshes read everything but the Log ([`ExactLog::is_pending`]),
//! or each poll would start another walk of the whole history beside the one running.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

/// How long the exact first page is waited for, with no commit-graph file, before the provisional one
/// is asked for. Long enough that a page that is fast anyway (a small repository) never loses a race to
/// it; short enough that the quick page is on screen well inside a second.
const PROVISIONAL_AFTER: Duration = Duration::from_millis(200);

/// The same with a commit-graph file present. A normal open with a file reads the Log in about 250-300 ms
/// on a 358,000-commit repository (more under load), and must never pay for the second walk. A file
/// that covers little of the history (an old one, then a very large fetch; one our reader cannot use)
/// leaves the exact walk slow all the same: the provisional page comes after this longer wait.
const PROVISIONAL_AFTER_WITH_FILE: Duration = Duration::from_millis(1000);

#[cfg(test)]
tokio::task_local! {
    /// A test's own deadline for the link it runs (tests run in parallel: the environment is shared).
    pub(super) static TEST_PROVISIONAL_AFTER: Duration;
}

/// `GITPOULPI_LOG_PROVISIONAL_AFTER_MS` sets both for a measurement.
pub(super) fn provisional_after(file_present: bool) -> Duration {
    #[cfg(test)]
    if let Ok(after) = TEST_PROVISIONAL_AFTER.try_with(|d| *d) {
        return after;
    }
    std::env::var("GITPOULPI_LOG_PROVISIONAL_AFTER_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(
            if file_present {
                PROVISIONAL_AFTER_WITH_FILE
            } else {
                PROVISIONAL_AFTER
            },
            Duration::from_millis,
        )
}

/// Whether git has a commit-graph file to read in the repository at `root` (the single file, or a split
/// chain): with one the exact first page streams and is fast, so there is no provisional page to show.
pub(super) fn commit_graph_present(root: &Path) -> bool {
    let Some(dir) = gitpoulpi_core::paths::git_dir(root) else {
        // A bare repository: its folder is the git directory.
        return graph_in(&gitpoulpi_core::paths::common_dir(root));
    };
    graph_in(&gitpoulpi_core::paths::common_dir(&dir))
}

fn graph_in(common: &Path) -> bool {
    let info = common.join("objects").join("info");
    info.join("commit-graph").is_file() || info.join("commit-graphs").is_dir()
}

/// Whether the exact Log page of a first load is still being read after the provisional one was shown.
#[derive(Default)]
pub(super) struct ExactLog {
    pending: AtomicBool,
    done: tokio::sync::Notify,
}

impl ExactLog {
    pub(super) fn is_pending(&self) -> bool {
        self.pending.load(Ordering::SeqCst)
    }

    fn begin(&self) {
        self.pending.store(true, Ordering::SeqCst);
    }

    /// The exact page has landed (or failed): the next refresh reads the Log again.
    fn finish(&self) {
        self.pending.store(false, Ordering::SeqCst);
        self.done.notify_one();
    }

    /// Resolves when an exact page that was pending has landed.
    pub(super) async fn landed(&self) {
        self.done.notified().await;
    }
}

/// What a first load's Log read gave.
pub(super) struct FirstLog {
    pub(super) result: GitResult<CommitGraph>,
    pub(super) hash: u64,
    /// `result` is the provisional page: the exact one is still coming.
    pub(super) provisional: bool,
}

/// The first load's Log: `exact_args` is the request the refresh always sends, `quick_args` the same
/// with `provisional` set. See the module text for when the quick one is used.
pub(super) async fn read_first(
    conn: &LinkConn,
    exact_args: serde_json::Value,
    quick_args: serde_json::Value,
) -> FirstLog {
    let (tx, mut rx) = oneshot::channel();
    let exact_conn = conn.clone();
    // A task of its own: it outlives this read when the provisional page is what this returns, and it is
    // the one that leaves the exact answer in the memo (`call_cached`) for the refresh that follows.
    super::shared_rt::spawn(async move {
        let _ = tx.send(
            exact_conn
                .call_cached::<CommitGraph>(OperationKind::Log, exact_args)
                .await,
        );
    });
    let exact = |landed: Result<(GitResult<CommitGraph>, u64), oneshot::error::RecvError>| {
        let (result, hash) = landed.unwrap_or_else(|_| {
            let lost: GitResult<CommitGraph> = Err(CoreError::Backend(
                gitpoulpi_i18n::msg::link_error::CONNECTION_WAS_LOST
                    .get()
                    .to_string(),
            ));
            let hash = super::refresh::json_hash(&lost);
            (lost, hash)
        });
        FirstLog {
            result,
            hash,
            provisional: false,
        }
    };
    let deadline = tokio::time::sleep(provisional_after(commit_graph_present(&conn.repo.root)));
    tokio::pin!(deadline);
    tokio::select! {
        landed = &mut rx => return exact(landed),
        _ = &mut deadline => {}
    }
    // The exact page is late: look at what the quick one says. A daemon that cannot give one (or an
    // empty history) leaves nothing to show, and the exact page is waited for as before.
    match conn
        .call::<CommitGraph>(OperationKind::Log, quick_args)
        .await
    {
        Ok(page) if !page.nodes.is_empty() => {
            conn.exact_log.begin();
            let waiting = conn.clone();
            super::shared_rt::spawn(async move {
                let _ = rx.await;
                waiting.exact_log.finish();
            });
            let result = Ok(page);
            let hash = super::refresh::json_hash(&result);
            FirstLog {
                result,
                hash,
                provisional: true,
            }
        }
        _ => exact(rx.await),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_with(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let info = dir.path().join(".git/objects/info");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        for file in files {
            let path = info.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
        dir
    }

    #[test]
    fn a_repository_with_no_graph_file_is_one_that_may_show_a_provisional_page() {
        assert!(!commit_graph_present(repo_with(&[]).path()));
    }

    #[test]
    fn a_single_file_or_a_chain_is_a_graph_file() {
        assert!(commit_graph_present(repo_with(&["commit-graph"]).path()));
        assert!(commit_graph_present(
            repo_with(&["commit-graphs/commit-graph-chain"]).path()
        ));
    }

    #[test]
    fn the_exact_page_pending_flag_follows_begin_and_finish() {
        let exact = ExactLog::default();
        assert!(!exact.is_pending());
        exact.begin();
        assert!(exact.is_pending());
        exact.finish();
        assert!(!exact.is_pending());
    }
}
