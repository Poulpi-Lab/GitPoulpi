//! Giving the allocator's free pages back after a big read.
//!
//! A status or a log page of a big repository allocates and frees tens of megabytes on whichever
//! thread runs it. glibc keeps the pages of every thread's arena, so the resident size stays at the
//! peak: after 60 refreshes and 200 page-downs on a repository of 21,500 commits the process held
//! 205 MB where about 155 MB were live. [`trim_soon`] asks glibc to return its free pages once the
//! work is over; calls made close together make one trim, on a thread of its own, never on the
//! render thread nor the one that ran the read.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// How long after the first request for a trim the pages are returned: the read's result is dropped
/// over the next moments (answer sent, caches replaced), and a second big read right behind the
/// first shares the trim.
pub const TRIM_AFTER: Duration = Duration::from_secs(1);

/// A work shorter than this freed too little to be worth a trim.
pub const BIG_WORK: Duration = Duration::from_millis(40);

/// Coalesces requests to run `action` into one run a `delay` after the first of them.
pub struct Coalescer {
    pending: Arc<AtomicBool>,
    asked: AtomicUsize,
    delay: Duration,
    action: Arc<dyn Fn() + Send + Sync>,
}

impl Coalescer {
    pub fn new(delay: Duration, action: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            pending: Arc::new(AtomicBool::new(false)),
            asked: AtomicUsize::new(0),
            delay,
            action: Arc::new(action),
        }
    }

    /// Asks for the action `delay` from now. Returns at once; a request made while one is waiting
    /// is absorbed by it.
    pub fn request(&self) {
        self.asked.fetch_add(1, Ordering::Relaxed);
        if self.pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let pending = Arc::clone(&self.pending);
        let action = Arc::clone(&self.action);
        let delay = self.delay;
        let started = std::thread::Builder::new()
            .name("gitpoulpi-trim".into())
            .spawn(move || {
                std::thread::sleep(delay);
                pending.store(false, Ordering::Release);
                action();
            });
        if started.is_err() {
            self.pending.store(false, Ordering::Release);
        }
    }

    /// How many requests were made, absorbed ones included.
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

#[cfg_attr(not(all(target_os = "linux", target_env = "gnu")), allow(dead_code))]
static TRIMMER: std::sync::OnceLock<Coalescer> = std::sync::OnceLock::new();

/// Returns the allocator's free pages to the system a moment from now ([`TRIM_AFTER`]); several
/// calls in that time make one trim. Elsewhere than Linux with glibc, nothing to do.
pub fn trim_soon() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    TRIMMER
        .get_or_init(|| Coalescer::new(TRIM_AFTER, trim))
        .request();
}

/// Asks for a trim when a piece of work that began at `started` took long enough to have freed a
/// lot.
pub fn trim_after(started: std::time::Instant) {
    if is_big(started.elapsed()) {
        trim_soon();
    }
}

/// Whether a work of this length freed enough to be worth a trim.
pub fn is_big(took: Duration) -> bool {
    took >= BIG_WORK
}

/// Returns the allocator's free pages to the system now.
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `malloc_trim` only walks the allocator's own heaps, under their locks.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn counting(delay: Duration) -> (Coalescer, Arc<AtomicUsize>) {
        let ran = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&ran);
        (
            Coalescer::new(delay, move || {
                seen.fetch_add(1, Ordering::SeqCst);
            }),
            ran,
        )
    }

    fn wait_for(ran: &AtomicUsize, count: usize) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while ran.load(Ordering::SeqCst) < count && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn requests_made_close_together_run_the_action_once() {
        let (trimmer, ran) = counting(Duration::from_millis(150));
        for _ in 0..50 {
            trimmer.request();
        }
        assert_eq!(trimmer.asked(), 50);
        wait_for(&ran, 1);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(ran.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_request_after_the_run_makes_another() {
        let (trimmer, ran) = counting(Duration::from_millis(30));
        trimmer.request();
        wait_for(&ran, 1);
        std::thread::sleep(Duration::from_millis(30));
        trimmer.request();
        wait_for(&ran, 2);
        assert_eq!(ran.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn the_request_returns_before_the_action_runs() {
        let (trimmer, ran) = counting(Duration::from_millis(200));
        trimmer.request();
        assert_eq!(ran.load(Ordering::SeqCst), 0, "the caller never waits");
        wait_for(&ran, 1);
    }

    #[test]
    fn only_a_long_work_is_worth_a_trim() {
        assert!(!is_big(Duration::from_millis(2)));
        assert!(is_big(BIG_WORK));
    }
}
