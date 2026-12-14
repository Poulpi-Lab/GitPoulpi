//! The line between two sections of the Refs pane, hovered with a real pointer, looks like every other
//! splitter of the desktop: the hairline above the next section's header lights in the accent, as thick as
//! the panes' divider when it is lit, and nothing else does; the resize arrows show on a band centred on that
//! line, and a drag still moves it. Checked for every boundary, at the zooms 100 to 175 % and at the
//! display scales 100 to 175 % (where the toolkit snaps every box edge to a device pixel), on a repository
//! whose LOCAL section is wider than the pane (it scrolls sideways).
//!
//! The thick rounded blue bar the owner saw a row or more above the line was the section's sideways
//! scrollbar: its track lies along the bottom of the list's whole rows (over the blank remainder of the
//! section), the pointer crosses it on its way down to the line, and in the hover mode its thumb showed
//! there, lit in the accent under the pointer and kept a while after.

use crate::gesture_common::{fills, window_skin, Painted};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::util::splitter::{self, Line};
use gpui_kit::AppContext as _;
use gpui_kit::{
    point, px, size, AnyWindowHandle, Bounds, Hsla, Modifiers, MouseButton, Pixels, Point,
    TestAppContext, VisualTestContext,
};

/// (display scale, zoom percent): the display scales at 100 % zoom, then the zooms at scale 1.
const CASES: [(f32, u32); 7] = [
    (1.0, 100),
    (1.25, 100),
    (1.5, 100),
    (1.75, 100),
    (1.0, 125),
    (1.0, 150),
    (1.0, 175),
];

/// Branches, tags, a stash, and a branch name wider than the pane (LOCAL scrolls sideways).
fn crowded() -> gitpoulpi_testkit::FixtureRepo {
    let repo = repo();
    for i in 0..8 {
        repo.git(&["branch", &format!("b{i}")]);
        repo.git(&["tag", &format!("t{i}")]);
    }
    repo.git(&[
        "branch",
        "a-branch-name-much-wider-than-the-refs-pane-so-the-section-scrolls-sideways",
    ]);
    dirty(&repo);
    repo.git(&["stash"]);
    repo
}

fn settings() -> std::path::PathBuf {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nfetch_on_tab_open = false\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    path
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn find(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Option<Bounds<Pixels>> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn get(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Bounds<Pixels> {
    find(cx, window, id).unwrap_or_else(|| panic!("`{id}` was not drawn"))
}

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
    draw(cx, window);
}

/// `y` (logical) in device pixels at the scale `s`.
fn dev(y: Pixels, s: f32) -> f32 {
    f32::from(y) * s
}

fn same_color(a: Hsla, b: Hsla) -> bool {
    (a.h - b.h).abs() < 0.01
        && (a.s - b.s).abs() < 0.01
        && (a.l - b.l).abs() < 0.01
        && (a.a - b.a).abs() < 0.01
}

/// The window at display scale `s` and zoom `zoom`, drawn.
fn at(cx: &mut TestAppContext, window: AnyWindowHandle, s: f32, zoom: u32) {
    cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::set_setting(
            cx,
            "desktop.ui.zoom_percent",
            &zoom.to_string(),
        )
    })
    .unwrap();
    cx.simulate_window_scale_factor_change(window, s);
    draw(cx, window);
    let now = cx
        .update_window(window, |_, w, _| w.scale_factor())
        .unwrap();
    assert_eq!(now, s, "the window is at {s}");
}

/// The boundaries between sections that a drag can move (`sec-split-{i}`), top to bottom.
fn boundaries(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<usize> {
    (0..12)
        .filter(|i| find(cx, window, &format!("sec-split-{i}")).is_some())
        .collect()
}

/// A point on the Log, away from every splitter.
fn away(cx: &mut TestAppContext, window: AnyWindowHandle) -> Point<Pixels> {
    get(cx, window, "pane-centre").center()
}

/// The rounded quads painted in the last frame (a scrollbar thumb, a pill), in logical pixels.
fn rounded(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(Bounds<Pixels>, Hsla)> {
    cx.update_window(window, |_, w, _| {
        let s = w.scale_factor();
        w.painted_quads()
            .into_iter()
            .filter_map(|q| {
                let color = q.background.as_solid().filter(|c| c.a > 0.05)?;
                let r = &q.corner_radii;
                let radius = r
                    .top_left
                    .0
                    .max(r.top_right.0)
                    .max(r.bottom_left.0)
                    .max(r.bottom_right.0);
                if radius / s < 1.0 {
                    return None;
                }
                let b = q.bounds.intersect(&q.content_mask.bounds);
                let b = Bounds::new(
                    point(px(b.origin.x.0 / s), px(b.origin.y.0 / s)),
                    size(px(b.size.width.0 / s), px(b.size.height.0 / s)),
                );
                (b.size.width > px(0.0) && b.size.height > px(0.0)).then_some((b, color))
            })
            .collect()
    })
    .unwrap()
}

/// The accent fills across the Refs pane (wider than half of it) between `top` and `bottom`.
fn lit_across(
    all: &[Painted],
    pane: Bounds<Pixels>,
    accent: Hsla,
    top: Pixels,
    bottom: Pixels,
) -> Vec<Bounds<Pixels>> {
    all.iter()
        .filter(|f| same_color(f.color, accent))
        .filter(|f| f.bounds.left() < pane.right() && f.bounds.right() > pane.left())
        .filter(|f| f.bounds.bottom() > top && f.bounds.top() < bottom)
        .map(|f| f.bounds)
        .collect()
}

/// How thick the panes' divider is lit under the pointer, in device pixels: the divider right of the Refs
/// pane, hovered.
fn pane_divider_lit(cx: &mut TestAppContext, window: AnyWindowHandle, s: f32) -> f32 {
    let pane = get(cx, window, "pane-refs");
    for dx in [0.5f32, 1.5, 2.5, -0.5, 3.5] {
        hover(cx, window, point(pane.right() + px(dx), pane.center().y));
        if let Some(lit) = find(cx, window, "pane-divider-lit") {
            return dev(lit.size.width, s);
        }
    }
    panic!("the divider right of the Refs pane lights under the pointer");
}

/// Press on `from`, move `dy` down in steps with the button held, release.
fn drag(cx: &mut TestAppContext, window: AnyWindowHandle, from: Point<Pixels>, dy: f32) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(from, None, m);
    v.simulate_mouse_down(from, MouseButton::Left, m);
    for i in 1..=4 {
        let p = point(from.x, from.y + px(dy * i as f32 / 4.0));
        v.simulate_mouse_move(p, MouseButton::Left, m);
    }
    v.simulate_mouse_up(point(from.x, from.y + px(dy)), MouseButton::Left, m);
    v.run_until_parked();
    draw(cx, window);
}

/// The pointer comes down a section's rows, crosses the bottom of its list and rests on the line under it:
/// the resize arrows show, the band is centred on the hairline above the next section's header, and the
/// only pixels lit are that hairline's, in the accent and as thick as the lit pane divider, within a device
/// pixel of where the hairline is drawn at rest.
///
/// Falsified: the line as it was (one box centred in the band, 1 px thick, 2 px in its hover style) is red
/// at "as thick as the pane divider lit" (1 vs 2 device px at 100 %; at 150 % it was 1 vs 3); the lit line
/// moved 3 px up is red at "on the hairline"; the hairline moved 3 px down in its band is red at "centred on
/// the hairline".
#[gpui_kit::test]
fn the_lit_line_between_two_sections_is_the_hairline_at_every_zoom_and_scale(
    cx: &mut TestAppContext,
) {
    let repo = crowded();
    let (window, _ws) = open_in(cx, &repo, &settings());
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    let accent = window_skin(cx).accent;
    for (s, zoom) in CASES {
        at(cx, window, s, zoom);
        let case = format!("scale {s}, zoom {zoom}");
        let divider = pane_divider_lit(cx, window, s);
        let lines = boundaries(cx, window);
        assert!(lines.len() >= 2, "{case}: movable lines: {lines:?}");
        for i in lines {
            let at = format!("{case}, line {i}");
            let start = away(cx, window);
            hover(cx, window, start);
            let pane = get(cx, window, "pane-refs");
            let rest = get(cx, window, &format!("sec-split-{i}-line"));
            let band = get(cx, window, &format!("sec-split-{i}"));
            let next = get(cx, window, &format!("sec-head-{}", i + 1));
            assert!(
                rest.bottom() <= next.top() && next.top() - rest.bottom() <= band.size.height,
                "{at}: the hairline lies right above the next header: {rest:?} {next:?}"
            );
            assert!(
                (dev(band.center().y, s) - dev(rest.center().y, s)).abs() <= 1.0,
                "{at}: the band is centred on the hairline: {band:?} {rest:?}"
            );
            // Down the rows, across the list's bottom, onto the line.
            if let Some(list) = find(cx, window, &format!("sec-list-{i}")) {
                let x = list.left() + px(30.0);
                for y in [list.bottom() - px(30.0), list.bottom() - px(3.0)] {
                    hover(cx, window, point(x, y));
                }
            }
            let on = point(pane.left() + px(30.0), band.center().y);
            hover(cx, window, on);
            assert_eq!(
                cx.update_window(window, |_, w, _| splitter::hovered(w))
                    .unwrap(),
                Some(Line::Horizontal),
                "{at}: the resize arrows show on the line"
            );
            let all = fills(cx, window);
            let box_top = get(cx, window, &format!("sec-box-{i}")).top();
            let lit = lit_across(&all, pane, accent, box_top, next.bottom());
            assert_eq!(lit.len(), 1, "{at}: one lit line: {lit:?}");
            let line = lit[0];
            assert!(
                line.size.width >= pane.size.width - px(16.0),
                "{at}: the lit line spans the pane: {line:?} in {pane:?}"
            );
            let (top, bottom) = (dev(line.top(), s), dev(line.bottom(), s));
            let (rt, rb) = (dev(rest.top(), s), dev(rest.bottom(), s));
            assert!(
                top >= rt - 1.0 - 0.02 && bottom <= rb + 1.0 + 0.02 && top <= rb && bottom >= rt,
                "{at}: the lit line [{top}, {bottom}) is on the hairline [{rt}, {rb}) within a device pixel"
            );
            assert!(
                ((bottom - top) - divider).abs() <= 0.5,
                "{at}: the lit line is as thick as the pane divider lit: {} vs {divider} device px",
                bottom - top
            );
        }
    }
}

/// On the way to a line and on it, no rounded bar shows anywhere between the last rows of the section above
/// and the line: the section's sideways scrollbar shows only while the list scrolls sideways.
///
/// Falsified: the sideways scrollbar back in the theme's mode (hover, `rows.rs`) draws its rounded thumb over
/// LOCAL's bottom strip, above the line, as soon as the pointer crosses it (red).
#[gpui_kit::test]
fn no_rounded_bar_shows_on_the_way_to_a_line_between_sections(cx: &mut TestAppContext) {
    let repo = crowded();
    let (window, _ws) = open_in(cx, &repo, &settings());
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    for (s, zoom) in CASES {
        at(cx, window, s, zoom);
        let case = format!("scale {s}, zoom {zoom}");
        for i in boundaries(cx, window) {
            let at = format!("{case}, line {i}");
            let start = away(cx, window);
            hover(cx, window, start);
            let pane = get(cx, window, "pane-refs");
            let band = get(cx, window, &format!("sec-split-{i}"));
            let Some(list) = find(cx, window, &format!("sec-list-{i}")) else {
                continue;
            };
            let x = list.left() + px(30.0);
            let watch = Bounds::from_corners(
                point(pane.left(), list.bottom() - px(20.0)),
                point(pane.right(), band.bottom()),
            );
            for (step, p) in [
                point(x, list.bottom() - px(30.0)),
                point(x, list.bottom() - px(3.0)),
                point(x, band.center().y),
            ]
            .into_iter()
            .enumerate()
            {
                hover(cx, window, p);
                let bars: Vec<_> = rounded(cx, window)
                    .into_iter()
                    .filter(|(b, _)| b.intersects(&watch) && b.size.width >= px(20.0))
                    .collect();
                assert!(
                    bars.is_empty(),
                    "{at}, step {step}: no rounded bar near the line: {bars:?}"
                );
            }
        }
    }
}

/// A real drag on a line still moves it, at every zoom and scale: up, LOCAL shrinks by the drag (at 175 %
/// the sections under it are at their least, so down they could not give it all). Within 3 px: the flex
/// shares the pane by the sizes' proportions, a pixel or two off the drag at the larger zooms.
///
/// Falsified: the band's press not starting the drag (`section_splitter`) leaves the heights unchanged (red).
#[gpui_kit::test]
fn a_drag_on_the_line_still_resizes_at_every_zoom_and_scale(cx: &mut TestAppContext) {
    let repo = crowded();
    let (window, _ws) = open_in(cx, &repo, &settings());
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    for (s, zoom) in CASES {
        at(cx, window, s, zoom);
        let case = format!("scale {s}, zoom {zoom}");
        let before = get(cx, window, "sec-box-0").size.height;
        let band = get(cx, window, "sec-split-0");
        drag(cx, window, band.center(), -24.0);
        let after = get(cx, window, "sec-box-0").size.height;
        assert!(
            (f32::from(before - after) - 24.0).abs() <= 3.0,
            "{case}: LOCAL shrank by the drag: {before:?} -> {after:?}"
        );
        let band = get(cx, window, "sec-split-0");
        drag(cx, window, band.center(), 24.0);
    }
}
