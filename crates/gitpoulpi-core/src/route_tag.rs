//! Which backend kind answered the last `GitBackend` call on this thread.
//!
//! The daemon's per-operation router (`gitpoulpi_daemon::backend::
//! RoutedBackend`) records a [`RouteTag`] for every call it routes, on the
//! thread that makes the call (backend calls are synchronous). Whoever
//! times or logs git calls (the Activity Log's timings) reads it right after
//! the call with [`take`], so each entry can say which kind did the work,
//! without the router knowing about the timing code or the other way round.
//!
//! The ids are the config words (`libgit2`, `system-git`, and any kind added
//! later) and the family ids of `gitpoulpi_config::OperationFamily`, kept as
//! text so this crate stays free of the config schema. The tag is the
//! *routed* kind: a call routed to libgit2 that `Git2Backend` hands to the
//! git program for correctness (an LFS repository, commit hooks...) is still
//! tagged `libgit2`.

use std::cell::Cell;

/// One routing decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteTag {
    /// The operation family id (`status`, `network`).
    pub family: &'static str,
    /// The backend kind id (`libgit2`, `system-git`).
    pub backend: &'static str,
}

thread_local! {
    static LAST: Cell<Option<RouteTag>> = const { Cell::new(None) };
}

/// Records the decision of the call about to run on this thread.
pub fn record(tag: RouteTag) {
    LAST.with(|c| c.set(Some(tag)));
}

/// The last decision on this thread, cleared (`None` when the call was not
/// routed, e.g. a daemon built from one implementation in a test).
pub fn take() -> Option<RouteTag> {
    LAST.with(Cell::take)
}

/// The last decision on this thread, left in place.
pub fn last() -> Option<RouteTag> {
    LAST.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_tag_is_read_once_and_stays_on_its_thread() {
        let tag = RouteTag {
            family: "status",
            backend: "libgit2",
        };
        record(tag);
        assert_eq!(last(), Some(tag));
        std::thread::spawn(|| assert_eq!(take(), None))
            .join()
            .unwrap();
        assert_eq!(take(), Some(tag));
        assert_eq!(take(), None);
    }
}
