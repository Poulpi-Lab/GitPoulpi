//! Real pointer gestures for the window tests of the working-changes area: where a thing was drawn is
//! read back from the `debug_selector` bounds, and the events go through the window like a mouse's.
#![allow(dead_code)]

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext,
};

/// A window width, at least `min`, that leaves the title bar room for `repo`'s whole path beside every
/// control with its words. The title shows the fixture's full path, as long as the temp folder (`TMPDIR`)
/// makes it: a long one pushes "Open in" off the row and takes Palette's and Global search's words (the
/// intended narrow-window steps), so a test about the wide bar must not depend on it. About 800 px go to
/// the bar's other items and 12 px per character is more than any path character takes.
pub fn wide_for(repo: &std::path::Path, min: f32) -> f32 {
    min.max(800.0 + 12.0 * repo.to_string_lossy().chars().count() as f32)
}

/// Widens `window` to [`wide_for`] `repo` when it is narrower (its height kept), and lets it settle.
pub fn widen_for(cx: &mut TestAppContext, window: AnyWindowHandle, repo: &std::path::Path) {
    let size = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    let width = wide_for(repo, size.width.as_f32());
    if width > size.width.as_f32() {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(width), size.height));
        v.run_until_parked();
    }
    settle(cx, window);
}

/// Lets the clock run until a dialog's opening (or closing) transition is over. The test clock only moves
/// when a test moves it, so a dialog opened in a test stays where the toolkit's opening slide starts it: a
/// test that moves a dialog the user would see still first lets it arrive (a dialog the frame keeps a place
/// for fades in at that place, `movable::attach`).
pub fn let_transition_end(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..40 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        cx.run_until_parked();
    }
}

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

/// Form field `ix` has its label left of it, on the same line (the terminal UI's label column), or above
/// it when `beside` is false.
pub fn assert_label_beside(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ix: usize,
    beside: bool,
) {
    let label = bounds(cx, window, &format!("form-label-{ix}"));
    let field = bounds(cx, window, &format!("form-field-{ix}"));
    let same_line = label.center().y > field.origin.y && label.center().y < field.bottom();
    let left = label.right() <= field.origin.x;
    if beside {
        assert!(
            same_line && left,
            "field {ix}: the label is left of the field: {label:?} {field:?}"
        );
    } else {
        assert!(
            label.bottom() <= field.origin.y,
            "field {ix}: the label is above the field: {label:?} {field:?}"
        );
    }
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

/// The vertical scrollbar thumb `fills` hold at the right edge of `area`: a narrow fill in its last
/// 16 pixels, shorter than the area (so not a row or the ground), in none of the colours of `not`.
pub fn scroll_thumb(
    fills: &[Painted],
    area: gpui_kit::Bounds<Pixels>,
    not: &[gpui_kit::Hsla],
) -> Option<gpui_kit::Bounds<Pixels>> {
    let px = gpui_kit::px;
    let lane = gpui_kit::Bounds::new(
        Point::new(area.right() - px(16.0), area.top()),
        gpui_kit::size(px(16.0), area.size.height),
    );
    fills
        .iter()
        .rev()
        .find(|f| {
            !not.contains(&f.color)
                && lane.contains(&f.bounds.center())
                && f.bounds.size.width <= px(16.0)
                && f.bounds.size.height > px(8.0)
                && f.bounds.size.height < area.size.height - px(4.0)
        })
        .map(|f| f.bounds)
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

/// The border lines of the last frame (fully transparent ones left out): one rect per painted edge of a
/// bordered quad (its top edge is `bounds.top()` down by the top width, and so on), cut to its clip.
pub fn border_lines(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Painted> {
    settle(cx, window);
    cx.update_window(window, |_, w, _| {
        let s = w.scale_factor();
        let mut out = Vec::new();
        for (index, q) in w.painted_quads().into_iter().enumerate() {
            if q.border_color.a <= 0.05 {
                continue;
            }
            let b = logical(q.bounds, s);
            let clip = logical(q.content_mask.bounds, s);
            let e = &q.border_widths;
            let (t, r, bo, l) = (e.top.0 / s, e.right.0 / s, e.bottom.0 / s, e.left.0 / s);
            let px = gpui_kit::px;
            let edges = [
                (
                    t,
                    gpui_kit::Bounds::new(b.origin, gpui_kit::size(b.size.width, px(t))),
                ),
                (
                    bo,
                    gpui_kit::Bounds::new(
                        Point::new(b.left(), b.bottom() - px(bo)),
                        gpui_kit::size(b.size.width, px(bo)),
                    ),
                ),
                (
                    l,
                    gpui_kit::Bounds::new(b.origin, gpui_kit::size(px(l), b.size.height)),
                ),
                (
                    r,
                    gpui_kit::Bounds::new(
                        Point::new(b.right() - px(r), b.top()),
                        gpui_kit::size(px(r), b.size.height),
                    ),
                ),
            ];
            for (width, rect) in edges {
                let rect = rect.intersect(&clip);
                if width > 0.0 && rect.size.width > px(0.0) && rect.size.height > px(0.0) {
                    out.push(Painted {
                        bounds: rect,
                        color: q.border_color,
                        order: q.order,
                        index,
                    });
                }
            }
        }
        out
    })
    .unwrap()
}

/// A box titled on its border, as the terminal UI draws one: no border line passes under the title
/// `title_sel`, and the line of the top edge runs on both sides of it, up to it. Only what is painted
/// after the last opaque fill under the whole title counts (the ground the box stands on: a pane, a
/// dialog), so the panes behind a dialog are left out.
pub fn assert_title_notched(cx: &mut TestAppContext, window: AnyWindowHandle, title_sel: &str) {
    let title = bounds(cx, window, title_sel);
    let ground = fills(cx, window)
        .into_iter()
        .filter(|p| p.color.a > 0.99 && within(&title, &p.bounds))
        .map(|p| p.index)
        .max()
        .unwrap_or(0);
    let lines: Vec<Painted> = border_lines(cx, window)
        .into_iter()
        .filter(|p| p.index > ground)
        .collect();
    let half = gpui_kit::px(0.5);
    let inner = gpui_kit::Bounds::new(
        Point::new(title.left() + half, title.top() + half),
        gpui_kit::size(
            title.size.width - half * 2.0,
            title.size.height - half * 2.0,
        ),
    );
    let under: Vec<_> = lines
        .iter()
        .filter(|p| p.bounds.intersects(&inner))
        .collect();
    assert!(
        under.is_empty(),
        "a border line under the title `{title_sel}` {title:?}: {under:?}"
    );
    // The top line, on the title's middle row, on either side.
    let mid = title.center().y;
    let near = gpui_kit::px(2.0);
    let on_row = |p: &&Painted| p.bounds.top() <= mid + near && p.bounds.bottom() >= mid - near;
    let left = lines.iter().filter(on_row).any(|p| {
        p.bounds.right() <= title.left() + half && p.bounds.right() >= title.left() - near
    });
    let right = lines.iter().filter(on_row).any(|p| {
        p.bounds.left() >= title.right() - half && p.bounds.left() <= title.right() + near
    });
    let near_title: Vec<_> = lines
        .iter()
        .filter(|p| (p.bounds.top() - mid).abs() < gpui_kit::px(12.0))
        .collect();
    assert!(
        left,
        "the top line runs up to the left of `{title_sel}` {title:?}: {near_title:?}"
    );
    assert!(
        right,
        "the top line runs on from the right of `{title_sel}` {title:?}: {near_title:?}"
    );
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

/// Whether the element drawn under `sel` (through `gitpoulpi_desktop::weight::set`) was bold in the
/// last frame. The test text system sets every weight at the same advance, so the width cannot tell.
pub fn is_bold(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> bool {
    gitpoulpi_desktop::weight::forget();
    settle(cx, window);
    gitpoulpi_desktop::weight::drawn_bold(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn through weight::set"))
}

/// The colour the last frame gave the text noted under `sel` (`gitpoulpi_desktop::weight::note_color`).
pub fn text_color_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
) -> gpui_kit::Hsla {
    gitpoulpi_desktop::weight::forget();
    settle(cx, window);
    gitpoulpi_desktop::weight::drawn_color(sel).unwrap_or_else(|| panic!("`{sel}` noted no colour"))
}

/// The theme's colours as the window has them.
pub fn window_skin(cx: &mut TestAppContext) -> gitpoulpi_desktop::theme::Skin {
    cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().clone())
}

/// The wheel exactly as Windows delivers it (`gpui-pre-windows`), with no pointer move: a tilt wheel or a
/// touchpad's sideways swipe right (`WM_MOUSEHWHEEL` +120) is `Lines { x: -3 }`; Shift + the wheel down
/// (`WM_MOUSEWHEEL` -120 with Shift) is the same `Lines { x: -3 }` with Shift set. `notches` > 0 goes right.
pub fn windows_side_wheel(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    at: Point<Pixels>,
    notches: f32,
    shift: bool,
) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: gpui_kit::ScrollDelta::Lines(gpui_kit::point(-3.0 * notches, 0.0)),
        modifiers: Modifiers {
            shift,
            ..Default::default()
        },
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    v.run_until_parked();
    settle(cx, window);
}

/// Moves the pointer to `at` (and nothing else).
pub fn hover_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
}

/// Rests the pointer on the centre of `sel` until its tooltip is asked for, and returns the tooltip's text
/// (`None`: no tooltip was asked for).
pub fn rest_tooltip(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Option<String> {
    use gitpoulpi_desktop::panels::log::tips;
    let at = bounds(cx, window, sel).center();
    tips::forget_last();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    for _ in 0..3 {
        v.executor()
            .advance_clock(std::time::Duration::from_millis(900));
        v.run_until_parked();
    }
    tips::last_shown()
}
