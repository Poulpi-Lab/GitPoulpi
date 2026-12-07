//! The commit column: the Log's commits in a column left of a commit's file view (the Diff, the File View
//! and Blame at a commit). Like the terminal UI's, it is a second *view* of the Log's state, never a second
//! state: the rows are the Log's own (same commits, order, lanes and selection, drawn by
//! `LogPanel::column_rows`), a click picks the Log's selection, and the window follows it
//! (`app/workspace/commit_column.rs` re-points the open view at the picked commit).
//!
//! What is the column's own: whether it is wanted (`Pref`), which list it shows when shown (`Mode`), its
//! width, and its parts (which are shown, in what order, how wide). The parts' lists are in `desktop.toml`
//! (`ui.commit_column_columns_visible` / `_order`, `parts.rs`); the preference and the mode are the
//! session's, shared with the terminal UI; the widths of the parts and of the column last for the session.
//!
//! | File       | Role |
//! |------------|------|
//! | `parts.rs` | the shared `Part` as a Log column, and the two saved lists as an order |
//! | `keys.rs`  | the column's own commands: sizing, moving, fitting, showing parts, the chooser |
//! | `edges.rs` | the parts' boundaries, dragged with the pointer |
//! | `paint.rs` | the header and the render |

mod edges;
mod keys;
mod paint;
pub mod parts;

use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_link::session_store::{self, CommitColumnSave};
use gpui_kit::{
    actions, App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, Subscription,
    UniformListScrollHandle,
};

use crate::panels::log::order::{LogColumn, Order};
use crate::panels::log::LogPanel;
use crate::prefs::{ColumnWidths, PrefsStore};

actions!(
    gp_commit_column,
    [RowUp, RowDown, PageUp, PageDown, RowHome, RowEnd, OpenMenu, Leave]
);

/// Key context of the column while it has the keyboard.
pub const CONTEXT: &str = "GpCommitColumn";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", RowUp, Some(CONTEXT)),
        KeyBinding::new("down", RowDown, Some(CONTEXT)),
        KeyBinding::new("k", RowUp, Some(CONTEXT)),
        KeyBinding::new("j", RowDown, Some(CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(CONTEXT)),
        KeyBinding::new("home", RowHome, Some(CONTEXT)),
        KeyBinding::new("end", RowEnd, Some(CONTEXT)),
        KeyBinding::new("shift-f10", OpenMenu, Some(CONTEXT)),
        KeyBinding::new("menu", OpenMenu, Some(CONTEXT)),
        KeyBinding::new("escape", Leave, Some(CONTEXT)),
    ]);
}

/// The window's shared state of the column's width (logical pixels).
pub const DEFAULT_WIDTH: f32 = 440.0;
pub const MIN_WIDTH: f32 = 240.0;
/// One keyboard step of the width.
pub const WIDTH_STEP: f32 = 40.0;
/// The room the view beside the column keeps, whatever the column asks for.
pub const MIN_VIEW: f32 = 320.0;
/// From this window width the column is shown on its own (`Pref::Auto`).
pub const AUTO_WIDTH: f32 = 1100.0;
/// One keyboard step of a part's width, and of the sideways scroll.
pub const PART_STEP: f32 = 16.0;
pub const SCROLL_STEP: f32 = 64.0;

/// The user's choice: follow the window's width, or force the column on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pref {
    Auto,
    On,
    Off,
}

impl Pref {
    fn from_saved(v: u8) -> Pref {
        match v {
            1 => Pref::On,
            2 => Pref::Off,
            _ => Pref::Auto,
        }
    }

    fn saved(self) -> u8 {
        match self {
            Pref::Auto => 0,
            Pref::On => 1,
            Pref::Off => 2,
        }
    }
}

/// Which list the column shows when it is shown: every commit with the Log's graph, or the open file's
/// own (the File History). Remembered apart from shown or hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    File,
    All,
}

impl Mode {
    pub fn state(self) -> gitpoulpi_app::palette::vocab::commit_column::ColumnState {
        use gitpoulpi_app::palette::vocab::commit_column::ColumnState as S;
        match self {
            Mode::File => S::File,
            Mode::All => S::Graph,
        }
    }
}

/// What the column asks of the window.
pub enum ColumnEvent {
    /// The menu key: the menu of the selected commit.
    Menu,
    /// Esc: the keyboard goes back to the view beside the column.
    Leave,
    /// A line for the status line.
    Say(String),
    /// The cross.
    Close,
}

impl EventEmitter<ColumnEvent> for CommitColumn {}

/// A drag of the splitter on the column's right edge: where it started and the width then.
#[derive(Clone, Copy)]
struct Drag {
    start_x: f32,
    start_w: f32,
}

pub struct CommitColumn {
    log: Entity<LogPanel>,
    session: String,
    pref: Pref,
    mode: Mode,
    /// Logical pixels; `0` is [`DEFAULT_WIDTH`].
    width: f32,
    order: Order,
    widths: ColumnWidths,
    /// A part was sized by hand: the row keeps those widths and scrolls sideways instead of squeezing.
    manual: bool,
    /// The part the keyboard sizes.
    part: LogColumn,
    hscroll: f32,
    avail: Rc<Cell<f32>>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    /// The row last scrolled to, so the list follows a selection and leaves the wheel alone.
    followed: Cell<Option<usize>>,
    drag: Option<Drag>,
    /// A part's boundary held by the pointer.
    edge: Option<edges::EdgeDrag>,
    /// The boundary under the pointer (lit).
    hovered_edge: Option<crate::prefs::Col>,
    _sub: Subscription,
}

impl Focusable for CommitColumn {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CommitColumn {
    pub fn new(log: Entity<LogPanel>, session: &str, cx: &mut Context<Self>) -> Self {
        let saved = session_store::layout(session);
        let ui = PrefsStore::get(cx).ui();
        let order = parts::from_lists(
            &ui.commit_column_columns_visible,
            &ui.commit_column_columns_order,
        );
        let sub = cx.observe(&log, |_, _, cx| cx.notify());
        Self {
            log,
            session: session.to_string(),
            pref: Pref::from_saved(saved.commit_column),
            // The session's `commit_column_mode`, as the terminal UI reads it (`ColumnMode::from_saved`, 1.4.0):
            // 2 is `All`; 1 and 0 (unset, `PaneLayout::default`) are `File`.
            mode: if saved.commit_column_mode == 2 {
                Mode::All
            } else {
                Mode::File
            },
            width: 0.0,
            order,
            widths: ColumnWidths::default(),
            manual: false,
            part: LogColumn::Graph,
            hscroll: 0.0,
            avail: Rc::new(Cell::new(DEFAULT_WIDTH)),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            followed: Cell::new(None),
            drag: None,
            edge: None,
            hovered_edge: None,
            _sub: sub,
        }
    }

    pub fn pref(&self) -> Pref {
        self.pref
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The column is wanted in a window `width` pixels wide.
    pub fn wanted(&self, width: f32) -> bool {
        match self.pref {
            Pref::On => true,
            Pref::Off => false,
            Pref::Auto => width >= AUTO_WIDTH * crate::zoom::live_factor(),
        }
    }

    /// Chooses whether the column is shown, and which list it shows when it is.
    pub fn set_pref(&mut self, pref: Pref, mode: Option<Mode>, cx: &mut Context<Self>) {
        self.pref = pref;
        if let Some(mode) = mode {
            self.mode = mode;
        }
        self.save();
        cx.notify();
    }

    fn save(&self) {
        let cols = session_store::layout(&self.session).commit_column_cols;
        session_store::save_commit_column(
            &self.session,
            CommitColumnSave {
                pref: self.pref.saved(),
                cols,
                mode: if self.mode == Mode::All { 2 } else { 1 },
            },
        );
    }

    /// The parts' choices are `desktop.toml`'s.
    fn save_parts(&self, cx: &mut Context<Self>) {
        let (visible, order) = parts::to_lists(&self.order);
        PrefsStore::set_commit_column_parts(cx, visible, order);
    }

    /// The settings files changed on disk: the parts are taken again.
    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        let ui = PrefsStore::get(cx).ui();
        self.order = parts::from_lists(
            &ui.commit_column_columns_visible,
            &ui.commit_column_columns_order,
        );
        if !self.order.shown().contains(&self.part) {
            self.part = LogColumn::Message;
        }
        cx.notify();
    }

    /// The width the column asks for.
    pub fn width(&self) -> f32 {
        if self.width <= 0.0 {
            DEFAULT_WIDTH
        } else {
            self.width
        }
    }

    pub fn shown_parts(&self) -> Vec<LogColumn> {
        self.order.shown()
    }

    pub fn part(&self) -> LogColumn {
        self.part
    }

    /// Where a keyboard-opened menu appears: inside the list, near its top.
    pub fn menu_anchor(&self) -> gpui_kit::Point<gpui_kit::Pixels> {
        let b = self.scroll.0.borrow().base_handle.bounds();
        gpui_kit::point(
            b.origin.x + crate::zoom::zpx(60.0),
            b.origin.y + crate::zoom::zpx(40.0),
        )
    }
}
