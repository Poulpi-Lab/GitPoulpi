//! The queue the link's refreshes reach the frontend through.
//!
//! A refresh with news is queued and wakes the frontend (`NotifySend`). A
//! refresh that read nothing new (the idle 2 s poll, almost always) wakes
//! nobody: the frontend takes it whenever it next looks. A frontend that
//! only looks when woken (the desktop window, the terminal loop when no
//! timer is due) may not look for hours, and every such refresh carries the
//! whole Log: queued one after the other they held every poll's Log, about
//! 1 MB a second on a repository of a few thousand commits, tens of GB
//! overnight.
//!
//! So a quiet refresh is not queued behind the last one: it takes the place
//! of the quiet refresh still waiting, if any (one slot). The two read the
//! same thing (a quiet refresh repeats the fingerprint and generation of the
//! last one delivered), so nothing is lost; the scopes are joined, so a
//! refresh that read the refs still says so. A refresh with news first moves
//! the waiting quiet one into the queue, so the frontend sees them in the
//! order they were read.

use std::sync::mpsc::{self as std_mpsc, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::RefreshOutcome;

type Slot = Arc<Mutex<Option<RefreshOutcome>>>;

fn lock(slot: &Slot) -> MutexGuard<'_, Option<RefreshOutcome>> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

/// A new queue: the link loop's end and the frontend's.
pub fn channel() -> (OutcomeSender, OutcomeReceiver) {
    let (tx, rx) = std_mpsc::channel();
    let quiet: Slot = Arc::default();
    (
        OutcomeSender {
            tx,
            quiet: Arc::clone(&quiet),
        },
        OutcomeReceiver { rx, quiet },
    )
}

/// The link loop's end.
pub struct OutcomeSender {
    tx: std_mpsc::Sender<RefreshOutcome>,
    quiet: Slot,
}

impl OutcomeSender {
    /// Queues a refresh with news and wakes the frontend.
    pub fn send_notify(&self, outcome: RefreshOutcome) {
        {
            // Under the slot's lock: a receiver looking now sees either the
            // quiet refresh in its slot or both in the queue, in order.
            let mut quiet = lock(&self.quiet);
            if let Some(older) = quiet.take() {
                let _ = self.tx.send(older);
            }
            let _ = self.tx.send(outcome);
        }
        super::host::wake();
    }

    /// Leaves a refresh that read nothing new for the frontend's next look,
    /// in place of the one still waiting (see the module comment). No wake.
    pub fn send_quiet(&self, mut outcome: RefreshOutcome) {
        let mut quiet = lock(&self.quiet);
        if let Some(older) = quiet.take() {
            outcome.scope |= older.scope;
        }
        *quiet = Some(outcome);
    }
}

/// The frontend's end: the calls of a `std::sync::mpsc::Receiver` it uses.
pub struct OutcomeReceiver {
    rx: std_mpsc::Receiver<RefreshOutcome>,
    quiet: Slot,
}

impl OutcomeReceiver {
    /// The oldest refresh not taken yet.
    pub fn try_recv(&self) -> Result<RefreshOutcome, TryRecvError> {
        let mut quiet = lock(&self.quiet);
        match self.rx.try_recv() {
            Ok(outcome) => Ok(outcome),
            Err(e) => quiet.take().ok_or(e),
        }
    }

    /// [`OutcomeReceiver::try_recv`], waiting up to `timeout`. A refresh
    /// with news ends the wait at once; a quiet one within a few
    /// milliseconds (it wakes nothing).
    pub fn recv_timeout(&self, timeout: Duration) -> Result<RefreshOutcome, RecvTimeoutError> {
        const LOOK_EVERY: Duration = Duration::from_millis(5);
        let deadline = Instant::now() + timeout;
        loop {
            match self.try_recv() {
                Ok(outcome) => return Ok(outcome),
                Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
                Err(TryRecvError::Empty) => {}
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            match self.rx.recv_timeout(left.min(LOOK_EVERY)) {
                Ok(outcome) => return Ok(outcome),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return lock(&self.quiet)
                        .take()
                        .ok_or(RecvTimeoutError::Disconnected)
                }
            }
        }
    }

    /// Every refresh waiting, oldest first, without blocking.
    pub fn try_iter(&self) -> impl Iterator<Item = RefreshOutcome> + '_ {
        std::iter::from_fn(move || self.try_recv().ok())
    }
}
