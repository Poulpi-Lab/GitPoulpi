//! How many times each main pane rendered on this thread: the frame bench (`tests/perf_bench_window.rs`)
//! reports it per scenario, and the frame guard (`tests/log/frame_cost_window.rs`) checks that the Log
//! renders once per frame. Per thread, so tests running side by side do not see each other's.

use std::cell::Cell;

/// The panes counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Log,
    Refs,
    Right,
}

thread_local! {
    static COUNTS: [Cell<u64>; 3] = const { [Cell::new(0), Cell::new(0), Cell::new(0)] };
}

/// `pane` rendered once more.
pub fn note(pane: Pane) {
    COUNTS.with(|c| c[pane as usize].set(c[pane as usize].get() + 1));
}

/// How many times `pane` rendered on this thread so far.
pub fn renders(pane: Pane) -> u64 {
    COUNTS.with(|c| c[pane as usize].get())
}
