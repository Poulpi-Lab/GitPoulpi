//! The hover state of the one context menu on screen: which submenu opens or
//! closes under a resting pointer (`gitpoulpi_app::menu_cascade`, the rules
//! the desktop's menus follow too).
//!
//! Like the scroll state, it lives here because exactly one menu is open at a
//! time and `Menu::render` takes `&self`: the paint records where each level
//! and row went (`painted`), every pointer move is offered to it
//! (`on_move`, from `context_menu::on_mouse`, before anything else sees the
//! event), and the menu takes the row that acts when it paints next
//! (`take_due`). The event loop wakes for that through `next_deadline`, so a
//! resting pointer opens the submenu with no further input, and nothing here
//! ever waits: the render thread only reads a deadline.
//!
//! Motion comes from the any-event mouse tracking (`?1003h`) that
//! `EnableMouseCapture` has always turned on for the hover effects, so menus
//! add no terminal mode.

use std::cell::RefCell;
use std::time::Instant;

use gitpoulpi_app::menu_cascade::{Area, Hover, Levels, Under};
use ratatui::layout::Rect;

/// One row as painted: its level, its index in that level, where its hit
/// target is (clipped by the levels drawn over it), and whether it opens a
/// submenu.
#[derive(Debug, Clone, Copy)]
pub(super) struct PaintedRow {
    pub(super) depth: usize,
    pub(super) row: usize,
    pub(super) rect: Rect,
    pub(super) submenu: bool,
}

#[derive(Default)]
struct Reg {
    /// The menu last painted.
    id: u64,
    /// Each open level's frame, as last painted.
    levels: Vec<Rect>,
    /// Whether the menu was painted in the current frame: a frame that paints
    /// none leaves the last levels for the menu's own paint to read
    /// (`take_due` runs before `painted`), but no pointer move or deadline
    /// acts on them.
    fresh: bool,
    rows: Vec<PaintedRow>,
    /// The open submenus, as row indices per level.
    path: Vec<usize>,
    hover: Hover,
}

impl Levels for Reg {
    fn open(&self) -> usize {
        self.levels.len()
    }

    fn opened_from(&self, depth: usize) -> Option<usize> {
        self.path.get(depth).copied()
    }

    fn is_submenu(&self, depth: usize, row: usize) -> bool {
        self.rows
            .iter()
            .any(|r| r.depth == depth && r.row == row && r.submenu)
    }

    fn panel(&self, depth: usize) -> Option<Area> {
        self.levels.get(depth).map(|r| area(*r))
    }
}

fn area(r: Rect) -> Area {
    Area::cells(r.x, r.y, r.width, r.height)
}

thread_local! {
    static REG: RefCell<Reg> = RefCell::new(Reg::default());
}

/// Marks last frame's levels stale; called as a frame starts.
pub(super) fn begin_frame() {
    REG.with(|r| r.borrow_mut().fresh = false);
}

/// Menu `id` was painted with these levels and rows, `path` open.
pub(super) fn painted(id: u64, levels: Vec<Rect>, rows: Vec<PaintedRow>, path: Vec<usize>) {
    REG.with(|r| {
        let mut r = r.borrow_mut();
        if r.id != id {
            r.hover.reset();
            r.id = id;
        }
        r.levels = levels;
        r.rows = rows;
        r.path = path;
        r.fresh = true;
    });
}

/// The pointer moved to `(col, row)` with no button held.
pub(super) fn on_move(col: u16, row: u16, now: Instant) {
    REG.with(|r| {
        let mut r = r.borrow_mut();
        if !r.fresh {
            r.hover.reset();
            return;
        }
        let at = Area::cells(col, row, 1, 1);
        let p = (col, row).into();
        // Deepest first: a level drawn over its parent takes the pointer.
        let under = r
            .rows
            .iter()
            .rev()
            .find(|x| x.rect.contains(p))
            .map(|x| Under::Row {
                depth: x.depth,
                row: x.row,
            })
            .or_else(|| {
                r.levels
                    .iter()
                    .rposition(|l| l.contains(p))
                    .map(Under::Level)
            })
            .unwrap_or(Under::Outside);
        let mut hover = std::mem::take(&mut r.hover);
        hover.moved(at, under, &*r, now);
        r.hover = hover;
    });
}

/// The row of menu `id` the resting pointer acts on now, `(depth, row)`.
pub(super) fn take_due(id: u64, now: Instant) -> Option<(usize, usize)> {
    REG.with(|r| {
        let mut r = r.borrow_mut();
        if r.id != id {
            return None;
        }
        let mut hover = std::mem::take(&mut r.hover);
        let due = hover.due(now, &*r);
        r.hover = hover;
        due
    })
}

/// A click or a key acted on menu `id`: the pointer's pending row does not.
pub(super) fn cancel(id: u64) {
    REG.with(|r| {
        let mut r = r.borrow_mut();
        if r.id == id {
            r.hover.cancel();
        }
    });
}

/// When a resting pointer next opens or closes a submenu: the event loop
/// wakes then and paints (`idle::next_deadline`).
pub(crate) fn next_deadline() -> Option<Instant> {
    REG.with(|r| {
        let r = r.borrow();
        if r.fresh {
            r.hover.deadline()
        } else {
            None
        }
    })
}

/// Each open level's frame as last painted, the top level first (tests).
#[cfg(test)]
pub(crate) fn painted_levels() -> Vec<Rect> {
    REG.with(|r| r.borrow().levels.clone())
}
