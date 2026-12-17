//! Which sub-pane has the keyboard: the lines that already bound it light up in `ui.border_focused`, on
//! all four sides. Nothing is drawn or added for the focus: the hairline separators between the panes
//! (the resize handles), the rules between stacked sub-panes, and, where a side of the pane is the
//! window's chrome, the line of that chrome (the toolbar's, the tab row's, the status line's) take the
//! colour along the stretch that bounds the focused pane, and only there. The headers inside a pane look
//! the same with or without the keyboard.
//!
//! How: the focused pane draws an [`area`] (no pixel: it tells where the pane is, while painting), and
//! each of those lines draws a [`line`] over itself, or a [`border_in`] whose [`painter`] comes after it
//! (no pixel either, unless it bounds the focused pane). A line bounds a side of the pane when it runs along that side, at most
//! [`reach`] away (the splitters' grab band, a rule's gap, a pane's margin lie between). A side with no
//! such line stays as it is (the window's edge). Each pane marks its focus through [`area`], so a test
//! finds it by its selector (`<name>-focus`).

use crate::theme::Skin;
use gpui_kit::{
    canvas, div, fill, point, px, size, Bounds, Div, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, SharedString, Styled as _, Window, WindowId,
};
use std::cell::RefCell;
use std::collections::HashMap;

/// What one window's frame knows: the focused pane's bounds and the lines drawn around.
#[derive(Default)]
struct Frame {
    area: Option<Bounds<Pixels>>,
    /// The area was marked by [`area_yielding`].
    area_yields: bool,
    lines: Vec<Bounds<Pixels>>,
    /// The borders a [`painter`] lights, by its layer.
    later: Vec<(&'static str, Bounds<Pixels>)>,
}

thread_local! {
    static FRAMES: RefCell<HashMap<WindowId, Frame>> = RefCell::new(HashMap::new());
}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

/// A new frame of `window` starts: what the last one recorded is forgotten. Called by the views that
/// render the window's root (before anything is laid out or painted).
pub fn new_frame(window: &Window) {
    let id = window_id(window);
    FRAMES.with(|f| {
        f.borrow_mut().insert(id, Frame::default());
    });
}

/// How far from a side of the focused pane a line still bounds it: half a splitter's grab band and a
/// little more (the gap of a rule, the margin of the centre's views and under the right pane's lists).
pub fn reach() -> Pixels {
    px(crate::zoom::scale(crate::util::splitter::GRIP / 2.0 + 4.0))
}

/// The focused pane: drawn last as a child of the pane (whose parent is `relative`), it records the
/// pane's bounds for the lines around it. It paints nothing.
pub fn area(name: impl Into<SharedString>) -> Div {
    area_of(name, false)
}

/// [`area`] of a view that yields to a list marked as the focused pane in the same frame: the Diff, the
/// Blame and the File View, which take the keys of a file opened from a Status list while that list stays
/// the focused pane (the terminal UI's `Focus::Status`).
pub fn area_yielding(name: impl Into<SharedString>) -> Div {
    area_of(name, true)
}

fn area_of(name: impl Into<SharedString>, yields: bool) -> Div {
    let name: SharedString = name.into();
    div()
        .debug_selector(move || format!("{name}-focus"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .child(
            canvas(
                move |bounds, window, _| {
                    let id = window_id(window);
                    FRAMES.with(|f| {
                        let mut f = f.borrow_mut();
                        let frame = f.entry(id).or_default();
                        if !yields || frame.area.is_none() || frame.area_yields {
                            frame.area = Some(bounds);
                            frame.area_yields = yields;
                        }
                    });
                },
                |_, _, _, _| {},
            )
            .size_full(),
        )
}

/// Over a hairline element (its child, the element `relative`): the stretch of the line that bounds the
/// focused pane, in `ui.border_focused`. `lit`: the line is lit already (the pointer is on it, it is
/// dragged): it keeps that look.
pub fn line(lit: bool) -> impl IntoElement {
    marker(None, None, move |_| lit)
}

/// [`line`] for a line lit while `lit(window)` holds at paint time (a splitter under the pointer).
pub fn line_unless(lit: impl Fn(&Window) -> bool + 'static) -> impl IntoElement {
    marker(None, None, lit)
}

/// Which edge of a bordered element carries its 1 px border line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// Over an element's 1 px border on `side` (its child): the stretch of that border that bounds the
/// focused pane is lit by the [`painter`] of `layer`, drawn after the element by an ancestor that does
/// not clip. Not by this child itself: an element paints its border after its children, and one that
/// clips its content keeps them off its border.
pub fn border_in(side: Side, layer: &'static str) -> impl IntoElement {
    marker(Some(side), Some(layer), |_| false)
}

/// Lights the borders of `layer` ([`border_in`]) that bound the focused pane. A child of an element that
/// does not clip, after the bordered ones (it is drawn over them, under what comes after it).
pub fn painter(layer: &'static str) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            let id = window_id(window);
            let stretches: Vec<Bounds<Pixels>> = FRAMES.with(|f| {
                let f = f.borrow();
                let Some(frame) = f.get(&id) else {
                    return Vec::new();
                };
                let Some(area) = frame.area else {
                    return Vec::new();
                };
                frame
                    .later
                    .iter()
                    .filter(|(l, _)| *l == layer)
                    .filter_map(|(_, b)| lit_stretch(*b, area, &frame.lines, reach()))
                    .collect()
            });
            let color = cx.global::<Skin>().border_focused;
            for s in stretches {
                window.paint_quad(fill(s, color));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_0()
}

fn marker(
    side: Option<Side>,
    layer: Option<&'static str>,
    lit: impl Fn(&Window) -> bool + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            // Inside the border: the element's padding box; its border is the pixel beyond it.
            let one = px(1.0);
            let b = match side {
                None => bounds,
                Some(Side::Top) => Bounds::new(
                    point(bounds.left(), bounds.top() - one),
                    size(bounds.size.width, one),
                ),
                Some(Side::Bottom) => Bounds::new(
                    point(bounds.left(), bounds.bottom()),
                    size(bounds.size.width, one),
                ),
                Some(Side::Left) => Bounds::new(
                    point(bounds.left() - one, bounds.top()),
                    size(one, bounds.size.height),
                ),
                Some(Side::Right) => Bounds::new(
                    point(bounds.right(), bounds.top()),
                    size(one, bounds.size.height),
                ),
            };
            let id = window_id(window);
            FRAMES.with(|f| {
                let mut f = f.borrow_mut();
                let frame = f.entry(id).or_default();
                frame.lines.push(b);
                if let Some(layer) = layer {
                    frame.later.push((layer, b));
                }
            });
            b
        },
        move |_, b, window, cx| {
            if layer.is_some() || lit(window) {
                return;
            }
            let id = window_id(window);
            let stretch = FRAMES.with(|f| {
                let f = f.borrow();
                let frame = f.get(&id)?;
                lit_stretch(b, frame.area?, &frame.lines, reach())
            });
            if let Some(s) = stretch {
                window.paint_quad(fill(s, cx.global::<Skin>().border_focused));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .right_0()
    .bottom_0()
}

/// Whether `b` runs up and down (taller than wide).
fn upright(b: &Bounds<Pixels>) -> bool {
    b.size.height > b.size.width
}

/// Whether `b`'s middle lies within `reach` of `at`, across its run.
fn near(b: &Bounds<Pixels>, at: Pixels, reach: Pixels) -> bool {
    let mid = if upright(b) {
        b.center().x
    } else {
        b.center().y
    };
    (mid - at).abs() <= reach
}

/// Whether `b` runs along `area`'s extent (overlapping it on its own run).
fn alongside(b: &Bounds<Pixels>, area: &Bounds<Pixels>) -> bool {
    if upright(b) {
        b.top() < area.bottom() && b.bottom() > area.top()
    } else {
        b.left() < area.right() && b.right() > area.left()
    }
}

/// The line bounding `area` on one side: the nearest of `lines` running that way, along the area,
/// within `reach` of `at`.
fn bounding(
    lines: &[Bounds<Pixels>],
    area: &Bounds<Pixels>,
    vertical: bool,
    at: Pixels,
    reach: Pixels,
) -> Option<Bounds<Pixels>> {
    lines
        .iter()
        .filter(|l| upright(l) == vertical && alongside(l, area) && near(l, at, reach))
        .min_by(|a, b| {
            let d = |l: &Bounds<Pixels>| {
                let mid = if vertical { l.center().x } else { l.center().y };
                (mid - at).abs()
            };
            d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied()
}

/// The stretch of the line `b` that bounds `area`, or `None` when `b` bounds no side of it. The stretch
/// runs from the line bounding the area's one end to the line bounding the other (its own edge where
/// there is none), so the four sides meet at the corners.
pub fn lit_stretch(
    b: Bounds<Pixels>,
    area: Bounds<Pixels>,
    lines: &[Bounds<Pixels>],
    reach: Pixels,
) -> Option<Bounds<Pixels>> {
    if !alongside(&b, &area) {
        return None;
    }
    if upright(&b) {
        let side = near(&b, area.left(), reach) || near(&b, area.right(), reach);
        if !side {
            return None;
        }
        let top = bounding(lines, &area, false, area.top(), reach).map_or(area.top(), |l| l.top());
        let bottom = bounding(lines, &area, false, area.bottom(), reach)
            .map_or(area.bottom(), |l| l.bottom());
        let (y0, y1) = (top.max(b.top()), bottom.min(b.bottom()));
        (y1 > y0).then(|| Bounds::new(point(b.left(), y0), size(b.size.width, y1 - y0)))
    } else {
        let side = near(&b, area.top(), reach) || near(&b, area.bottom(), reach);
        if !side {
            return None;
        }
        let left =
            bounding(lines, &area, true, area.left(), reach).map_or(area.left(), |l| l.left());
        let right =
            bounding(lines, &area, true, area.right(), reach).map_or(area.right(), |l| l.right());
        let (x0, x1) = (left.max(b.left()), right.min(b.right()));
        (x1 > x0).then(|| Bounds::new(point(x0, b.top()), size(x1 - x0, b.size.height)))
    }
}

/// The faint accent tint of a place something carried can be dropped on.
pub fn tint(skin: &Skin) -> Hsla {
    skin.accent.opacity(0.10)
}
