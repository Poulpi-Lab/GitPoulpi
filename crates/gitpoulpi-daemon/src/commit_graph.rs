//! Keeps git's commit-graph file current for every repository this daemon
//! serves (`git.commit_graph_maintenance`, on by default).
//!
//! A request for a repository schedules one maintenance pass for it, unless
//! one is already waiting; the pass runs [`DELAY`] later, on a blocking
//! thread, so it never delays the request that scheduled it (a tab opening
//! a large repository gets its first log page before any write starts). The
//! pass itself is [`GitBackend::maintain_commit_graph`]: an in-process check
//! (every branch tip in the file?) and, only when it is missing or stale, a
//! low-priority `git commit-graph write`. One pass runs at a time in the
//! whole process ([`WRITER`]), so two repositories never write at once and a
//! repository never has two writes of ours; another program's write is left
//! alone (the backend sees its lock). A fetch moves remote branches past the
//! file, so the pass after it writes again: GitPoulpi does not set
//! `fetch.writeCommitGraph` (git writes a split chain then, which libgit2
//! does not read, and it turns the single file into a chain).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gitpoulpi_core::domain::{CommitGraphOutcome, RepoRef};
use gitpoulpi_core::GitBackend;

/// How long after the request that scheduled it a pass runs.
pub const DELAY: Duration = Duration::from_secs(3);

/// One pass at a time, process-wide.
static WRITER: Mutex<()> = Mutex::new(());
/// Repositories with a pass waiting to run.
static SCHEDULED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
/// Passes that wrote the file, for tests and the log.
static WRITES: AtomicU64 = AtomicU64::new(0);
/// Passes that ran (whatever they found).
static PASSES: AtomicU64 = AtomicU64::new(0);
/// Passes that asked the backend (the others found nothing moved).
static CHECKS: AtomicU64 = AtomicU64::new(0);

/// The repository and [`current_print`] of the last pass that found the file
/// current.
static CHECKED: Mutex<Option<Print>> = Mutex::new(None);

/// A repository, its ref fingerprint and its commit-graph file's stamp.
type Print = (PathBuf, u64, Option<(SystemTime, u64)>);

/// What a pass's answer depends on: the refs (the read cache's fingerprint,
/// `None` while too fresh to trust) and the commit-graph file's stamp.
fn current_print(repo: &RepoRef) -> Option<Print> {
    let refs = crate::cache::fingerprint_of(&repo.root)?;
    let file = gitpoulpi_core::paths::git_dir(&repo.root).map(|d| {
        gitpoulpi_core::paths::common_dir(&d)
            .join("objects")
            .join("info")
            .join("commit-graph")
    })?;
    let stamp = std::fs::metadata(file)
        .ok()
        .and_then(|m| Some((m.modified().ok()?, m.len())));
    Some((repo.root.clone(), refs, stamp))
}

/// Test-only overrides: the delay, and the setting.
static TEST_DELAY: Mutex<Option<Duration>> = Mutex::new(None);
static TEST_ENABLED: Mutex<Option<bool>> = Mutex::new(None);

fn delay() -> Duration {
    TEST_DELAY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or(DELAY)
}

/// After a request for `repo`: schedules a pass unless one is waiting or the
/// setting is off. Costs a lock and a map lookup; spawns nothing now.
pub fn note_request(backend: Arc<dyn GitBackend>, repo: RepoRef) {
    if !enabled() {
        return;
    }
    {
        let mut scheduled = SCHEDULED.lock().unwrap_or_else(|e| e.into_inner());
        if !scheduled
            .get_or_insert_with(HashSet::new)
            .insert(repo.root.clone())
        {
            return;
        }
    }
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        forget(&repo);
        return;
    };
    runtime.spawn(async move {
        tokio::time::sleep(delay()).await;
        let _ = tokio::task::spawn_blocking(move || pass(backend.as_ref(), &repo)).await;
    });
}

fn forget(repo: &RepoRef) {
    if let Some(set) = SCHEDULED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        set.remove(&repo.root);
    }
}

/// One maintenance pass over `repo`, now (blocking). `None` when the
/// setting is off, the repository is gone or its object ids cannot be read
/// (every request on it is refused, and would schedule a failing pass).
pub fn pass(backend: &dyn GitBackend, repo: &RepoRef) -> Option<CommitGraphOutcome> {
    let _one_at_a_time = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    // Unscheduled first: a request during the pass schedules the next one.
    forget(repo);
    if !enabled()
        || !repo.root.is_dir()
        || gitpoulpi_core::object_format::check(&repo.root).is_err()
    {
        return None;
    }
    // Nothing moved since a pass found the file current: the check would read
    // `packed-refs` and the file again for the same answer (every request
    // schedules a pass, so an idle window would check every few seconds).
    let print = current_print(repo);
    if print.is_some() && *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) == print {
        PASSES.fetch_add(1, Ordering::Relaxed);
        return Some(CommitGraphOutcome::Fresh);
    }
    CHECKS.fetch_add(1, Ordering::Relaxed);
    let outcome = match backend.maintain_commit_graph(repo) {
        Ok(outcome) => {
            if matches!(outcome, CommitGraphOutcome::Fresh) {
                *CHECKED.lock().unwrap_or_else(|e| e.into_inner()) = print;
            }
            if outcome == CommitGraphOutcome::Written {
                WRITES.fetch_add(1, Ordering::Relaxed);
                tracing::info!(repo = %repo.root.display(), "commit-graph written");
            }
            Some(outcome)
        }
        Err(e) => {
            tracing::warn!(repo = %repo.root.display(), "commit-graph maintenance failed: {e}");
            None
        }
    };
    // Counted once finished, so a test waiting for it sees its write too.
    PASSES.fetch_add(1, Ordering::Relaxed);
    outcome
}

/// `git.commit_graph_maintenance` now, kept until the config file's stamp or
/// its environment variable moves (read on every request).
pub fn enabled() -> bool {
    if let Some(forced) = *TEST_ENABLED.lock().unwrap_or_else(|e| e.into_inner()) {
        return forced;
    }
    type Key = (Option<PathBuf>, Option<(SystemTime, u64)>, Option<String>);
    static CACHE: Mutex<Option<(Key, bool)>> = Mutex::new(None);
    let file = gitpoulpi_config::ConfigPaths::discover().map(|p| p.config_file());
    let stamp = file
        .as_ref()
        .and_then(|f| std::fs::metadata(f).ok())
        .and_then(|m| Some((m.modified().ok()?, m.len())));
    let key: Key = (file, stamp, std::env::var(ENV).ok());
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cached, on)) = cache.as_ref() {
        if *cached == key {
            return *on;
        }
    }
    let on = gitpoulpi_config::Settings::resolve(
        gitpoulpi_config::ConfigPaths::discover().as_ref(),
        &gitpoulpi_config::Overrides::default(),
    )
    .map(|s| s.config().git.commit_graph_maintenance)
    .unwrap_or(true);
    *cache = Some((key, on));
    on
}

/// The setting's environment override.
const ENV: &str = "GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE";

/// Test hooks: force the setting (`None`: the real one) and the delay.
#[doc(hidden)]
pub fn set_commit_graph_maintenance_for_tests(enabled: Option<bool>, delay: Option<Duration>) {
    *TEST_ENABLED.lock().unwrap_or_else(|e| e.into_inner()) = enabled;
    *TEST_DELAY.lock().unwrap_or_else(|e| e.into_inner()) = delay;
}

/// How many passes ran and how many of them wrote the file, process-wide.
#[doc(hidden)]
pub fn commit_graph_counts_for_tests() -> (u64, u64) {
    (
        PASSES.load(Ordering::Relaxed),
        WRITES.load(Ordering::Relaxed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_testkit::TestRepoBuilder;

    /// Serialises the tests of this module: the hooks are process-wide.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn graph(root: &std::path::Path) -> Option<Vec<u8>> {
        std::fs::read(root.join(".git/objects/info/commit-graph")).ok()
    }

    #[test]
    fn a_pass_writes_a_missing_file_once_and_again_after_new_commits() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        set_commit_graph_maintenance_for_tests(Some(true), None);
        let backend = gitpoulpi_cli_backend::SystemGitBackend::new();
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        let r = repo.repo_ref();
        assert_eq!(pass(&backend, &r), Some(CommitGraphOutcome::Written));
        let first = graph(repo.root()).expect("written");
        assert_eq!(pass(&backend, &r), Some(CommitGraphOutcome::Fresh));
        assert_eq!(graph(repo.root()).as_ref(), Some(&first), "not rewritten");
        repo.git(&["commit", "-q", "--allow-empty", "-m", "c3"]);
        assert_eq!(pass(&backend, &r), Some(CommitGraphOutcome::Written));
        assert_ne!(graph(repo.root()).as_ref(), Some(&first));
        set_commit_graph_maintenance_for_tests(None, None);
    }

    /// An idle window schedules a pass every few seconds: once one found the
    /// file current, the next ones ask the backend nothing until a ref or the
    /// file moves. Falsified by removing the `CHECKED` shortcut in `pass`.
    #[test]
    fn a_pass_with_nothing_moved_checks_nothing() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        set_commit_graph_maintenance_for_tests(Some(true), None);
        let backend = gitpoulpi_cli_backend::SystemGitBackend::new();
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        let r = repo.repo_ref();
        assert_eq!(pass(&backend, &r), Some(CommitGraphOutcome::Written));
        // Past the racy window of the refs and of the file just written.
        std::thread::sleep(crate::cache::RACY_WINDOW + Duration::from_millis(100));
        assert_eq!(pass(&backend, &r), Some(CommitGraphOutcome::Fresh));
        let checks = CHECKS.load(Ordering::Relaxed);
        for _ in 0..3 {
            assert_eq!(pass(&backend, &r), Some(CommitGraphOutcome::Fresh));
        }
        assert_eq!(CHECKS.load(Ordering::Relaxed), checks, "nothing moved");
        std::fs::remove_file(repo.root().join(".git/objects/info/commit-graph")).unwrap();
        assert_eq!(
            pass(&backend, &r),
            Some(CommitGraphOutcome::Written),
            "the file went"
        );
        set_commit_graph_maintenance_for_tests(None, None);
    }

    #[test]
    fn the_setting_off_means_no_pass_and_no_write() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        set_commit_graph_maintenance_for_tests(Some(false), None);
        let backend = gitpoulpi_cli_backend::SystemGitBackend::new();
        let repo = TestRepoBuilder::new().commit("c1").build();
        assert_eq!(pass(&backend, &repo.repo_ref()), None);
        assert_eq!(graph(repo.root()), None);
        set_commit_graph_maintenance_for_tests(None, None);
    }
}
