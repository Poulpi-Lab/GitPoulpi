//! A parked link: the link of a tab out of sight, kept cheap.
//!
//! A link keeps a copy of the last Log it read (the read memo of
//! `refresh::call_cached`, a few megabytes on a few thousand commits) so its
//! 2 s poll costs a few bytes while nothing changes, and a cache of the
//! commits' file lists (`commit_files_cache`). For a tab nobody looks at,
//! both are memory spent for nothing. [`DaemonLink::park`] gives them back:
//!
//! - the Log's copy and the file lists are dropped;
//! - the refreshes (the poll, a daemon event, a manual one) still run, the Log
//!   left out: the status, the refs, the stashes, the operation in progress
//!   are read as before, so the frontend still hears that something changed
//!   (a tab mark), from this window, another client or a shell;
//! - the connection, the daemon's events, the jobs, the agent requests and the
//!   on-demand reads (a Log page, a raw request) are untouched.
//!
//! [`DaemonLink::resume`] reads everything again at once, the Log included,
//! and the link is as it was. A link starts unparked; a frontend that never
//! parks sees no difference.
//!
//! [`DaemonLink::park`]: super::DaemonLink::park
//! [`DaemonLink::resume`]: super::DaemonLink::resume

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_ipc::ChangeScope;

use super::refresh::ReadMemo;

/// The parked flag a link and its handle share, and the read memo, so the
/// handle can tell whether the Log's copy is held.
#[derive(Default)]
pub struct LinkPark {
    parked: AtomicBool,
    changed: tokio::sync::Notify,
    pub(super) memo: Arc<Mutex<ReadMemo>>,
}

impl LinkPark {
    /// Asks for `parked`; true when that changed it.
    pub(super) fn set(&self, parked: bool) -> bool {
        let was = self.parked.swap(parked, Ordering::SeqCst);
        if was != parked {
            self.changed.notify_one();
        }
        was != parked
    }

    pub(super) fn is_parked(&self) -> bool {
        self.parked.load(Ordering::SeqCst)
    }

    /// Link side: resolves when [`LinkPark::set`] changed the flag.
    pub(super) async fn changed(&self) {
        self.changed.notified().await;
    }

    /// Drops the copy of the Log the memo holds.
    pub(super) fn forget_log(&self) {
        self.memo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .forget(OperationKind::Log);
    }

    /// The memo holds a copy of the Log.
    pub(super) fn holds_log(&self) -> bool {
        self.memo
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .holds(OperationKind::Log)
    }
}

/// Every scope flag but the Log.
const NOT_LOG: [ChangeScope; 8] = [
    ChangeScope::INDEX,
    ChangeScope::WORKTREE,
    ChangeScope::REFS,
    ChangeScope::STASHES,
    ChangeScope::WORKTREES,
    ChangeScope::CONFIG,
    ChangeScope::LFS,
    ChangeScope::CONFLICTS,
];

/// `scope` without the Log: what a parked link reads.
pub(super) fn without_log(scope: ChangeScope) -> ChangeScope {
    NOT_LOG
        .iter()
        .filter(|flag| scope.intersects(**flag))
        .fold(ChangeScope::NONE, |acc, flag| acc | *flag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_log_keeps_every_other_flag() {
        assert_eq!(without_log(ChangeScope::LOG), ChangeScope::NONE);
        let all = without_log(ChangeScope::ALL);
        assert!(!all.intersects(ChangeScope::LOG));
        for flag in NOT_LOG {
            assert!(all.contains(flag));
        }
        assert_eq!(
            all | ChangeScope::LOG,
            ChangeScope::ALL,
            "no flag is missing from the list"
        );
        let refs = ChangeScope::REFS | ChangeScope::LOG;
        assert_eq!(without_log(refs), ChangeScope::REFS);
    }

    #[test]
    fn setting_the_same_state_twice_is_no_change() {
        let park = LinkPark::default();
        assert!(!park.is_parked());
        assert!(park.set(true));
        assert!(!park.set(true));
        assert!(park.is_parked());
        assert!(park.set(false));
        assert!(!park.is_parked());
    }
}
