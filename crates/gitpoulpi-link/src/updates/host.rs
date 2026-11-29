//! What the update state machine needs from the frontend that runs it.
//!
//! The state (`super::Shared`) is process-wide, like the check it belongs to.
//! A frontend installs one [`UpdatesHost`] with [`install`]; without one the
//! machine still works: a change pokes [`crate::redraw`] and the downloads run
//! as jobs nobody lists. Hooks run on the thread that raised them and must
//! return quickly.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use gitpoulpi_ipc::JobState;

/// How a client-side job is stopped: callable from any thread, any number of
/// times.
pub type LocalCancel = Arc<dyn Fn() + Send + Sync>;

/// The frontend's side of the update state machine.
pub trait UpdatesHost: Send + Sync {
    /// Something the screen shows changed (the state, the status line, a
    /// progress percentage): repaint. The default pokes [`crate::redraw`].
    fn changed(&self) {
        crate::redraw::poke();
    }

    /// A download or an install started: list it (`label` is worded for the
    /// user) and return its id. `cancel` stops the work.
    fn job_started(&self, label: String, cancel: LocalCancel) -> u64;

    /// A running job's label changed (the download's percentage).
    fn job_relabeled(&self, id: u64, label: String);

    /// The job ended (idempotent).
    fn job_finished(&self, id: u64, state: JobState);
}

/// The host nobody installed: no job list, ids only to tell jobs apart.
struct Unlisted;

static NEXT_UNLISTED: AtomicU64 = AtomicU64::new(0);

impl UpdatesHost for Unlisted {
    fn job_started(&self, _label: String, _cancel: LocalCancel) -> u64 {
        NEXT_UNLISTED.fetch_add(1, Ordering::Relaxed) + 1
    }
    fn job_relabeled(&self, _id: u64, _label: String) {}
    fn job_finished(&self, _id: u64, _state: JobState) {}
}

static HOST: RwLock<Option<Arc<dyn UpdatesHost>>> = RwLock::new(None);

/// Installs (replaces) the frontend's host.
pub fn install(host: Arc<dyn UpdatesHost>) {
    if let Ok(mut slot) = HOST.write() {
        *slot = Some(host);
    }
}

fn current() -> Arc<dyn UpdatesHost> {
    HOST.read()
        .ok()
        .and_then(|slot| slot.clone())
        .unwrap_or_else(|| Arc::new(Unlisted))
}

pub(crate) fn changed() {
    current().changed();
}

pub(crate) fn job_start(label: String, cancel: LocalCancel) -> u64 {
    current().job_started(label, cancel)
}

pub(crate) fn job_relabel(id: u64, label: String) {
    current().job_relabeled(id, label);
}

pub(crate) fn job_finish(id: u64, state: JobState) {
    current().job_finished(id, state);
}
