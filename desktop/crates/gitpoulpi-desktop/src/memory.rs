//! The allocator's footprint over a long session.
//!
//! glibc gives every thread that allocates its own malloc arena, up to eight per core. The window runs
//! about a hundred threads (each tab's link runtime has a worker per core, plus the embedded daemon's,
//! the toolkit's and the git workers), and every refresh frees on one thread what another allocated:
//! the freed pages stay in each arena, so the resident size only grew, by about half a megabyte per
//! refresh on a repository of a few thousand commits (450 MB at start, 740 MB after 120 refreshes). Two
//! arenas keep it flat (310 MB at start, 360 MB after the same refreshes) at no measurable CPU cost.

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
