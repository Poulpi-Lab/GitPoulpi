//! Every splitter of the desktop looks and grabs the same: a band [`GRIP`] pixels thick centred on the line
//! it moves (easy to aim, and narrow enough to leave the content and the scrollbars beside it their
//! presses), the resize cursor of its axis, and the line lit in the accent colour while the pointer is on
//! the band or while it is dragged (the terminal UI lights a grab strip the same way,
//! `pane_layout::paint_resize_strip`). The panes' own dividers are the kit's resize handles: they get the
//! same lit line through [`pane_handle`].

use crate::theme::Skin;
use crate::zoom::zpx;
use gpui_kit::base::{ResizeHandleContext, ResizeHandleRenderer, ResizeHandleState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, px, AnyElement, App, Axis, Div, HitboxBehavior, HitboxId, Hsla,
    InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString, Stateful,
    Styled as _, Window,
};

/// How thick a splitter's grab band is, in pixels at 100 %.
pub const GRIP: f32 = 8.0;

/// The line a splitter moves: `Vertical` sits between side-by-side boxes (it resizes widths),
/// `Horizontal` between stacked ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Vertical,
    Horizontal,
}

/// The splitter `name` (its element id, its `debug_selector` and its hover group): a band [`GRIP`] thick
/// across the whole length of its parent, the line centred in it. `rest` is the line's colour while
/// nothing touches it (`None`: not drawn), `held` lights it while it is dragged. The caller places the
/// band (in the flow, or `absolute` with half of [`GRIP`] on either side of the boundary) and adds the
/// press.
pub fn grip(
    name: impl Into<SharedString>,
    line: Line,
    held: bool,
    rest: Option<Hsla>,
    skin: &Skin,
) -> Stateful<Div> {
    grip_of(name, line, held, rest, skin, false, false)
}

/// Half the grab band of a column edge ([`edge_grip`]): half of [`GRIP`] at the zoom, snapped to a device
/// pixel (`zoom::snap`), so a band placed `edge_half()` left of a snapped edge starts on a device pixel.
pub fn edge_half() -> f32 {
    crate::zoom::snap(crate::zoom::scale(GRIP) / 2.0)
}

/// How wide a column edge's lit line is (under the pointer, held), in logical pixels as the toolkit lays
/// it out: the width of the row tint's edge bar (`panels::log::rows`, `ROW_BAR_PX` at the zoom), so the
/// lit line, which ends on the edge, covers exactly the tint's edge pixels.
pub fn edge_lit_width() -> f32 {
    crate::zoom::as_laid_out(crate::zoom::scale(EDGE_LIT_PX).round().max(1.0))
}

/// [`edge_lit_width`] at 100 % zoom, before it is laid out.
pub const EDGE_LIT_PX: f32 = 2.0;

/// [`grip`] for a table's column edge (the Log's, the Radar's): the band is `2 * edge_half()` wide, to be
/// placed `edge_half()` left of the snapped edge. At rest its 1 px line starts exactly on the edge; lit
/// (under the pointer, held) the line ends on the edge instead, [`edge_lit_width`] wide, over the last
/// pixels of the cell left of it: the row tint's edge bar on every row, which the band, drawn after the
/// rows (deferred), covers. Lit beside the tint, the owner saw the tint's bar and the accent line side by
/// side. Never centred: centring a line in an even band put it half a pixel off, which the toolkit rounds
/// to one side or the other depending on the scale.
pub fn edge_grip(
    name: impl Into<SharedString>,
    held: bool,
    rest: Option<Hsla>,
    skin: &Skin,
) -> Stateful<Div> {
    grip_of(name, Line::Vertical, held, rest, skin, false, true)
}

/// [`grip`] whose line is a side of the sub-panes it separates: it lights in `ui.border_focused` along
/// the sub-pane with the keyboard (`util::focus_mark`), unless the pointer or a drag lights it already.
pub fn grip_bounding(
    name: impl Into<SharedString>,
    line: Line,
    held: bool,
    rest: Option<Hsla>,
    skin: &Skin,
) -> Stateful<Div> {
    grip_of(name, line, held, rest, skin, true, false)
}

fn grip_of(
    name: impl Into<SharedString>,
    line: Line,
    held: bool,
    rest: Option<Hsla>,
    skin: &Skin,
    bounding: bool,
    on_edge: bool,
) -> Stateful<Div> {
    let name: SharedString = name.into();
    let accent = skin.accent;
    let selector = name.clone();
    let group = name.clone();
    let rest = rest.unwrap_or(gpui_kit::transparent_black());
    // The band's hitbox, so the focus light knows the pointer is on the band (it is lit then).
    let hit: std::rc::Rc<std::cell::Cell<Option<HitboxId>>> = Default::default();
    let mark = div()
        .debug_selector({
            let selector = selector.clone();
            move || format!("{selector}-line")
        })
        .relative()
        .flex_none()
        .when(held, |d| d.bg(accent))
        .when(!held, |d| d.bg(rest))
        .when(bounding, |d| {
            let hit = hit.clone();
            d.child(crate::util::focus_mark::line_unless(move |window| {
                held || hit.get().is_some_and(|h| h.is_hovered(window))
            }))
        });
    let band = div()
        .id(gpui_kit::ElementId::Name(name.clone()))
        .debug_selector(move || selector.to_string())
        .group(group.clone())
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(marker(line, hit));
    match line {
        // The probe tells the tests the band shows its resize arrow over whatever lies under it (a Log
        // header's open hand).
        Line::Vertical if on_edge => {
            let half = edge_half();
            let lit = edge_lit_width();
            band.w(px(2.0 * half)).h_full().cursor_col_resize().child(
                mark.absolute()
                    .top_0()
                    .bottom_0()
                    .when(held, |d| d.left(px(half - lit)).w(px(lit)))
                    .when(!held, |d| d.left(px(half)).w(px(1.0)))
                    .group_hover(group, move |s| s.bg(accent).left(px(half - lit)).w(px(lit))),
            )
        }
        .child(crate::util::grab::shape_probe(
            gpui_kit::CursorStyle::ResizeColumn,
        )),
        Line::Vertical => band
            .w(zpx(GRIP))
            .h_full()
            .cursor_col_resize()
            .children(across(mark, line, held, group, accent))
            .child(crate::util::grab::shape_probe(
                gpui_kit::CursorStyle::ResizeColumn,
            )),
        Line::Horizontal => band
            .h(zpx(GRIP))
            .w_full()
            .cursor_row_resize()
            .children(across(mark, line, held, group, accent))
            .child(crate::util::grab::shape_probe(
                gpui_kit::CursorStyle::ResizeRow,
            )),
    }
}

/// How thick a splitter's line is lit (under the pointer, held), in logical pixels: the panes' divider's
/// ([`pane_handle`]), so every lit line of the desktop is one width.
pub const LIT_PX: f32 = 2.0;

/// Where a band's 1 px hairline starts, from the band's start (snapped to a device pixel).
fn rest_offset() -> f32 {
    crate::zoom::snap(crate::zoom::scale(GRIP) / 2.0 - 0.5)
}

/// Where a band's lit line ([`LIT_PX`] thick) starts, from the band's start: over the hairline, as centred
/// on it as whole device pixels allow (each is as thick as the toolkit lays it out). A mark drawn on the
/// line a band moves (the Refs pane's drop line) sits there too, so it covers the hairline exactly.
pub fn lit_offset() -> f32 {
    let s = crate::zoom::device_scale().max(f32::EPSILON);
    let (rest_d, lit_d) = (
        (crate::zoom::as_laid_out(1.0) * s).round(),
        (crate::zoom::as_laid_out(LIT_PX) * s).round(),
    );
    rest_offset() - ((lit_d - rest_d).max(0.0) / 2.0).floor() / s
}

/// The hairline `rest` (1 px) and its lit line ([`LIT_PX`]) across a band [`GRIP`] thick, each placed at
/// its own fixed offset from the band's start, snapped to a device pixel (`zoom::snap`) so the toolkit
/// keeps it as it is: the lit line covers the hairline at every zoom and display scale. Both are laid out
/// once at their own size: only their colours follow the pointer. (The line used to be one box centred in
/// the band whose thickness grew from 1 to 2 px in its hover style: the toolkit lays a box out before it
/// knows the hover, so the lit line kept the hairline's 1 px, and the centring's half pixel was rounded
/// to one side or the other depending on the scale.)
fn across(rest: Div, line: Line, held: bool, group: SharedString, accent: Hsla) -> [Div; 2] {
    let (rest_at, lit_at) = (rest_offset(), lit_offset());
    let lit = div()
        .absolute()
        .flex_none()
        .when(held, |d| d.bg(accent))
        .group_hover(group, move |s| s.bg(accent));
    match line {
        Line::Vertical => [
            rest.absolute()
                .top_0()
                .bottom_0()
                .left(px(rest_at))
                .w(px(1.0)),
            lit.top_0().bottom_0().left(px(lit_at)).w(px(LIT_PX)),
        ],
        Line::Horizontal => [
            rest.absolute()
                .left_0()
                .right_0()
                .top(px(rest_at))
                .h(px(1.0)),
            lit.left_0().right_0().top(px(lit_at)).h(px(LIT_PX)),
        ],
    }
}

thread_local! {
    /// The splitter bands painted lately (newest last) and their line, so [`hovered`] can tell whether the
    /// pointer rests on one. Bounded: a hitbox of an older frame is never hovered again.
    static PAINTED: std::cell::RefCell<std::collections::VecDeque<(HitboxId, Line)>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// How many painted bands [`PAINTED`] keeps.
const KEPT: usize = 1024;

/// A full-size hitbox over a band, remembered once painted.
fn marker(
    line: Line,
    hit: std::rc::Rc<std::cell::Cell<Option<HitboxId>>>,
) -> impl gpui_kit::IntoElement {
    canvas(
        move |bounds, window, _| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            hit.set(Some(hitbox.id));
            hitbox
        },
        move |_, hitbox, _, _| {
            PAINTED.with(|p| {
                let mut p = p.borrow_mut();
                if p.len() >= KEPT {
                    p.pop_front();
                }
                p.push_back((hitbox.id, line));
            })
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The splitter band the pointer rests on now, by the line it moves: where the window shows that band's
/// resize arrows (tests). `None` over anything else.
pub fn hovered(window: &Window) -> Option<Line> {
    PAINTED.with(|p| {
        p.borrow()
            .iter()
            .rev()
            .find(|(id, _)| id.is_hovered(window))
            .map(|(_, line)| *line)
    })
}

/// A plain separator line between two stacked sub-panes that cannot be resized: the same hairline a
/// splitter draws at rest, [`GRIP`] tall so the panes sit where they would beside a splitter.
pub fn rule(name: impl Into<SharedString>, skin: &Skin) -> Div {
    let name: SharedString = name.into();
    let border = skin.border;
    div()
        .debug_selector(move || name.to_string())
        .flex_none()
        .w_full()
        .h(zpx(GRIP))
        .flex()
        .items_center()
        .child(
            div()
                .relative()
                .flex_none()
                .w_full()
                .h(px(1.0))
                .bg(border)
                // A side of the sub-panes it separates: lit along the one with the keyboard.
                .child(crate::util::focus_mark::line(false)),
        )
}

/// The look of the panes' dividers (the kit's resize handles, whose band is already about [`GRIP`] wide):
/// the hairline at rest, the accent line under the pointer, pressed and dragged.
pub fn pane_handle() -> ResizeHandleRenderer {
    std::rc::Rc::new(|handle, window, cx| Some(pane_line(handle, window, cx)))
}

fn pane_line(handle: &ResizeHandleContext, _: &mut Window, cx: &mut App) -> AnyElement {
    let skin = cx.global::<Skin>();
    let lit = handle.state() != ResizeHandleState::Idle;
    let (color, thick) = if lit {
        (skin.accent, LIT_PX)
    } else {
        (skin.border, 1.0)
    };
    let tag = if lit {
        "pane-divider-lit"
    } else {
        "pane-divider-rest"
    };
    // At rest the divider is a side of the panes beside it: lit along the sub-pane with the keyboard
    // (`util::focus_mark`).
    let line = div()
        .debug_selector(move || tag.to_string())
        .relative()
        .flex_none()
        .bg(color)
        .child(crate::util::focus_mark::line(lit));
    match handle.axis() {
        // The handle's content box is the 1 px line: a 2 px one hangs half a pixel on either side.
        Axis::Horizontal => line.h_full().w(px(thick)).ml(px((1.0 - thick) / 2.0)),
        _ => line.w_full().h(px(thick)).mt(px((1.0 - thick) / 2.0)),
    }
    .into_any_element()
}
