//! Real pointer gestures for the window tests of the working-changes area: where a thing was drawn is
//! read back from the `debug_selector` bounds, and the events go through the window like a mouse's.
#![allow(dead_code)]

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext,
};

/// Redraws a few frames so the layout and the selectors settle.
pub fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        cx.run_until_parked();
    }
}

pub fn bounds(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
) -> gpui_kit::Bounds<Pixels> {
    settle(cx, window);
    let mut v = VisualTestContext::from_window(window, cx);
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    v.debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn"))
}

/// The size of the element drawn with `debug_selector` `sel`.
pub fn size_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
) -> gpui_kit::Size<Pixels> {
    bounds(cx, window, sel).size
}

/// The centre of the element drawn with `debug_selector` `sel`.
pub fn centre(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Point<Pixels> {
    bounds(cx, window, sel).center()
}

/// A point `dx` from the left edge of `sel`, vertically centred.
pub fn left_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
    dx: f32,
) -> Point<Pixels> {
    let b = bounds(cx, window, sel);
    Point::new(b.origin.x + gpui_kit::px(dx), b.center().y)
}

pub fn drawn(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> bool {
    settle(cx, window);
    let mut v = VisualTestContext::from_window(window, cx);
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    v.debug_bounds(sel).is_some()
}

pub fn click_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>, m: Modifiers) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, m);
    v.simulate_mouse_down(at, MouseButton::Left, m);
    v.simulate_mouse_up(at, MouseButton::Left, m);
    v.run_until_parked();
}

pub fn double_click_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    for count in [1, 2] {
        v.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        v.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
        });
    }
    v.run_until_parked();
}

pub fn right_click_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    v.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    v.run_until_parked();
}

/// Turns the mouse wheel over `over` (a `debug_selector`) until `sel` is drawn inside the window.
pub fn reveal_in(cx: &mut TestAppContext, window: AnyWindowHandle, over: &str, sel: &str) {
    for _ in 0..80 {
        let view = cx
            .update_window(window, |_, w, _| w.viewport_size())
            .unwrap();
        let b = bounds(cx, window, sel);
        let top = bounds(cx, window, over);
        if b.top() >= top.top() && b.bottom() <= view.height - gpui_kit::px(8.0) {
            return;
        }
        let at = top.center();
        let delta = if b.top() < top.top() { 240.0 } else { -240.0 };
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_event(gpui_kit::ScrollEvent {
            position: at,
            delta: gpui_kit::ScrollDelta::Pixels(Point::new(
                gpui_kit::px(0.0),
                gpui_kit::px(delta),
            )),
            ..Default::default()
        });
        v.run_until_parked();
    }
    panic!("`{sel}` could not be scrolled into view");
}

/// [`reveal_in`] over Settings' rows.
pub fn reveal(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    reveal_in(cx, window, "settings-rows", sel);
}

/// Press at `from`, move to `to` in steps, release.
pub fn drag(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    from: Point<Pixels>,
    to: Point<Pixels>,
) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(from, None, m);
    v.simulate_mouse_down(from, MouseButton::Left, m);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        v.simulate_mouse_move(p, MouseButton::Left, m);
    }
    v.simulate_mouse_up(to, MouseButton::Left, m);
    v.run_until_parked();
}

/// The centre of the label of the Refs sidebar row named `label` in `kind`'s section, from where it was drawn.
/// The sidebar rows are real elements: a left click, a double click and a drag work on them like anywhere
/// else, as long as the point is on the row's label (the check mark and the eye column left of it have their
/// own clicks, and the earlier helper aimed at them).
pub fn refs_row_centre(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    kind: gitpoulpi_desktop::panels::refs::SectionKind,
    label: &str,
) -> Point<Pixels> {
    settle(cx, window);
    let labels = ws.read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(kind));
    let ix = labels
        .iter()
        .position(|l| l.trim_end_matches('/') == label)
        .unwrap_or_else(|| panic!("no row {label:?} in {labels:?}"));
    let ki = gitpoulpi_desktop::panels::refs::SectionKind::ALL
        .iter()
        .position(|k| *k == kind)
        .unwrap();
    centre(
        cx,
        window,
        &format!("ref-label-{}", (ki + 1) * 1_000_000 + ix),
    )
}

/// One thing painted in the last frame: where (logical pixels, cut to its clip), its colour, its draw
/// order and its place among the primitives of its kind (the drawing order inside one draw order).
#[derive(Debug, Clone, Copy)]
pub struct Painted {
    pub bounds: gpui_kit::Bounds<Pixels>,
    pub color: gpui_kit::Hsla,
    pub order: u32,
    pub index: usize,
}

fn logical(b: gpui_kit::Bounds<gpui_kit::ScaledPixels>, s: f32) -> gpui_kit::Bounds<Pixels> {
    gpui_kit::Bounds::new(
        Point::new(
            gpui_kit::px(b.origin.x.0 / s),
            gpui_kit::px(b.origin.y.0 / s),
        ),
        gpui_kit::size(
            gpui_kit::px(b.size.width.0 / s),
            gpui_kit::px(b.size.height.0 / s),
        ),
    )
}

/// The solid fills of the last frame (fully transparent ones left out), in drawing order.
pub fn fills(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Painted> {
    settle(cx, window);
    cx.update_window(window, |_, w, _| {
        let s = w.scale_factor();
        w.painted_quads()
            .into_iter()
            .enumerate()
            .filter_map(|(index, q)| {
                let color = q.background.as_solid().filter(|c| c.a > 0.05)?;
                let bounds = logical(q.bounds, s).intersect(&logical(q.content_mask.bounds, s));
                (bounds.size.width > gpui_kit::px(0.0) && bounds.size.height > gpui_kit::px(0.0))
                    .then_some(Painted {
                        bounds,
                        color,
                        order: q.order,
                        index,
                    })
            })
            .collect()
    })
    .unwrap()
}

/// The underlines of the last frame (text cannot be read back, an underlined link can).
pub fn underlines(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Painted> {
    cx.update_window(window, |_, w, _| {
        let s = w.scale_factor();
        w.painted_underlines()
            .into_iter()
            .enumerate()
            .map(|(index, u)| Painted {
                bounds: logical(u.bounds, s),
                color: u.color,
                order: u.order,
                index,
            })
            .collect()
    })
    .unwrap()
}

/// Whether `b` lies inside `outer` (a pixel of slack).
pub fn within(b: &gpui_kit::Bounds<Pixels>, outer: &gpui_kit::Bounds<Pixels>) -> bool {
    let one = gpui_kit::px(1.0);
    b.left() >= outer.left() - one
        && b.top() >= outer.top() - one
        && b.right() <= outer.right() + one
        && b.bottom() <= outer.bottom() + one
}

/// The popup drawn with `debug_selector` `sel` is opaque and on top: an opaque fill of its own covers its
/// rectangle, and nothing outside the popup is painted over it afterwards (a popup drawn in tree order lets
/// whatever comes later in the tree show through it).
pub fn assert_opaque_on_top(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let popup = bounds(cx, window, sel);
    let all = fills(cx, window);
    let area = |b: &gpui_kit::Bounds<Pixels>| (b.size.width * b.size.height.as_f32()).as_f32();
    // A rounded fill is painted as pieces: its body is the big one inside the rectangle.
    let ground = all
        .iter()
        .filter(|p| {
            p.color.a >= 0.99 && within(&p.bounds, &popup) && area(&p.bounds) >= 0.9 * area(&popup)
        })
        .max_by_key(|p| p.index)
        .copied()
        .unwrap_or_else(|| panic!("`{sel}` has no opaque fill of its own: {popup:?}"));
    let mut over: Vec<Painted> = all
        .iter()
        .filter(|p| {
            p.index > ground.index && !within(&p.bounds, &popup) && p.bounds.intersects(&popup)
        })
        .copied()
        .collect();
    // Another kind in the same draw order is drawn after the quads.
    over.extend(underlines(cx, window).into_iter().filter(|u| {
        u.color.a > 0.05
            && u.order >= ground.order
            && !within(&u.bounds, &popup)
            && u.bounds.intersects(&popup)
    }));
    assert!(
        over.is_empty(),
        "painted over `{sel}` {popup:?} after its fill {ground:?}: {over:?}"
    );
}
