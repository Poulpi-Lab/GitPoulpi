//! The pointer over everything that can be carried (a dialog's title bar, a ref pill or a Refs row, a tab,
//! a Log column header, a WIP file row, a rebase line, a board card, a reorderable Settings row, a panned
//! picture): the open hand while it is only hovered, the closed hand while it is carried, and back to the
//! open hand (or whatever is under the pointer) once it is let go. The terminal UI's `CursorShape::Grab` is
//! the open hand; a native window can also show the closed one during the drag, so it does.
//!
//! Splitters and the dialogs' edge grips keep their resize arrows: they resize, they are not carried.
//!
//! GPUI's `cursor_move()` is the closed hand (CSS `move` has no native shape there), which is why every
//! carried thing used to show a closed hand on hover. Never use it: go through [`Grab`].
//!
//! - A drag through `on_drag` uses [`Grab::grab_drag`]: the open hand on the element (inner controls with a
//!   cursor of their own keep theirs) and the closed hand as the drag's cursor from the moment it starts.
//! - A drag tracked by hand (mouse down / move / up) puts [`Grab::grab_hover`] on the element and
//!   [`carrying`] in its tree while the thing is carried.
//! - A thing a click also acts on (a tab, a row of the Log's `+N` refs popup, a folder of the changes) uses
//!   [`Grab::point_drag`]: the pointing hand at rest, the closed hand only while the drag is under way. A
//!   pill of the Log's Ref column and a Log column header show the open hand all the same (the owner's call:
//!   they are carried more than clicked); a control inside them keeps its pointing hand.
//! - A row of a list (a changed file, a Refs row, a rebase line, a card) uses [`Grab::row_drag`]: the plain
//!   arrow at rest, as every row of the terminal UI (`chrome::hit::desired_cursor_shape`), the closed hand
//!   while it is carried.
//!
//! The rest follows the same mapping: a button or a control is the pointing hand ([`Grab::point_hover`]
//! or `cursor_pointer`), a row or a menu row is the arrow with its hover fill, a text field the I-beam.
//!
//! [`shown`], [`pointing`] and [`under_pointer`] answer which of these shapes the window asks for now (tests),
//! from the markers the hands and [`shape_probe`] leave: the newest painted marker under the pointer wins, as
//! GPUI's own cursor requests do, so a control drawn over a carried thing is told apart from it.
//!
//! On Windows the toolkit shows both hands as the plain arrow: [`HOVER`] and [`HELD`] are stand-in styles
//! there, which `win_cursor` turns into our own hand cursors (see that module).

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

use gpui_kit::{
    canvas, App, CursorStyle, Entity, HitboxBehavior, HitboxId, IntoElement, ParentElement, Pixels,
    Point, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};

/// The shape over a thing that can be carried.
#[cfg(not(windows))]
pub const HOVER: CursorStyle = CursorStyle::OpenHand;
/// The shape while it is carried.
#[cfg(not(windows))]
pub const HELD: CursorStyle = CursorStyle::ClosedHand;

/// The shape over a thing that can be carried: a stand-in the window shows as our open hand.
#[cfg(windows)]
pub const HOVER: CursorStyle = CursorStyle::Crosshair;
/// The shape while it is carried: a stand-in the window shows as our closed hand.
#[cfg(windows)]
pub const HELD: CursorStyle = CursorStyle::OperationNotAllowed;

#[cfg(windows)]
mod win_cursor;

/// Makes the window show our hands for [`HOVER`] and [`HELD`] (Windows only, once per window).
fn watch(_window: &Window) {
    #[cfg(windows)]
    win_cursor::watch(_window);
}

/// The last hover hands painted (newest last), so [`shown`] can tell which one is under the pointer. Bounded:
/// a hitbox of an older frame is never hovered again, so the oldest entries only age out.
const KEPT: usize = 2048;

thread_local! {
    /// Every shape marker painted, in paint order (newest last), with the shape it stands for: the newest
    /// hovered one is the shape GPUI shows, as GPUI's own cursor requests (the last painted hovered wins).
    static SHAPES: RefCell<VecDeque<(HitboxId, CursorStyle)>> = const { RefCell::new(VecDeque::new()) };
    static CARRIED: RefCell<HashMap<SharedString, bool>> = RefCell::new(HashMap::new());
}

/// Remembers a painted hitbox and its shape (bounded, newest last).
fn note(id: HitboxId, style: CursorStyle) {
    SHAPES.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() >= KEPT {
            p.pop_front();
        }
        p.push_back((id, style));
    })
}

/// A full-size hitbox over the element, remembered with `style` once painted.
fn marker(style: CursorStyle) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            watch(window);
            note(hitbox.id, style)
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Tells [`under_pointer`] that the element it is put in shows `style` (a resize band, ...), so a hand of an
/// element under it is not taken for the shape shown there (tests). Put it after the element's own cursor.
pub fn shape_probe(style: CursorStyle) -> impl IntoElement {
    marker(style)
}

pub trait Grab: ParentElement + Styled + Sized {
    /// The open hand while the pointer is on this element.
    fn grab_hover(self) -> Self {
        self.cursor(HOVER).child(marker(HOVER))
    }

    /// The pointing hand while the pointer is on this element, as on every button ([`pointing`] tells).
    fn point_hover(self) -> Self {
        self.cursor_pointer()
            .child(marker(CursorStyle::PointingHand))
    }

    /// `on_drag` with the open hand on hover and the closed hand while the drag is on.
    fn grab_drag<T: 'static, W: 'static + Render>(
        self,
        value: T,
        constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W> + 'static,
    ) -> Self
    where
        Self: StatefulInteractiveElement,
    {
        self.grab_hover()
            .on_drag(value, move |value, at, window, cx| {
                held(window, cx);
                constructor(value, at, window, cx)
            })
    }

    /// `on_drag` for a row of a list (a changed file, a Refs row, a rebase line, a card): the plain arrow at
    /// rest, as over every row in the terminal UI (a row is lit, it is not a button), and the closed hand
    /// once the drag is under way.
    fn row_drag<T: 'static, W: 'static + Render>(
        self,
        value: T,
        constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W> + 'static,
    ) -> Self
    where
        Self: StatefulInteractiveElement,
    {
        self.on_drag(value, move |value, at, window, cx| {
            held(window, cx);
            constructor(value, at, window, cx)
        })
    }

    /// `on_drag` for a thing a click also acts on (a tab: a click shows it): the pointing hand at rest, as
    /// on every button, and the closed hand once the drag is under way.
    fn point_drag<T: 'static, W: 'static + Render>(
        self,
        value: T,
        constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W> + 'static,
    ) -> Self
    where
        Self: StatefulInteractiveElement,
    {
        self.point_hover()
            .on_drag(value, move |value, at, window, cx| {
                held(window, cx);
                constructor(value, at, window, cx)
            })
    }
}

impl<E: ParentElement + Styled + Sized> Grab for E {}

/// Called as a drag starts (in its `on_drag` constructor): the drag's cursor becomes the closed hand. GPUI
/// takes the source's hover cursor as the drag's and only sets the drag once the constructor has returned,
/// hence the deferral.
pub fn held(window: &mut Window, cx: &mut App) {
    watch(window);
    window.defer(cx, |window, cx| {
        cx.set_active_drag_cursor_style(HELD, window);
    });
}

/// For a drag tracked by hand: while `on`, the closed hand over the whole window (the pointer leaves the
/// thing it carries). `key` names the drag (one entry per carrier, so two of them never undo each other).
pub fn carrying(key: impl Into<SharedString>, on: bool) -> impl IntoElement {
    let key = key.into();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            CARRIED.with(|c| c.borrow_mut().insert(key, on));
            if on {
                watch(window);
                window.set_window_cursor_style(HELD);
            }
        },
    )
    .absolute()
    .size_0()
}

thread_local! {
    static CAPTION: RefCell<VecDeque<HitboxId>> = const { RefCell::new(VecDeque::new()) };
}

/// A layer under the title bar's controls that stands for the window's drag area there (tests): the
/// system asks the window what is under the pointer, and the title bar answers "the caption" wherever its
/// drag area is not covered by an occluding element. On Windows the caption shows the system's arrow and
/// takes the press for a window move, so a button of the title bar must cover it (`occlude`).
pub fn caption_probe() -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        |_, hitbox, window, _| {
            watch(window);
            CAPTION.with(|p| {
                let mut p = p.borrow_mut();
                if p.len() >= KEPT {
                    p.pop_front();
                }
                p.push_back(hitbox.id);
            })
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Whether the pointer is over the drag area under the title bar's controls (no control covers it there).
pub fn caption_under_pointer(window: &Window) -> bool {
    CAPTION.with(|p| p.borrow().iter().rev().any(|id| id.is_hovered(window)))
}

/// Whether the pointer rests on an element that shows the pointing hand through [`Grab::point_hover`], with
/// nothing carried and nothing with a shape of its own painted over it there (tests).
pub fn pointing(window: &Window, cx: &App) -> bool {
    under_pointer(window, cx) == Some(CursorStyle::PointingHand)
}

/// The shape the window asks for now, as far as the markers tell, in GPUI's order: a drag's cursor first,
/// then a drag tracked by hand, then the newest painted marker under the pointer (the open hand of a thing
/// that can be carried, the pointing hand of a button, a [`shape_probe`]). `None`: no marked element under
/// the pointer and nothing carried (tests).
pub fn under_pointer(window: &Window, cx: &App) -> Option<CursorStyle> {
    if let Some(style) = cx.active_drag_cursor_style() {
        return Some(style);
    }
    if CARRIED.with(|c| c.borrow().values().any(|on| *on)) {
        return Some(HELD);
    }
    SHAPES.with(|p| {
        p.borrow()
            .iter()
            .rev()
            .find(|(id, _)| id.is_hovered(window))
            .map(|(_, style)| *style)
    })
}

/// The carried-thing shape the window asks for now: a drag's cursor, the closed hand of a drag tracked by
/// hand, or the open hand of the thing under the pointer. `None`: the pointer is over nothing that can be
/// carried (or over a control drawn over it) and nothing is carried.
pub fn shown(window: &Window, cx: &App) -> Option<CursorStyle> {
    if let Some(style) = cx.active_drag_cursor_style() {
        return Some(style);
    }
    under_pointer(window, cx).filter(|s| *s == HOVER || *s == HELD)
}
