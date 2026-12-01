//! Which windows may run at the same time inside one process.
//!
//! The integration tests of one binary share a process, and a few things in it are process-wide: the
//! language, the keymap, the LFS default, the spawner of external programs, the settings capture. Every
//! window start ([`crate::app::init`]) installs them from its own config folder, so two windows of two
//! tests running together overwrite each other's values. [`shared`] (taken by every window start, held
//! until the thread ends) lets ordinary windows run side by side; a test that sets or asserts one of those
//! values calls [`exclusive`] first and then runs with no other window alive. In the application the lock
//! is only ever taken once, by the one window start.

use std::cell::RefCell;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

static LOCK: RwLock<()> = RwLock::new(());

#[allow(dead_code)] // The guards are held for their drop.
enum Held {
    Shared(RwLockReadGuard<'static, ()>),
    Exclusive(RwLockWriteGuard<'static, ()>),
}

thread_local! {
    /// What this thread holds; released when the thread ends (a test runs on a thread of its own).
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// Takes the shared side for the rest of this thread's life (nothing to do when this thread already
/// holds either side).
pub fn shared() {
    HELD.with(|held| {
        if held.borrow().is_none() {
            let guard = LOCK.read().unwrap_or_else(|e| e.into_inner());
            *held.borrow_mut() = Some(Held::Shared(guard));
        }
    });
}

/// Takes the exclusive side for the rest of this thread's life: waits until every other thread's windows
/// are gone, and keeps new ones out meanwhile. A shared hold of this thread is given up first.
pub fn exclusive() {
    HELD.with(|held| {
        let previous = held.borrow_mut().take();
        if matches!(previous, Some(Held::Exclusive(_))) {
            *held.borrow_mut() = previous;
            return;
        }
        drop(previous);
        let guard = LOCK.write().unwrap_or_else(|e| e.into_inner());
        *held.borrow_mut() = Some(Held::Exclusive(guard));
    });
}
