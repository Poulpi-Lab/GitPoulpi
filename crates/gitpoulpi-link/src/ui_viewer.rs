//! The bridge half of the agent-view viewer: the queues the daemon link and
//! the render loop hand each other (inbound intents and state requests,
//! outgoing reports and presence). Plain data; the painting stays in
//! `ui_viewer`, which re-exports this.

pub mod plan;
pub mod proposals;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{RepoId, UiControl};

use gitpoulpi_ipc::ui::{
    UiIntent, UiOrigin, UiOutcome, UiReportArgs, UiReportBody, UiState, ViewerId, ViewerInfo,
};

static FRONTEND: OnceLock<String> = OnceLock::new();

/// Names the frontend in this process' viewer id (`<frontend>-<pid>-<time>`),
/// so `gitpoulpi ui viewers` tells a terminal window from a desktop one. Call
/// it once, before the first `viewer_id()`; later calls (and calls after the
/// id exists) are ignored. Unset, the id starts with `tui`.
pub fn set_frontend(name: &str) {
    let _ = FRONTEND.set(name.to_owned());
}

fn build_id(frontend: &str, pid: u32, nanos: u32) -> String {
    format!("{frontend}-{pid}-{nanos:x}")
}

/// This process' viewer id, created once: every window the process restarts
/// into (a tab switch) re-attaches with it, so the daemon sees one viewer.
pub fn viewer_id() -> &'static ViewerId {
    static ID: OnceLock<ViewerId> = OnceLock::new();
    ID.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let frontend = FRONTEND.get().map_or("tui", String::as_str);
        ViewerId(build_id(frontend, std::process::id(), nanos))
    })
}

/// A request pushed by the daemon to this window.
pub enum Inbound {
    Intent {
        id: u64,
        /// Boxed: a conflict proposal carries a whole file's picks.
        intent: Box<UiIntent>,
        origin: UiOrigin,
    },
    State {
        id: u64,
        include_text: bool,
    },
}

/// What the link thread and the render loop hand each other.
pub struct UiBridge {
    /// Tells one bridge from the next (a window's link is replaced on Retry).
    pub serial: u64,
    inbox: Mutex<VecDeque<Inbound>>,
    outbox: Mutex<Vec<UiReportArgs>>,
    info: Mutex<Option<ViewerInfo>>,
    info_dirty: AtomicBool,
    wake: tokio::sync::Notify,
}

impl Default for UiBridge {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            serial: NEXT.fetch_add(1, Ordering::Relaxed),
            inbox: Default::default(),
            outbox: Default::default(),
            info: Default::default(),
            info_dirty: Default::default(),
            wake: Default::default(),
        }
    }
}

impl UiBridge {
    /// Reader side: a request for this window.
    pub fn push_inbound(&self, request: Inbound) {
        self.inbox
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(request);
        crate::redraw::poke();
    }

    pub fn take_inbound(&self) -> Vec<Inbound> {
        self.inbox
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
            .collect()
    }

    pub fn report(&self, report: UiReportArgs) {
        self.outbox
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(report);
        self.wake.notify_one();
    }

    /// Answers a launcher's `RaiseWindow` (`Ok`: it did what it could; `Err`:
    /// nothing worked, and the launcher starts a new window).
    pub fn report_raise(&self, id: u64, result: Result<String, String>) {
        let outcome = match result {
            Ok(_) => UiOutcome::Applied {
                state: UiState::default(),
            },
            Err(reason) => UiOutcome::refused(reason),
        };
        self.report(UiReportArgs {
            id,
            body: UiReportBody::Outcome { outcome },
        });
    }

    pub fn publish(&self, info: ViewerInfo) {
        *self.info.lock().unwrap_or_else(|e| e.into_inner()) = Some(info);
        self.info_dirty.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// Link side: resolves when there is something to send.
    pub async fn woken(&self) {
        self.wake.notified().await;
    }

    /// Link side: the presence to send if it changed, and the answers.
    pub fn take_outgoing(&self) -> (Option<ViewerInfo>, Vec<UiReportArgs>) {
        let info = if self.info_dirty.swap(false, Ordering::SeqCst) {
            self.info.lock().unwrap_or_else(|e| e.into_inner()).clone()
        } else {
            None
        };
        let reports = std::mem::take(&mut *self.outbox.lock().unwrap_or_else(|e| e.into_inner()));
        (info, reports)
    }
}

// The viewer's neutral data and timings (the painting stays in the terminal UI).

/// How long a `notify` toast stays up.
pub const TOAST_FOR: Duration = Duration::from_secs(6);
/// How long the "Shown by ..." toast of an applied intent stays up.
pub const SHOWN_FOR: Duration = Duration::from_secs(4);
/// A deferred intent offered on the chip expires after this.
pub const CHIP_FOR: Duration = Duration::from_secs(60);
/// Two applied intents are at least this far apart, so the screen never strobes.
pub const DWELL: Duration = Duration::from_millis(400);
/// An intent that arrives this soon after the user's last key or click is
/// deferred: the user is in the middle of something.
pub const RECENT_INPUT: Duration = Duration::from_millis(1500);
/// An intent still unapplied this long after it arrived (held back by the
/// dwell, or the window was busy) is dropped as `Refused("stale")`: the agent
/// gave up waiting (the daemon's own timeout is 8 s) and the screen it
/// meant has moved on. `GITPOULPI_UI_STALE_MS` overrides it (tests).
pub fn stale_after() -> Duration {
    static MS: OnceLock<u64> = OnceLock::new();
    Duration::from_millis(*MS.get_or_init(|| {
        std::env::var("GITPOULPI_UI_STALE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8000)
    }))
}
/// The most lines `ui state --text` returns.
pub const TEXT_LINES: usize = 200;

/// A rectangle in cells (the frontend converts from its own type).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

/// What the window knows about itself this frame, as plain data.
pub struct Facts {
    pub active_repo: RepoId,
    /// Every tab's repository and whether it is the active one.
    pub tabs: Vec<(RepoId, bool)>,
    pub central: &'static str,
    pub focus: &'static str,
    pub right_panel: &'static str,
    pub overlay: Option<&'static str>,
    pub input_busy: bool,
    pub log_selected: Option<usize>,
    pub selected_commit: Option<String>,
    /// The central pane, for `ui state --text`.
    pub central_area: Area,
    /// The Settings screen's page id and the row an agent landed on.
    pub settings: Option<(&'static str, Option<String>)>,
    /// The open diff / file, for `ui state` (`agent_look.rs`).
    pub diff: Option<serde_json::Value>,
    pub file: Option<serde_json::Value>,
    /// The open merge editor, for `ui state`.
    pub merge: Option<serde_json::Value>,
}

/// An intent waiting for the window's next tick.
pub struct Queued {
    pub id: u64,
    pub intent: UiIntent,
    pub origin: UiOrigin,
    /// When the window received it (the stale-drop clock).
    pub at: Instant,
}

/// The answer an applied intent gets after the next drawn frame.
pub enum Report {
    Applied,
    Partial(String),
    /// A proposal's dialog opened (its id).
    Proposed(String),
}

/// What the user chose on the chip or from the palette, for the next tick.
#[derive(Default)]
pub struct Wishes {
    pub accept: bool,
    pub back: bool,
    /// A view the user chose from the window itself (the workspace search's
    /// Enter): applied like an intent, but not announced as an agent's.
    pub go: Option<UiIntent>,
}

/// The `UiOrigin::client` of a view the user chose in this window: applied
/// through the intent machinery (tab switch carried across the window
/// restart, Log paging, Back) without the "shown by" toast or the tab mark.
pub const LOCAL_CLIENT: &str = "workspace-search";

/// Whether `origin` is the user's own choice: made in this window (see
/// [`LOCAL_CLIENT`]) or typed in a terminal (`gitpoulpi --add`).
pub fn is_local(origin: &UiOrigin) -> bool {
    origin.client == LOCAL_CLIENT || origin.client == gitpoulpi_ipc::ui::ADD_CLIENT
}

/// The origin of a view the user chose in this window.
pub fn local_origin() -> UiOrigin {
    UiOrigin {
        client: LOCAL_CLIENT.into(),
        label: None,
        control: UiControl::Auto,
    }
}

/// An asynchronous follow-up of a view change: ticked once per window tick
/// until it lands or its deadline passes.
pub enum Reveal {
    /// Put the Log's selection back on a commit once the Log has it.
    SelectCommit {
        oid: gitpoulpi_core::domain::Oid,
        until: Instant,
    },
    /// An agent's `show commit` / `show ref` waiting for the Log to page in
    /// the commit.
    Show(Box<ShowReveal>),
    /// An agent's `show diff` / `show file`: select the commit, wait for
    /// the file and its rows, then place the view.
    View(Box<ViewReveal>),
    /// An agent's `highlight` on a diff, waiting for the whole-file layout
    /// it widened the diff to (the line was outside every hunk).
    Highlight(Box<HighlightReveal>),
}

/// How often a pending reveal looks at the window again (the Log page it
/// waits for lands on a channel the tick does not own).
pub const REVEAL_POLL: Duration = Duration::from_millis(50);

/// The commit an agent asked to see, and what goes with it.
pub struct CommitGoal {
    pub oid: gitpoulpi_core::domain::Oid,
    pub also: Vec<gitpoulpi_core::domain::Oid>,
    pub files: bool,
    pub focus: Option<gitpoulpi_ipc::ui::PaneId>,
}

/// An intent whose answer waits for an asynchronous step.
pub struct ShowReveal {
    /// The daemon's id when the agent is still waiting for the answer.
    pub id: Option<u64>,
    pub origin: UiOrigin,
    /// What the toast calls it.
    pub what: String,
    pub goal: CommitGoal,
    /// Already decided to answer `Partial` with this note when the rest
    /// works out (a ref row selected, its commit unreachable).
    pub note: Option<String>,
    /// The view already moved (a ref row is selected): failing to reach the
    /// commit is a `Partial`, not a `NotFound`.
    pub moved: bool,
    /// The Back stack got a snapshot for this intent.
    pub pushed: bool,
    pub started: Instant,
    /// The current step's deadline.
    pub until: Instant,
    pub poll_at: Instant,
    pub pages: u32,
}

/// An agent's `show diff` / `show file` on its way to the screen.
pub struct ViewReveal {
    pub id: Option<u64>,
    pub origin: UiOrigin,
    pub what: String,
    /// The intent being shown (`ShowDiff` or `ShowFile`).
    pub goal: UiIntent,
    /// The commit a diff of a commit is shown from, while it is paged in
    /// and selected in the Log.
    pub select: Option<Box<ShowReveal>>,
    /// A `Partial` note to answer with once the rest works out.
    pub note: Option<String>,
    /// The Diff view / File View is open (the view moved).
    pub opened: bool,
    /// The diff was switched to the whole-file layout to reach a line.
    pub widened: bool,
    pub pushed: bool,
    pub started: Instant,
    /// The current step's deadline.
    pub until: Instant,
    pub poll_at: Instant,
    /// Test hook (`GITPOULPI_UI_REVEAL_HOLD_MS`): do nothing before this, so
    /// a test can press a key while the reveal is pending.
    pub hold_until: Option<Instant>,
}

/// A `highlight` that widened the open diff and waits for its rows.
pub struct HighlightReveal {
    pub id: Option<u64>,
    pub origin: UiOrigin,
    pub what: String,
    /// The side (0 old, 1 new) and first line of the band.
    pub side: usize,
    pub from: u32,
    pub pushed: bool,
    pub started: Instant,
    pub until: Instant,
    pub poll_at: Instant,
}

/// Columns of left context kept when scrolling to a column.
const COLUMN_CONTEXT: usize = 8;

/// The horizontal scroll that brings (1-based) `column` into view with a
/// little context to its left; `0` while it fits without scrolling.
pub fn h_offset_for(column: usize) -> usize {
    if column <= COLUMN_CONTEXT + 2 {
        0
    } else {
        column - COLUMN_CONTEXT
    }
}

/// The first scrolled row that shows `row` a third of the way down.
pub fn scroll_for(row: usize, height: usize) -> usize {
    row.saturating_sub(height / 3)
}

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn id_names_the_frontend_and_defaults_to_tui() {
        assert_eq!(build_id("desktop", 7, 0xab), "desktop-7-ab");
        assert_eq!(build_id("tui", 7, 0xab), "tui-7-ab");
        // No test sets the frontend, so the process id keeps the default.
        assert!(viewer_id().0.starts_with("tui-"));
    }

    #[test]
    fn a_column_scrolls_with_left_context_and_a_near_one_does_not() {
        assert_eq!(h_offset_for(1), 0);
        assert_eq!(h_offset_for(10), 0);
        assert_eq!(h_offset_for(90), 82);
    }

    #[test]
    fn a_row_lands_a_third_of_the_way_down() {
        assert_eq!(scroll_for(2, 30), 0);
        assert_eq!(scroll_for(120, 30), 110);
    }
}
