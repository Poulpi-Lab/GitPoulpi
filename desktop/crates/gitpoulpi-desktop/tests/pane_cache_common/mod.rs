//! Helpers of the side panes' cache tests (`util::pane_cache`): a frame of the Log in which the side panes
//! may come from their cache, compared with a frame drawn with every cache bypassed.
#![allow(dead_code)]

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::util::render_count::{renders, Pane};
use gpui_kit::{
    point, AnyWindowHandle, AppContext as _, Entity, Modifiers, Pixels, Point, ScrollDelta,
    ScrollEvent, ScrollSource, TestAppContext, TouchPhase, VisualTestContext,
};

/// What the last frame painted that the test platform exposes: every quad (fills, borders, the hover,
/// selection, menu and drop highlights, the focus lines, the scrollbars, in their places, colours and
/// order) and every underline, but those inside `skip` (the Log's column, never cached: its scrollbar fades
/// with the clock between two frames). Glyphs are not exposed outside the toolkit's bench builds: a text
/// that changes without moving anything is not seen here.
pub fn scene(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    skip: gpui_kit::Bounds<Pixels>,
) -> Vec<String> {
    cx.update_window(window, |_, w, _| {
        let s = w.scale_factor();
        let inside = |b: &gpui_kit::Bounds<gpui_kit::ScaledPixels>| {
            let (x, y) = (b.origin.x.0 / s, b.origin.y.0 / s);
            let (r, bt) = (x + b.size.width.0 / s, y + b.size.height.0 / s);
            x >= skip.left().as_f32()
                && r <= skip.right().as_f32()
                && y >= skip.top().as_f32()
                && bt <= skip.bottom().as_f32()
        };
        let mut out: Vec<String> = w
            .painted_quads()
            .iter()
            .filter(|q| !inside(&q.bounds))
            .map(|p| format!("quad {p:?}"))
            .collect();
        out.extend(
            w.painted_underlines()
                .iter()
                .filter(|u| !inside(&u.bounds))
                .map(|p| format!("underline {p:?}")),
        );
        out
    })
    .unwrap()
}

/// The column between the side panes, top to bottom: the Log (never cached, its own frames may differ
/// between two draws on a loaded machine: a fading scrollbar, a chip laid out again). What is drawn
/// wholly inside it is not compared; a menu or anything else reaching out of a side pane still is.
fn centre(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
) -> gpui_kit::Bounds<Pixels> {
    let list = log_list(cx, ws);
    let mut v = VisualTestContext::from_window(window, cx);
    let left = v
        .debug_bounds("pane-refs")
        .map_or(list.left(), |b| b.right());
    let right = v
        .debug_bounds("pane-right")
        .map_or(list.right(), |b| b.left());
    let height = v.update(|w, _| w.bounds().size.height);
    gpui_kit::Bounds::from_corners(point(left, Pixels::ZERO), point(right, height))
}

pub fn log_list(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> gpui_kit::Bounds<Pixels> {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).list_bounds())
        .expect("the Log's rows drawn")
}

pub fn wheel(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>, notches: f32) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, -3.0 * notches)),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    v.run_until_parked();
}

/// Lets background work land (daemon answers, polls) so a frame of it does not fall inside a check.
pub fn quiet(cx: &mut TestAppContext) {
    for _ in 0..4 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        cx.run_until_parked();
    }
}

/// The Log's wheel, one notch at a time (down, up, ...; a Log too short to scroll is notified instead,
/// as an author's picture landing does), until a frame in which both side panes came from
/// their cache (at most 12 notches: a daemon answer or a poll landing in a frame draws them afresh); then
/// that frame against one with every cache bypassed. Returns whether the Refs and the right pane came
/// from their cache in the frame compared.
pub fn fresh(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    what: &str,
) -> (bool, bool) {
    quiet(cx);
    let at = log_list(cx, ws).center();
    let scrolls = ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) > 50;
    let mut cached = (false, false);
    for i in 0..12 {
        let before = (
            renders(Pane::Refs),
            renders(Pane::Right),
            renders(Pane::Log),
        );
        if scrolls {
            wheel(cx, window, at, if i % 2 == 0 { 1.0 } else { -1.0 });
        } else {
            ws.update(cx, |ws, cx| ws.log.update(cx, |_, cx| cx.notify()));
            cx.run_until_parked();
        }
        let after = (
            renders(Pane::Refs),
            renders(Pane::Right),
            renders(Pane::Log),
        );
        assert!(
            after.2 > before.2,
            "{what}: the wheel drew no frame of the Log"
        );
        cached = (after.0 == before.0, after.1 == before.1);
        if cached.0 && cached.1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        quiet(cx);
    }
    let list = centre(cx, window, ws);
    let shown = scene(cx, window, list);
    cx.update_window(window, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
    })
    .unwrap();
    let truth = scene(cx, window, list);
    if shown != truth {
        let missing: Vec<&String> = truth
            .iter()
            .filter(|p| !shown.contains(p))
            .take(6)
            .collect();
        let extra: Vec<&String> = shown
            .iter()
            .filter(|p| !truth.contains(p))
            .take(6)
            .collect();
        panic!(
            "{what}: the frame drawn with the panes' caches (Refs cached: {}, right cached: {}) differs \
             from a fresh one ({} vs {} primitives).\nmissing: {missing:#?}\nleft over: {extra:#?}",
            cached.0,
            cached.1,
            shown.len(),
            truth.len()
        );
    }
    cached
}

/// [`fresh`], and the Refs pane came from its cache (the check compared a cached pane).
pub fn fresh_cached(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    what: &str,
) {
    let (refs, right) = fresh(cx, window, ws, what);
    assert!(
        refs && right,
        "{what}: the panes were not drawn from their cache (Refs {refs}, right {right})"
    );
}
