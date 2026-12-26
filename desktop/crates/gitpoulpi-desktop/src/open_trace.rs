//! The open path's trace (`GITPOULPI_TIMING=1`, lines written to the timing log file, never the
//! terminal): what happened and how long after the process started, as the terminal UI's `tui-open`
//! lines do. Each mark is written once per process (the first window's open is what is measured), so a
//! later tab or refresh adds nothing. See "The desktop" in `docs/developer/open-time.md`.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// The marks of the open path, in the order they happen.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mark {
    /// `main` began.
    ProcessStart,
    /// The window opening was requested (settings, fonts and the toolkit are ready).
    WindowOpening,
    /// The toolkit created the window and runs its constructor (the platform window and the renderer exist).
    WindowBuilding,
    /// The session's daemon is up (found, or started in this process).
    DaemonReady,
    /// The window's toolkit surface exists (`open_window` returned).
    WindowCreated,
    /// The daemon link of the first repository was started.
    LinkStarted,
    /// The first frame of a repository's workspace was drawn.
    FirstFrame,
    /// The link's first refresh was applied to the window.
    FirstRefreshApplied,
    /// The Log's first load reached the panel (its rows and graph layout are held).
    LogLoaded,
    /// The Refs sidebar's first load reached the panel.
    RefsLoaded,
    /// A frame that draws the graph's rows was painted.
    GraphDrawn,
}

impl Mark {
    fn text(self) -> &'static str {
        match self {
            Mark::ProcessStart => "process start",
            Mark::WindowOpening => "window opening",
            Mark::WindowBuilding => "window constructor running",
            Mark::DaemonReady => "session daemon ready",
            Mark::WindowCreated => "window created",
            Mark::LinkStarted => "daemon link started",
            Mark::FirstFrame => "first frame drawn",
            Mark::FirstRefreshApplied => "first refresh applied",
            Mark::LogLoaded => "log loaded into the panel",
            Mark::RefsLoaded => "refs loaded into the panel",
            Mark::GraphDrawn => "graph drawn",
        }
    }
}

fn start() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// Starts the clock: the first thing `main` does.
pub fn begin() {
    start();
    mark(Mark::ProcessStart);
}

/// Writes a line every time it is called (the loads that follow the first one, counted).
pub fn note(what: impl FnOnce() -> String) {
    gitpoulpi_ipc::timing::record("desktop-open", || {
        format!(
            "{} (+{})",
            what(),
            gitpoulpi_ipc::timing::ms(start().elapsed())
        )
    });
}

/// Writes `what` once per process, with the time since [`begin`].
pub fn mark(what: Mark) {
    if !gitpoulpi_ipc::timing::enabled() {
        return;
    }
    static SEEN: Mutex<Option<HashSet<Mark>>> = Mutex::new(None);
    let first = SEEN
        .lock()
        .map(|mut seen| seen.get_or_insert_with(HashSet::new).insert(what))
        .unwrap_or(false);
    if first {
        gitpoulpi_ipc::timing::record("desktop-open", || {
            format!(
                "{} (+{})",
                what.text(),
                gitpoulpi_ipc::timing::ms(start().elapsed())
            )
        });
    }
}
