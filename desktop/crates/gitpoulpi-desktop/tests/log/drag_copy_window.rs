//! What follows the pointer while something is carried is the thing itself (`util::drag_copy`): an exact
//! copy of the element picked up, faded below full opacity, where the element was and moved by as much as
//! the pointer. Checked on what the window paints, with real pointer events: a Log ref pill, a Log column
//! header, a Refs sidebar row and a tab. The copy's fills are the element's own fills, at the copy's opacity.

use crate::gesture_common::{self, Painted};
use crate::log_audit_common;

use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_desktop::util::drag_copy::{OPACITY, SELECTOR};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, Bounds, Hsla, MouseButton, Pixels, Point, TestAppContext};
use log_audit_common::*;

/// Three commits: `v1` on the oldest, `side` on the next, the checked-out `main` on the newest: one pill
/// per row (rows 2, 1, 0).
/// The copy is faded, never opaque.
const _: () = assert!(OPACITY < 1.0 && OPACITY >= 0.6);

fn three_refs() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .commit_file("c.txt", "c\n", "add c")
        .unwrap()
        .build();
    repo.git(&["tag", "v1", "HEAD~2"]);
    repo.git(&["branch", "side", "HEAD~1"]);
    repo
}

fn open_wide(cx: &mut TestAppContext) -> Win {
    let win = open_drawn(cx, three_refs(), 3);
    win.v
        .simulate_resize(gpui_kit::size(px(1600.0), px(1000.0)));
    let mut win = win;
    redraw(cx, &mut win);
    win
}

/// How far the pointer carries the element, in six steps.
const DX: f32 = 72.0;
const DY: f32 = 48.0;
/// How far the copy moves: the toolkit takes the drag up at the first step, the copy keeping the spot of
/// the element under the pointer there, and follows the pointer from it.
const MX: f32 = DX * 5.0 / 6.0;
const MY: f32 = DY * 5.0 / 6.0;

/// Presses on `from` and carries it by (`DX`, `DY`) in steps, the button still down.
fn carry(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>) {
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, win);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        win.v.simulate_mouse_move(
            point(from.x + px(DX * t), from.y + px(DY * t)),
            Some(MouseButton::Left),
            NO_MODS,
        );
        redraw(cx, win);
    }
}

fn shifted(b: Bounds<Pixels>, dx: f32, dy: f32) -> Bounds<Pixels> {
    Bounds::new(point(b.origin.x + px(dx), b.origin.y + px(dy)), b.size)
}

fn close(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    let near = |x: Pixels, y: Pixels| (x - y).abs() <= px(1.0);
    near(a.origin.x, b.origin.x)
        && near(a.origin.y, b.origin.y)
        && near(a.size.width, b.size.width)
        && near(a.size.height, b.size.height)
}

fn same_rgb(a: Hsla, b: Hsla) -> bool {
    (a.h - b.h).abs() < 0.01 && (a.s - b.s).abs() < 0.01 && (a.l - b.l).abs() < 0.01
}

/// The element's own opaque fills inside `src` at rest.
fn fills_in(cx: &mut TestAppContext, win: &Win, src: Bounds<Pixels>) -> Vec<Painted> {
    gesture_common::fills(cx, win.window)
        .into_iter()
        .filter(|p| gesture_common::within(&p.bounds, &src) && p.color.a > 0.95)
        .collect()
}

/// The copy is drawn at `src` moved with the pointer, as big as `src`, and each of `own` (the element's fills
/// at rest) is painted again there in the same colour, faded to the copy's opacity (below 1).
fn assert_faded_copy(
    cx: &mut TestAppContext,
    win: &mut Win,
    what: &str,
    src: Bounds<Pixels>,
    own: &[Painted],
) {
    let copy = bounds(win, SELECTOR);
    assert!(
        close(copy, shifted(src, MX, MY)),
        "{what}: the copy is the element's size, moved with the pointer: {copy:?} vs {src:?}"
    );
    assert!(
        !own.is_empty(),
        "{what}: the element paints fills of its own"
    );
    let now = gesture_common::fills(cx, win.window);
    for fill in own {
        let at = shifted(fill.bounds, MX, MY);
        let found = now.iter().find(|p| {
            close(p.bounds, at)
                && same_rgb(p.color, fill.color)
                && (p.color.a - fill.color.a * OPACITY).abs() < 0.02
        });
        assert!(
            found.is_some(),
            "{what}: {:?} at {at:?} painted again in the copy at {OPACITY} opacity; drawn: {:?}",
            fill.color,
            now.iter()
                .filter(|p| gesture_common::within(&p.bounds, &copy))
                .map(|p| (p.bounds, p.color))
                .collect::<Vec<_>>()
        );
    }
}

fn release(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>) {
    press_key(cx, win, "escape");
    win.v.simulate_mouse_up(
        point(from.x + px(DX), from.y + px(DY)),
        MouseButton::Left,
        NO_MODS,
    );
    redraw(cx, win);
    press_key(cx, win, "escape");
}

#[gpui_kit::test]
fn a_carried_ref_pill_is_its_own_faded_copy(cx: &mut TestAppContext) {
    let mut win = open_wide(cx);
    let src = bounds(&mut win, "log-pill-1");
    let own = fills_in(cx, &win, src);
    assert!(!on_screen(&mut win, SELECTOR), "nothing carried, no copy");
    let from = src.center();
    carry(cx, &mut win, from);
    assert!(cx.update(|cx| cx.has_active_drag()), "the pill is carried");
    assert_faded_copy(cx, &mut win, "ref pill", src, &own);
    release(cx, &mut win, from);
    assert!(!on_screen(&mut win, SELECTOR), "let go: the copy is gone");
}

#[gpui_kit::test]
fn a_carried_column_header_is_its_own_faded_copy(cx: &mut TestAppContext) {
    let mut win = open_wide(cx);
    // `Shift+C` picks the first column (Ref): its header wears the accent underline, a fill of its own.
    press_key(cx, &mut win, "shift-c");
    let src = bounds(&mut win, "log-head-0");
    let accent = gesture_common::window_skin(cx).accent;
    let own: Vec<Painted> = gesture_common::fills(cx, win.window)
        .into_iter()
        .filter(|p| {
            gesture_common::within(&p.bounds, &src)
                && same_rgb(p.color, accent)
                && p.bounds.size.height <= px(3.0)
        })
        .collect();
    let from = src.center();
    carry(cx, &mut win, from);
    // A header is carried by hand along the row: the copy moves with the pointer sideways only.
    let copy = bounds(&mut win, SELECTOR);
    assert!(
        close(copy, shifted(src, DX, 0.0)),
        "the copy is the header cell's size, moved with the pointer: {copy:?} vs {src:?}"
    );
    assert!(!own.is_empty(), "the picked header is underlined");
    let lines = gesture_common::fills(cx, win.window);
    for line in &own {
        let at = shifted(line.bounds, DX, 0.0);
        assert!(
            lines.iter().any(|p| close(p.bounds, at)
                && same_rgb(p.color, line.color)
                && (p.color.a - line.color.a * OPACITY).abs() < 0.02),
            "the underline is painted again in the copy at {OPACITY} opacity"
        );
    }
    press_key(cx, &mut win, "escape");
    win.v
        .simulate_mouse_up(point(from.x + px(DX), from.y), MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    assert!(!on_screen(&mut win, SELECTOR));
}

#[gpui_kit::test]
fn a_carried_refs_row_is_its_own_faded_copy(cx: &mut TestAppContext) {
    let mut win = open_wide(cx);
    let row = {
        let labels = win
            .ws
            .read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(SectionKind::Local));
        let ix = labels.iter().position(|l| l == "side").expect("a side row");
        let ki = SectionKind::ALL
            .iter()
            .position(|k| *k == SectionKind::Local)
            .unwrap();
        format!("ref-row-{}", (ki + 1) * 1_000_000 + ix)
    };
    // Selected (a click): the row wears the selection's fill; the pointer then leaves it.
    let at = bounds(&mut win, &row).center();
    click_at(cx, &mut win, at, NO_MODS);
    let away = bounds(&mut win, "log-row-0").center();
    win.v.simulate_mouse_move(away, None, NO_MODS);
    redraw(cx, &mut win);
    let src = bounds(&mut win, &row);
    let own = fills_in(cx, &win, src);
    carry(cx, &mut win, src.center());
    assert!(cx.update(|cx| cx.has_active_drag()), "the row is carried");
    assert_faded_copy(cx, &mut win, "Refs row", src, &own);
    release(cx, &mut win, src.center());
}

#[gpui_kit::test]
fn a_carried_tab_is_its_own_faded_copy(cx: &mut TestAppContext) {
    let mut win = open_wide(cx);
    let src = bounds(&mut win, "tab-0");
    let own = fills_in(cx, &win, src);
    carry(cx, &mut win, src.center());
    assert!(cx.update(|cx| cx.has_active_drag()), "the tab is carried");
    assert_faded_copy(cx, &mut win, "tab", src, &own);
    release(cx, &mut win, src.center());
}
