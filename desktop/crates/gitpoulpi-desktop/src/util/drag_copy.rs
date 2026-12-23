//! What follows the pointer while something is carried: an exact copy of the element picked up (a ref pill,
//! a Refs row, a tab, a Log column header, a changed file, a rebase line, a board card, a reorderable row),
//! faded to [`OPACITY`], where the element was and moving with the pointer from the spot it was taken by.
//! Never a label of its own: the copy is drawn by the same code as the element ([`Look`]), at the element's
//! own size, measured as it was last drawn ([`Measure`]).
//!
//! The copy takes no part in the gestures: a [`Look`] draws the element without its handlers, ids of its
//! own controls or test selectors (each source builds it with its `live` flag off), so the drop still lands
//! on what is under the pointer and the drop-target highlighting is unchanged.
//!
//! - A drag through `on_drag` uses [`CopyDrag::copy_drag`] (with the hand of [`Grab`] it asks for).
//! - A drag tracked by hand (the Log's column headers) draws [`frame`] itself where the element now is.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, AnyElement, App, AppContext as _, Bounds, Context, Div, Hsla,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, Point, Render, Size,
    StatefulInteractiveElement, Styled, WeakEntity, Window,
};

use super::grab::Grab;

/// How opaque the copy is: the element shows through as carried, and what it passes over stays readable.
pub const OPACITY: f32 = 0.65;

/// The test selector of the copy's frame.
pub const SELECTOR: &str = "drag-copy";

/// Draws the carried element as it looks, without its handlers.
pub type Look = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Where the element was last drawn, as a layer of it is laid out: the box inside its border.
#[derive(Clone, Default)]
pub struct Measure(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Measure {
    /// A full-size layer of the element that notes its bounds as it is laid out (no hitbox, no paint).
    pub fn probe(&self) -> impl IntoElement {
        let at = self.0.clone();
        canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    /// The bounds last noted.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }
}

/// The element being carried: where its whole box starts (the pointer less the spot it was taken by), its
/// whole box's size once a move of the drag reported it (border included, which the layer inside it does
/// not see), and the copy to redraw when that size is known.
struct Carried {
    origin: Point<Pixels>,
    size: Option<Size<Pixels>>,
    view: WeakEntity<DragCopy>,
}

thread_local! {
    static CARRIED: RefCell<Option<Carried>> = const { RefCell::new(None) };
}

/// A move of a drag reported `bounds` for an element that can be carried: when it is the element carried,
/// its whole box gives the copy its size.
fn note_bounds(bounds: Bounds<Pixels>, cx: &mut App) {
    let near = |a: Pixels, b: Pixels| (a - b).abs() < gpui_kit::px(0.5);
    let redraw = CARRIED.with(|c| {
        let mut c = c.borrow_mut();
        let c = c.as_mut()?;
        let same = near(c.origin.x, bounds.origin.x) && near(c.origin.y, bounds.origin.y);
        (same && c.size != Some(bounds.size)).then(|| {
            c.size = Some(bounds.size);
            c.view.clone()
        })
    });
    if let Some(view) = redraw {
        let _ = view.update(cx, |_, cx| cx.notify());
    }
}

/// The copy's frame: `look` at `size` (the element's own), faded, laid out as in a row.
pub fn frame(size: Option<Size<Pixels>>, look: AnyElement) -> Div {
    div()
        .debug_selector(|| SELECTOR.to_string())
        .flex()
        .items_center()
        .when_some(size, |d, s| d.w(s.width).h(s.height))
        .overflow_hidden()
        .opacity(OPACITY)
        .child(look)
}

/// The copy of an element that shows the ground it stands on rather than a fill of its own (a Log column
/// header on its row, a tab on its bar): `look` laid on `ground`, inside an `edge` line when the element
/// shows one there, so the copy reads as the element over whatever it passes, as a Refs row's copy does,
/// and not as loose text.
pub fn on_ground(look: impl IntoElement, ground: Hsla, edge: Option<Hsla>) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .relative()
        .bg(ground)
        .child(look)
        // Drawn over the element, not around it: the element keeps its own size and places.
        .when_some(edge, |d, c| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .border_1()
                    .border_color(c),
            )
        })
}

/// The drag's view: the copy, drawn by the toolkit where the element was, moved as the pointer moves.
pub struct DragCopy {
    look: Look,
    /// The element's size as laid out when it was picked up (inside its border).
    laid: Option<Size<Pixels>>,
}

impl Render for DragCopy {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        let whole = CARRIED.with(|c| {
            c.borrow()
                .as_ref()
                .filter(|c| c.view == me)
                .and_then(|c| c.size)
        });
        // The toolkit draws a carried thing outside the window's root.
        crate::cjk_font::with_fallbacks(frame(whole.or(self.laid), (self.look)(window, cx)))
    }
}

/// The drag view of an element measured by `measure`, picked up with the pointer `at` from its corner.
pub fn copy(
    measure: &Measure,
    look: Look,
    at: Point<Pixels>,
    window: &Window,
    cx: &mut App,
) -> gpui_kit::Entity<DragCopy> {
    let laid = measure.bounds().map(|b| b.size);
    let view = cx.new(|_| DragCopy { look, laid });
    let origin = window.mouse_position() - at;
    CARRIED.with(|c| {
        *c.borrow_mut() = Some(Carried {
            origin,
            size: None,
            view: view.downgrade(),
        })
    });
    view
}

/// Which hand a carried element shows at rest ([`Grab`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// The open hand ([`Grab::grab_drag`]): a ref pill.
    Open,
    /// The plain arrow of a list row ([`Grab::row_drag`]).
    Row,
    /// The pointing hand of a thing a click also acts on ([`Grab::point_drag`]): a tab.
    Point,
}

pub trait CopyDrag: Grab + StatefulInteractiveElement {
    /// `on_drag` whose view is the faded copy `look` draws, at this element's size. `started` runs as the
    /// drag starts (what the source notes about it).
    fn copy_drag<T: 'static>(
        self,
        hand: Hand,
        value: T,
        look: Look,
        started: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        let measure = Measure::default();
        let probe = measure.probe();
        let view = move |v: &T, at: Point<Pixels>, window: &mut Window, cx: &mut App| {
            started(v, window, cx);
            copy(&measure, look.clone(), at, window, cx)
        };
        let el = self
            .child(probe)
            .on_drag_move::<T>(|ev, _, cx| note_bounds(ev.bounds, cx));
        match hand {
            Hand::Open => el.grab_drag(value, view),
            Hand::Row => el.row_drag(value, view),
            Hand::Point => el.point_drag(value, view),
        }
    }
}

impl<E: Grab + StatefulInteractiveElement> CopyDrag for E {}

/// `look` as a [`Look`].
pub fn look(f: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Look {
    Rc::new(f)
}

/// A debug selector only on the live element (a copy never takes the element's test selector).
pub trait LiveSelector: gpui_kit::InteractiveElement + Sized {
    fn live_selector(self, live: bool, f: impl FnOnce() -> String) -> Self {
        if live {
            self.debug_selector(f)
        } else {
            self
        }
    }
}

impl<E: gpui_kit::InteractiveElement + Sized> LiveSelector for E {}
