//! The scroll state of the one context menu on screen, per open level.
//!
//! A level taller than the screen shows `top..top + visible` rows and draws the
//! shared scrollbar in its right border. Exactly one menu is open at a time (a
//! new one closes the others), and `Menu::render` takes `&self`, so the state
//! lives here, keyed by the menu's id and the submenus open above the level:
//! opening another menu or another submenu starts that level at the top.
//!
//! The selection keeps being followed: `top` moves only when the selection
//! does (a key, a click), so a wheel turn or a thumb drag that scrolled the
//! window away is not undone by the next frame. The registry is cleared as a
//! frame starts and refilled by the paint, so a closed menu takes no click.

use std::cell::RefCell;

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::scrollbar::{BarDrag, Track};

/// Rows one wheel notch moves a list.
const WHEEL_ROWS: usize = 3;

#[derive(Default)]
struct Scroll {
    id: u64,
    /// The submenus open above this level.
    path: Vec<usize>,
    top: usize,
    /// The selection `top` last followed.
    followed: Option<usize>,
    rows: usize,
    visible: usize,
    /// The popup as last painted, for the wheel.
    popup: Option<Rect>,
    track: Option<Track>,
    drag: BarDrag,
}

thread_local! {
    /// One per open level, the top-level menu first.
    static SCROLL: RefCell<Vec<Scroll>> = const { RefCell::new(Vec::new()) };
}

/// Forgets last frame's popups and bars; called as a frame starts.
pub(crate) fn begin_frame() {
    SCROLL.with(|s| {
        for s in s.borrow_mut().iter_mut() {
            s.popup = None;
            s.track = None;
        }
    });
}

/// The first row to draw for level `depth` of menu `id`, under the submenus
/// `path`, with `rows` rows of which `visible` fit and `selected`
/// highlighted; records the bar's track for the popup whose bordered rect is
/// `popup`. Returns the offset and the bar.
pub(super) fn frame(
    id: u64,
    depth: usize,
    path: &[usize],
    rows: usize,
    visible: usize,
    selected: usize,
    popup: Rect,
) -> (usize, Option<Track>) {
    SCROLL.with(|s| {
        let mut levels = s.borrow_mut();
        if levels.len() <= depth {
            levels.resize_with(depth + 1, Scroll::default);
        }
        let s = &mut levels[depth];
        if s.id != id || s.path != path {
            *s = Scroll {
                id,
                path: path.to_vec(),
                ..Scroll::default()
            };
        }
        if s.followed != Some(selected) {
            s.followed = Some(selected);
            s.top = follow(s.top, selected, visible);
        }
        s.top = if visible == 0 || rows <= visible {
            0
        } else {
            s.top.min(rows - visible)
        };
        s.rows = rows;
        s.visible = visible;
        s.popup = Some(popup);
        s.track = Track::column(
            Rect::new(
                popup.right().saturating_sub(1),
                popup.y + 1,
                1,
                visible as u16,
            ),
            rows,
            visible,
            s.top,
        );
        (s.top, s.track)
    })
}

/// The smallest move of `top` that brings `selected` into view.
pub(super) fn follow(top: usize, selected: usize, visible: usize) -> usize {
    if visible == 0 || selected < top {
        selected
    } else if selected >= top + visible {
        selected + 1 - visible
    } else {
        top
    }
}

/// A mouse event for the open menu's scrollbars or wheel: `true` when it took
/// it (the event goes no further). The deepest level drawn under the pointer
/// takes the wheel.
pub(crate) fn on_mouse(mouse: MouseEvent) -> bool {
    SCROLL.with(|s| {
        let mut levels = s.borrow_mut();
        let at = (mouse.column, mouse.row).into();
        match mouse.kind {
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let Some(s) = levels
                    .iter_mut()
                    .rev()
                    .find(|s| s.popup.is_some_and(|p| p.contains(at)))
                else {
                    return false;
                };
                if s.rows <= s.visible {
                    return false;
                }
                let max = s.rows - s.visible;
                s.top = if mouse.kind == MouseEventKind::ScrollDown {
                    (s.top + WHEEL_ROWS).min(max)
                } else {
                    s.top.saturating_sub(WHEEL_ROWS)
                };
                true
            }
            MouseEventKind::Down(MouseButton::Left)
            | MouseEventKind::Drag(MouseButton::Left)
            | MouseEventKind::Up(MouseButton::Left) => {
                let press = matches!(mouse.kind, MouseEventKind::Down(_));
                let Some(s) = levels.iter_mut().rev().find(|s| {
                    s.popup.is_some()
                        && if press {
                            s.track.is_some_and(|t| t.rect.contains(at))
                        } else {
                            s.drag.held()
                        }
                }) else {
                    return false;
                };
                let held = s.drag.held();
                let (track, rows, top) = (s.track, s.rows, s.top);
                if let Some(new) = s.drag.on_mouse(track, mouse, rows, top) {
                    s.top = new;
                    true
                } else {
                    // The release of a held thumb ends the drag here.
                    held && matches!(mouse.kind, MouseEventKind::Up(_))
                }
            }
            _ => false,
        }
    })
}

/// The first row of the top-level menu drawn now (tests).
#[cfg(test)]
pub(crate) fn top() -> usize {
    SCROLL.with(|s| s.borrow().first().map_or(0, |s| s.top))
}

/// The top-level menu's bar as last painted (tests).
#[cfg(test)]
pub(crate) fn track() -> Option<Track> {
    SCROLL.with(|s| s.borrow().first().and_then(|s| s.track))
}
