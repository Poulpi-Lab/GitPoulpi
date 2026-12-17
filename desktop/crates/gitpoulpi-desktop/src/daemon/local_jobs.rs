//! The jobs this process runs itself (an update download, a workspace walk), listed next to the
//! daemon's in the Jobs panel, the status line and the palette's `Jobs: Cancel` rows.
//!
//! The daemon numbers its jobs from 1; the ids here start at [`LOCAL_BASE`], so the two never meet. The
//! store is process-wide (a job outlives the window that started it) and wakes every notifier a link
//! host registered, so the panel and the status line follow it without a poll. A cancel runs the
//! closure the job was started with, from whichever thread asks.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_ipc::{JobInfo, JobState};
use gitpoulpi_link::updates::host::LocalCancel;

use super::host::Notifier;

/// Ids from here up are this process's own jobs.
pub const LOCAL_BASE: u64 = 1 << 62;
/// Finished jobs kept in the list (the oldest go first).
const KEEP_FINISHED: usize = 20;

#[derive(Default)]
struct Store {
    next: u64,
    jobs: BTreeMap<u64, JobInfo>,
    cancels: BTreeMap<u64, LocalCancel>,
    notifiers: Vec<Arc<Notifier>>,
    /// When each job started, and the last one that ended worth a glance with when it did (the
    /// terminal UI's `jobs_ui::flash`, which counts its local jobs as the daemon's).
    started: BTreeMap<u64, Instant>,
    ended: Option<(JobInfo, Instant)>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn lock() -> MutexGuard<'static, Option<Store>> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    f(lock().get_or_insert_with(Store::default))
}

/// Whether `id` is a job of this process, not the daemon's.
pub fn is_local(id: u64) -> bool {
    id >= LOCAL_BASE
}

/// A link host's notifier: bumped whenever a local job changes.
pub fn register(notifier: &Arc<Notifier>) {
    with(|s| {
        if !s.notifiers.iter().any(|n| Arc::ptr_eq(n, notifier)) {
            s.notifiers.push(notifier.clone());
        }
    });
}

fn wake() {
    let notifiers = with(|s| s.notifiers.clone());
    for n in notifiers {
        n.bump();
    }
    crate::hosting::wake::notifier().bump();
}

/// Lists a running job worded as `label`; `cancel` stops its work. The id.
pub fn start(label: String, cancel: LocalCancel) -> u64 {
    let id = with(|s| {
        s.next += 1;
        let id = LOCAL_BASE + s.next;
        s.jobs.insert(
            id,
            JobInfo {
                id,
                // The kind is unused for a local job: `label` is the wording.
                kind: OperationKind::Status,
                repo: None,
                dest: None,
                label,
                state: JobState::Running,
                phase: None,
                progress: None,
                started_at: None,
                joiners: 0,
                queued_after: None,
                not_cancellable: None,
                error: None,
            },
        );
        s.cancels.insert(id, cancel);
        s.started.insert(id, Instant::now());
        id
    });
    wake();
    id
}

/// A running job's label changed (a percentage, "2 of 10").
pub fn relabel(id: u64, label: String) {
    with(|s| {
        if let Some(j) = s.jobs.get_mut(&id) {
            j.label = label;
        }
    });
    wake();
}

/// Ends a job (idempotent). A failed one keeps `error`.
pub fn finish(id: u64, state: JobState, error: Option<String>) {
    with(|s| {
        s.cancels.remove(&id);
        let now = Instant::now();
        let ran = s
            .started
            .remove(&id)
            .map(|t| now.saturating_duration_since(t));
        if let Some(j) = s.jobs.get_mut(&id) {
            if !j.state.is_finished() {
                j.state = state;
                j.error = error;
                // Failures and cancels always show for a moment; a success only when it took a while.
                if state != JobState::Done
                    || ran.is_some_and(|r| r >= super::host::JOB_FLASH_MIN_RUN)
                {
                    s.ended = Some((j.clone(), now));
                    std::thread::spawn(|| {
                        std::thread::sleep(super::host::JOB_FLASH);
                        wake();
                    });
                }
            }
        }
        let finished: Vec<u64> = s
            .jobs
            .iter()
            .filter(|(_, j)| j.state.is_finished())
            .map(|(id, _)| *id)
            .collect();
        let extra = finished.len().saturating_sub(KEEP_FINISHED);
        for old in finished.iter().take(extra) {
            s.jobs.remove(old);
        }
    });
    wake();
}

/// The local job that ended last when it is still worth a glance, with when it ended.
pub fn ended() -> Option<(JobInfo, Instant)> {
    with(|s| s.ended.clone())
}

/// Every local job, oldest first.
pub fn all() -> Vec<JobInfo> {
    with(|s| s.jobs.values().cloned().collect())
}

/// When a running local job started (the jobs indicator's time).
pub fn started(id: u64) -> Option<Instant> {
    with(|s| s.started.get(&id).copied())
}

/// One local job.
pub fn get(id: u64) -> Option<JobInfo> {
    with(|s| s.jobs.get(&id).cloned())
}

/// Stops job `id` through its own closure; `false` when it is not running (or not ours).
pub fn cancel(id: u64) -> bool {
    let stop = with(|s| {
        let running = s.jobs.get(&id).is_some_and(JobInfo::is_cancellable);
        running.then(|| s.cancels.get(&id).cloned()).flatten()
    });
    let Some(stop) = stop else {
        return false;
    };
    stop();
    with(|s| {
        if let Some(j) = s.jobs.get_mut(&id) {
            if !j.state.is_finished() {
                j.state = JobState::Cancelling;
            }
        }
    });
    wake();
    true
}
