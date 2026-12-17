//! The allocator's footprint over a long session.
//!
//! glibc gives every thread that allocates its own malloc arena, up to eight per core. The window runs
//! about a hundred threads (each tab's link runtime has a worker per core, plus the embedded daemon's,
//! the toolkit's and the git workers), and every refresh frees on one thread what another allocated:
//! the freed pages stay in each arena, so the resident size only grew, by about half a megabyte per
//! refresh on a repository of a few thousand commits (450 MB at start, 740 MB after 120 refreshes). Two
//! arenas keep it flat (310 MB at start, 360 MB after the same refreshes) at no measurable CPU cost.
//!
//! What a closed tab or a tab out of the warm set (`app::tabs::warm`) frees stays in those arenas too:
//! [`trim_soon`] hands the free pages back to the system once the tab's data is gone.

/// How many malloc arenas the process may use.
pub const ARENAS: i32 = 2;

/// Caps the malloc arenas at [`ARENAS`]. Call first thing in `main`, before any thread is started.
/// Elsewhere than Linux with glibc, nothing to do.
pub fn cap_arenas() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `mallopt` only sets an allocator parameter; called before any other thread exists.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, ARENAS);
    }
}

/// How long after a tab gave its data back (or closed) the allocator is asked to return its free pages:
/// the dropped entities and the link's caches are freed over the next frames and on the link's threads.
pub const TRIM_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

static TRIM_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Returns the allocator's free pages to the system a moment from now ([`TRIM_AFTER`]), off the UI
/// thread; several calls in that time make one. Freed memory otherwise stays in glibc's heaps: a closed
/// tab or a tab out of the warm set gave back about 8 MB of live data, and the resident size did not
/// move. Elsewhere than Linux with glibc, nothing to do.
pub fn trim_soon(cx: &gpui_kit::App) {
    use std::sync::atomic::Ordering;
    if TRIM_PENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    let executor = cx.background_executor().clone();
    executor
        .clone()
        .spawn(async move {
            executor.timer(TRIM_AFTER).await;
            TRIM_PENDING.store(false, Ordering::Release);
            trim();
        })
        .detach();
}

/// Returns the allocator's free pages to the system now.
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `malloc_trim` only walks the allocator's own heaps, under their locks.
    unsafe {
        libc::malloc_trim(0);
    }
}
