//! Movable dialogs, as the terminal UI's `dialog_kit::Win`: drag a dialog's title bar to move it, the
//! close cross keeps priority, a drag goes on outside the dialog, and the place is kept per dialog id for
//! the session. The toolkit's dialog only has a top margin, so the place is an offset in the surface's
//! margins and the title bar is a strip laid under the dialog's own first row (the title row).
//!
//! A dialog adopts it with [`attach`] in its `open_dialog` closure instead of `.content(..)`.

use std::collections::HashMap;

use crate::zoom::zpx;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::{
    div, point, px, App, AppContext as _, Context, Global, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _,
    Styled as _, Window,
};

/// Height of the title bar a press takes hold of, in pixels at zoom 1.
const BAR_H: f32 = 40.0;
/// How far the title strip lies inside the dialog's surface (its border and rounding).
const SURFACE_EDGE: Pixels = px(2.0);
/// Room kept on the right for the close cross, which keeps its press.
const CLOSE_W: f32 = 44.0;

#[derive(Default)]
struct Places {
    /// Where each dialog id was put, as an offset from where the dialog opens.
    by_id: HashMap<&'static str, Point<Pixels>>,
    /// The pointer's last position while a title bar is held.
    last: Option<Point<Pixels>>,
    /// Where the dialog stands with no offset (its strip's corner, read at the first move of a drag): the
    /// layout of a frame is stale for the moves of the next one, so the clamp is done on this.
    base: Option<Point<Pixels>>,
}

impl Global for Places {}

fn places(cx: &mut App) -> &mut Places {
    if !cx.has_global::<Places>() {
        cx.set_global(Places::default());
    }
    cx.global_mut::<Places>()
}

/// Where dialog `id` is (an offset from where it opens), zero until it is moved.
pub fn offset(cx: &App, id: &str) -> Point<Pixels> {
    cx.try_global::<Places>()
        .and_then(|p| p.by_id.get(id).copied())
        .unwrap_or_default()
}

/// Puts dialog `id` back where it opens.
pub fn reset(cx: &mut App, id: &'static str) {
    places(cx).by_id.remove(id);
}

/// What a title-bar drag carries: nothing, the move is read from the pointer.
struct Held;

struct Ghost;

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_0()
    }
}

/// Gives `dialog` its movable frame: its place (`id`'s offset) and, laid under `view`, the title bar.
/// `view` is the dialog's content; its first row is the one that carries the title.
pub fn attach<V>(dialog: Dialog, id: &'static str, view: V, cx: &App) -> Dialog
where
    V: IntoElement + Clone + 'static,
{
    let at = offset(cx, id);
    dialog
        .ml(at.x)
        .mt(at.y)
        .content(move |content, _, _| content.relative().child(bar(id)).child(view.clone()))
}

/// The title bar: a strip over the top of the dialog, left of the close cross.
fn bar(id: &'static str) -> impl IntoElement {
    div()
        .id(gpui_kit::SharedString::from(format!("dialog-bar-{id}")))
        .debug_selector(move || format!("dialog-bar-{id}"))
        .absolute()
        .top_0()
        .left_0()
        .right(zpx(CLOSE_W))
        .h(zpx(BAR_H))
        .cursor_move()
        .on_mouse_down(MouseButton::Left, |ev, _, cx| {
            let p = places(cx);
            p.last = Some(ev.position);
            p.base = None;
        })
        .on_drag(Held, |_, _, _, cx| cx.new(|_| Ghost))
        .on_drag_move::<Held>(move |ev, window, cx| {
            let here = ev.event.position;
            let Some(last) = places(cx).last.replace(here) else {
                return;
            };
            // The dialog stays inside the window: its top left corner within [0, window - its width], and
            // the title bar never below the bottom edge.
            let view = window.viewport_size();
            let held = places(cx);
            let now = held.by_id.get(id).copied().unwrap_or_default();
            let base = *held.base.get_or_insert(point(
                ev.bounds.origin.x - now.x - SURFACE_EDGE,
                ev.bounds.origin.y - now.y - SURFACE_EDGE,
            ));
            let room = view.width - ev.bounds.size.width - zpx(CLOSE_W);
            let want = point(now.x + (here.x - last.x), now.y + (here.y - last.y));
            let at = point(
                want.x.max(-base.x).min((room - base.x).max(-base.x)),
                want.y
                    .max(-base.y)
                    .min((view.height - zpx(BAR_H) - base.y).max(-base.y)),
            );
            if at == now {
                return;
            }
            held.by_id.insert(id, at);
            window.refresh();
        })
        .on_mouse_up(MouseButton::Left, |_, _, cx| {
            places(cx).last = None;
        })
}

/// `dialog.movable("id", view, cx)` in place of `.content(..)`: the dialog's content, in a movable frame.
pub trait Movable {
    fn movable<V>(self, id: &'static str, view: V, cx: &App) -> Self
    where
        V: IntoElement + Clone + 'static;
}

impl Movable for Dialog {
    fn movable<V>(self, id: &'static str, view: V, cx: &App) -> Self
    where
        V: IntoElement + Clone + 'static,
    {
        attach(self, id, view, cx)
    }
}
