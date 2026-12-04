//! How long operations take: the Repository tab's "Push - 123 ms" lines.
//!
//! **Where it is measured:** by the window, around each request to the
//! daemon (`daemon_link::run_action`, the first load and the refreshes in
//! `daemon_link`), so the figure is the daemon's work plus the IPC round
//! trip, and an operation started by the CLI or MCP is not timed here.
//! Measuring in the daemon would also time those, but the daemon would then
//! have to push the lines to every window; the round trip is a few
//! milliseconds next to a git call.
//!
//! `log.timings` (default on) shows the durations (and lists the operations
//! that went through); `log.extended` (default off) also lists the
//! background ones. Every operation is written to the application log
//! whatever the two say: `info` for what the user asked for, `debug` for the
//! background.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use gitpoulpi_i18n::msg::activity_log as msg;

use super::feed::{self, Entry};
use crate::daemon_link::Action;

static TIMINGS: AtomicBool = AtomicBool::new(true);
static EXTENDED: AtomicBool = AtomicBool::new(false);
/// Fetches the window started on its own (auto-fetch, fetch on tab open) and
/// that have not finished yet: they travel as plain `Action::FetchAll`.
static BACKGROUND_FETCHES: AtomicU32 = AtomicU32::new(0);

/// Publishes `log.timings`, `log.extended` and `log.git_timings`. Called at
/// start-up and when Preferences changes one of them. Git timings also turn
/// on the link's per-request traces (`refresh_trace`).
pub(crate) fn install(log: &gitpoulpi_config::LogConfig) {
    TIMINGS.store(log.timings, Ordering::Relaxed);
    EXTENDED.store(log.extended, Ordering::Relaxed);
    crate::daemon_link::set_git_timings(log.git_timings);
}

/// Reads the settings file and publishes the switches (start-up).
pub(crate) fn install_from_settings() {
    if let Ok(settings) = gitpoulpi_config::Settings::resolve_ambient() {
        install(&settings.config().log);
    }
}

pub(crate) fn timings_on() -> bool {
    TIMINGS.load(Ordering::Relaxed)
}

pub(crate) fn extended_on() -> bool {
    EXTENDED.load(Ordering::Relaxed)
}

/// `log.git_timings`: every git call is listed (see `git_call`).
pub(crate) fn git_timings_on() -> bool {
    crate::daemon_link::git_timings_on()
}

/// How a backend's name reads in a line (`git2` is libgit2 with the system
/// git behind it for what libgit2 cannot do).
fn backend_text(step: &crate::daemon_link::TraceStep) -> String {
    step.backend().unwrap_or("?").to_string()
}

/// One git call as a line: the operation, the backend, the round trip, and
/// how it was answered (in process, each process with its arguments and
/// duration, or the daemon's cache).
pub(crate) fn git_call_line(step: &crate::daemon_link::TraceStep) -> String {
    use crate::daemon_link::CallPart;
    let how: Vec<String> = step
        .parts()
        .into_iter()
        .map(|part| match part {
            CallPart::InProcess { backend, ms } if backend == "git2" => msg::git_call_libgit2(ms),
            CallPart::InProcess { backend, ms } => msg::git_call_in_process(backend, ms),
            CallPart::Process { kind, args, ms } => msg::git_call_process(kind, args, ms),
            CallPart::Cache => msg::GIT_CALL_CACHE.get().to_string(),
            CallPart::HeldLog { added: 0 } => msg::GIT_CALL_LOG_KEPT.get().to_string(),
            CallPart::HeldLog { added } => msg::git_call_log_prepended(u64::from(added)),
            CallPart::Unknown => msg::GIT_CALL_UNKNOWN.get().to_string(),
        })
        .collect();
    msg::git_call_line(
        format!("{:?}", step.command),
        backend_text(step),
        step.ms,
        how.join("; "),
    )
}

/// Git timings: one git call answered. Every call goes to the application
/// log (the Activity Log's Application tab), the complete record; the Git
/// operations tab groups them per action and per refresh after an action.
pub(crate) fn git_call(repo: &Path, step: &crate::daemon_link::TraceStep) {
    let repo = super::repo_text(repo);
    tracing::info!(target: "git", repo = repo.as_str(), "{}", git_call_line(step));
}

/// Git timings: an action ended after `ms`, with these git calls. One entry
/// on the Git operations tab, kept (one per action), the calls in its
/// details.
pub(crate) fn action_git_calls(
    repo: &Path,
    action: &str,
    ms: u64,
    steps: &[crate::daemon_link::TraceStep],
) {
    if !git_timings_on() {
        return;
    }
    let mut entry = Entry::operation(repo, msg::op_git_calls(action), ms, false);
    entry.message = steps
        .iter()
        .map(git_call_line)
        .collect::<Vec<_>>()
        .join("\n");
    feed::push(entry);
}

/// The refresh that showed an action's result was drawn at `drawn_at`: one
/// entry on the Git operations tab (kept, one per action) with the time from
/// the action's answer to the repaint, split into the wait, the reads and
/// apply plus draw, and one line per read in its details. Always a debug
/// line in the application log.
pub(crate) fn refresh_trace(
    repo: &Path,
    trace: &crate::daemon_link::RefreshTrace,
    applied_at: std::time::Instant,
    drawn_at: std::time::Instant,
) {
    use crate::daemon_link::refresh_trace::ms_between;
    let total = ms_between(trace.answered_at, drawn_at);
    let detail = msg::refresh_after_detail(
        &trace.action,
        trace.wait_ms(),
        trace.reads_ms(),
        ms_between(trace.read_at, drawn_at).max(ms_between(applied_at, drawn_at)),
    );
    let title = msg::OP_REFRESH_AFTER.get().to_string();
    let repo_text = super::repo_text(repo);
    tracing::info!(target: "git", repo = repo_text.as_str(), "{title} - {total} ms - {detail}");
    if !git_timings_on() {
        return;
    }
    let mut lines = vec![detail];
    lines.extend(trace.steps.iter().map(git_call_line));
    let mut entry = Entry::operation(repo, title, total, false);
    entry.message = lines.join("\n");
    feed::push(entry);
}

/// The window is about to send an automatic `FetchAll`.
pub(crate) fn expect_background_fetch() {
    BACKGROUND_FETCHES.fetch_add(1, Ordering::SeqCst);
}

/// Whether a fetch the window started on its own is still going.
pub(crate) fn background_fetch_pending() -> bool {
    BACKGROUND_FETCHES.load(Ordering::SeqCst) > 0
}

/// A `FetchAll` finished: whether it was one the window started on its own.
fn take_background_fetch(action: &Action) -> bool {
    if !matches!(action, Action::FetchAll) {
        return false;
    }
    // Not `fetch_update`: deprecated on newer toolchains, see `undo_ui`.
    let mut n = BACKGROUND_FETCHES.load(Ordering::SeqCst);
    while n > 0 {
        match BACKGROUND_FETCHES.compare_exchange(n, n - 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return true,
            Err(now) => n = now,
        }
    }
    false
}

/// A fetch the window started on its own gave up on a git lock (another
/// process, often another installation, was writing the refs): it is not an
/// error to show, the next interval tries again. Only a debug line.
pub(crate) fn background_fetch_skipped(repo: &Path) {
    if take_background_fetch(&Action::FetchAll) {
        let repo = super::repo_text(repo);
        tracing::debug!(target: "tui", repo = repo.as_str(), "auto-fetch skipped: a git lock is held");
    }
}

/// What an action is called in the list; `None` for the many small
/// mutations (stage a file, create a tag) that are not worth a line.
pub(crate) fn label_for(action: &Action) -> Option<String> {
    let action = match action {
        Action::AutoStashed(inner) | Action::AllowSensitive(inner) => inner,
        other => other,
    };
    Some(
        match action {
            Action::Push { .. }
            | Action::PullThenPush { .. }
            | Action::FetchThenForcePush { .. } => msg::OP_PUSH,
            Action::Pull(_) => msg::OP_PULL,
            Action::PullAllBranches(_) => msg::OP_PULL_ALL_BRANCHES,
            Action::Fetch(_) | Action::FetchAll => msg::OP_FETCH,
            Action::CheckoutBranch(_)
            | Action::CheckoutCommit(_)
            | Action::CheckoutThen { .. }
            | Action::CheckoutPullRequestHead { .. } => msg::OP_CHECKOUT,
            Action::Merge(_) => msg::OP_MERGE,
            Action::Rebase(_) | Action::RebaseInteractive(_) => msg::OP_REBASE,
            Action::Commit { .. } | Action::ComposeCommits { .. } => msg::OP_COMMIT,
            Action::StashPush
            | Action::StashPushWith { .. }
            | Action::StashFile(_)
            | Action::StashPop(_)
            | Action::StashApply(_)
            | Action::StashDrop(_) => msg::OP_STASH,
            _ => return None,
        }
        .get()
        .to_string(),
    )
}

/// An action finished in `ms` milliseconds. Returns the duration to attach
/// to the success or failure entry the caller is about to make (`None` when
/// timings are off or the action is not one that is timed).
pub(crate) fn action_finished(action: &Action, repo: &Path, ms: u64, ok: bool) -> Option<u64> {
    let label = label_for(action)?;
    let background = take_background_fetch(action);
    log_line(repo, &label, ms, ok, background);
    let shown = timings_on().then_some(ms);
    if !ok {
        return shown;
    }
    if background {
        record_background(repo, label, ms);
        return None;
    }
    shown
}

/// A timed operation that has no feed entry of its own (the caller passes
/// `ms` on to an entry it already makes, or this makes one).
pub(crate) fn record(repo: &Path, label: String, ms: u64) {
    log_line(repo, &label, ms, true, false);
    if timings_on() {
        feed::push(Entry::operation(repo, label, ms, false));
    }
}

/// A background operation: always in the application log (`debug`), in the
/// list only under `log.extended`.
pub(crate) fn record_background(repo: &Path, label: String, ms: u64) {
    if extended_on() && timings_on() {
        feed::push_background(Entry::operation(repo, label, ms, true));
    }
}

/// The background refresh and its kind of work: debug line and (extended)
/// list entry.
pub(crate) fn background(repo: &Path, label: String, ms: u64) {
    log_line(repo, &label, ms, true, true);
    record_background(repo, label, ms);
}

fn log_line(repo: &Path, label: &str, ms: u64, ok: bool, background: bool) {
    let outcome = if ok { "" } else { " (failed)" };
    let repo = super::repo_text(repo);
    let repo = repo.as_str();
    if background {
        tracing::debug!(target: "tui", repo, "{label} - {ms} ms{outcome}");
    } else {
        tracing::info!(target: "tui", repo, "{label} - {ms} ms{outcome}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The switches are process-wide: tests that flip them take the lock.
    fn lock() -> std::sync::MutexGuard<'static, ()> {
        crate::activity_log::TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    fn repo() -> PathBuf {
        PathBuf::from("/tmp/timing-repo")
    }

    #[test]
    fn a_pull_is_timed_with_its_duration() {
        let _guard = lock();
        install(&gitpoulpi_config::LogConfig::default());
        let action = Action::Pull(Default::default());
        let ms = action_finished(&action, &repo(), 123, true);
        assert_eq!(ms, Some(123));
    }

    #[test]
    fn an_action_without_a_name_is_not_timed() {
        let _guard = lock();
        install(&gitpoulpi_config::LogConfig::default());
        let action = Action::StageAll;
        assert_eq!(action_finished(&action, &repo(), 5, true), None);
    }

    #[test]
    fn timings_off_means_no_duration() {
        let _guard = lock();
        let off = gitpoulpi_config::LogConfig {
            timings: false,
            ..Default::default()
        };
        install(&off);
        let action = Action::Pull(Default::default());
        assert_eq!(action_finished(&action, &repo(), 9, true), None);
        install(&gitpoulpi_config::LogConfig::default());
    }

    #[test]
    fn background_lines_need_extended_logging() {
        let _guard = lock();
        install(&gitpoulpi_config::LogConfig::default());
        let before = feed::snapshot().len();
        background(&repo(), "Refresh".into(), 4);
        assert_eq!(feed::snapshot().len(), before, "extended is off");
        install(&gitpoulpi_config::LogConfig {
            extended: true,
            ..Default::default()
        });
        background(&repo(), "Refresh".into(), 4);
        background(&repo(), "Refresh".into(), 6);
        let lines: Vec<_> = feed::snapshot()
            .into_iter()
            .filter(|e| e.background)
            .collect();
        assert_eq!(lines.len(), 1, "the newest refresh replaces the older one");
        assert_eq!(lines[0].duration_ms, Some(6));
        install(&gitpoulpi_config::LogConfig::default());
    }

    /// Git timings (`log.git_timings`): the refresh after an action is one
    /// kept entry (answer to repaint) with a line per read naming the
    /// backend and how it was answered; an action's calls are another;
    /// nothing is listed with the setting off, and the switch follows it.
    #[test]
    fn git_timings_list_the_refresh_after_an_action_and_the_actions_calls() {
        use crate::daemon_link::{RefreshTrace, TraceStep};
        use gitpoulpi_core::domain::OperationKind;
        use gitpoulpi_ipc::trace::{GitCall, ReadTrace};
        use std::time::{Duration, Instant};
        let _guard = lock();
        let at = Instant::now();
        let log = TraceStep {
            command: OperationKind::Log,
            ms: 55,
            daemon: Some(ReadTrace {
                ran_us: 54_000,
                backend: "git2".into(),
                ..Default::default()
            }),
        };
        let config = TraceStep {
            command: OperationKind::RepoConfig,
            ms: 12,
            daemon: Some(ReadTrace {
                ran_us: 11_000,
                backend: "system".into(),
                calls: vec![GitCall {
                    kind: "system git".into(),
                    args: "config --local --list -z".into(),
                    us: 11_000,
                }],
                cached: false,
                targeted: None,
            }),
        };
        let trace = RefreshTrace {
            action: "Pushing".into(),
            answered_at: at,
            started_at: at + Duration::from_millis(2),
            read_at: at + Duration::from_millis(60),
            steps: vec![log.clone(), config.clone()],
        };
        let drawn = at + Duration::from_millis(75);
        install(&gitpoulpi_config::LogConfig::default());
        assert!(!crate::daemon_link::git_timings_on(), "off by default");
        let before = feed::snapshot().len();
        refresh_trace(&repo(), &trace, at + Duration::from_millis(61), drawn);
        action_git_calls(&repo(), "Pushing", 40, std::slice::from_ref(&config));
        assert_eq!(feed::snapshot().len(), before, "git timings are off");

        install(&gitpoulpi_config::LogConfig {
            git_timings: true,
            ..Default::default()
        });
        assert!(crate::daemon_link::git_timings_on());
        refresh_trace(&repo(), &trace, at + Duration::from_millis(61), drawn);
        let lines = feed::snapshot();
        let total = &lines[0];
        assert_eq!(total.title, "Refresh after an action");
        assert_eq!(total.duration_ms, Some(75));
        let detail: Vec<&str> = total.message.lines().collect();
        assert!(detail[0].starts_with("Pushing: "), "{detail:?}");
        assert!(detail[0].contains("reads 58 ms"), "{detail:?}");
        assert_eq!(detail[1], "Log (git2 backend): 55 ms, libgit2 54 ms");
        assert_eq!(
            detail[2],
            "RepoConfig (system backend): 12 ms, system git: git config --local --list -z 11 ms"
        );
        action_git_calls(&repo(), "Pushing", 40, &[config]);
        let lines = feed::snapshot();
        assert_eq!(lines[0].title, "Git calls: Pushing");
        assert_eq!(lines[0].duration_ms, Some(40));
        // Kept per action, not replaced: two refreshes, two entries.
        refresh_trace(&repo(), &trace, at + Duration::from_millis(61), drawn);
        assert_eq!(
            feed::snapshot()
                .iter()
                .filter(|e| e.title == "Refresh after an action")
                .count(),
            2
        );
        install(&gitpoulpi_config::LogConfig::default());
        assert!(!crate::daemon_link::git_timings_on());
    }

    #[test]
    fn an_automatic_fetch_is_background_and_a_manual_one_is_not() {
        let _guard = lock();
        install(&gitpoulpi_config::LogConfig::default());
        expect_background_fetch();
        assert!(take_background_fetch(&Action::FetchAll));
        assert!(!take_background_fetch(&Action::FetchAll), "used up");
        assert!(!take_background_fetch(&Action::StageAll));
    }
}
