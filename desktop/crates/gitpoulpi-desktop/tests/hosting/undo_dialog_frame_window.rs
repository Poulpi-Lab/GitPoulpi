//! The undo history dialog in the shared dialog frame (`movable.rs`), with real mouse events on the headless
//! window: its title bar moves it (the open hand, the closed hand while it moves), its four edges and four
//! corners resize it with their arrows, never under its minimum nor past the window, it stays whole inside
//! the window, its place and size are kept for the session, and the reset (the palette row, the arrange
//! mode's `0`, a double click on the title) brings it back to its own size, centred. Every measure lets the
//! dialog slide into place first.

use crate::activity_common::*;
use crate::gesture_common::{bounds, double_click_at, drag, drawn, hover_at, settle};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::panels::activity::safety_model::Tab;
use gitpoulpi_desktop::util::grab;
use gpui_kit::{
    px, size, AnyWindowHandle, AppContext as _, Bounds, CursorStyle, Entity, Pixels, Point,
    TestAppContext, VisualTestContext,
};

const ID: &str = "undo_history";
/// The frame's minimum: 60 x 16 terminal cells (8 x 18 px each at 100% zoom).
const MIN_W: f32 = 60.0 * 8.0;
const MIN_H: f32 = 16.0 * 18.0;

type Rect = Bounds<Pixels>;

/// Lets the dialog slide into place (the toolkit's dialog slides down as it opens).
fn arrive(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        settle(cx, window);
    }
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

/// The dialog's surface (the frame's place and size).
fn surface(cx: &mut TestAppContext, window: AnyWindowHandle) -> Rect {
    arrive(cx, window);
    bounds(cx, window, "dialog-0")
}

fn viewport(cx: &mut TestAppContext, window: AnyWindowHandle) -> (f32, f32) {
    cx.update_window(window, |_, w, _| {
        let s = w.viewport_size();
        (s.width.as_f32(), s.height.as_f32())
    })
    .unwrap()
}

/// A repository with `n` undo entries, its window at 1280x800 and the undo history open.
fn opened(
    cx: &mut TestAppContext,
    n: usize,
) -> (
    gitpoulpi_testkit::FixtureRepo,
    AnyWindowHandle,
    Entity<gitpoulpi_desktop::panels::activity::safety::SafetyView>,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    for i in 0..n {
        new_tag(cx, &ws, &repo, &format!("t{i:02}"));
    }
    wait_until(cx, "the entries", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend().with_link(|l| l.journal_state().undo_count) >= n
        })
    });
    resize(cx, window, 1280.0, 800.0);
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    wait_until(cx, "the rows", |cx| history_texts(cx, &view).len() >= n);
    arrive(cx, window);
    (repo, window, view)
}

fn grip(cx: &mut TestAppContext, window: AnyWindowHandle, which: &str) -> Point<Pixels> {
    bounds(cx, window, &format!("dialog-grip-{which}-{ID}")).center()
}

fn drag_by(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    from: Point<Pixels>,
    dx: f32,
    dy: f32,
) -> Rect {
    drag(
        cx,
        window,
        from,
        Point::new(from.x + px(dx), from.y + px(dy)),
    );
    surface(cx, window)
}

fn title_point(cx: &mut TestAppContext, window: AnyWindowHandle) -> Point<Pixels> {
    let bar = bounds(cx, window, &format!("dialog-bar-{ID}"));
    Point::new(bar.left() + px(160.0), bar.top() + px(12.0))
}

fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() <= px(2.0)
}

fn assert_inside(cx: &mut TestAppContext, window: AnyWindowHandle, s: Rect, what: &str) {
    let (vw, vh) = viewport(cx, window);
    assert!(
        s.left() >= px(-0.5)
            && s.top() >= px(-0.5)
            && s.right() <= px(vw + 0.5)
            && s.bottom() <= px(vh + 0.5),
        "{what}: the dialog stays whole inside the {vw}x{vh} window: {s:?}"
    );
}

/// The shape the window shows with the pointer on `at` (the markers of the frame's grips).
fn shape_at(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    at: Point<Pixels>,
) -> Option<CursorStyle> {
    hover_at(cx, window, at);
    settle(cx, window);
    cx.update_window(window, |_, w, cx| grab::under_pointer(w, cx))
        .unwrap()
}

#[gpui_kit::test]
fn dragging_the_title_moves_the_undo_history(cx: &mut TestAppContext) {
    let (_repo, window, _view) = opened(cx, 3);
    let start = surface(cx, window);
    let at = title_point(cx, window);
    assert_eq!(
        shape_at(cx, window, at),
        Some(grab::HOVER),
        "the title bar shows the open hand"
    );
    let moved = drag_by(cx, window, at, -150.0, -60.0);
    assert!(
        near(moved.left(), start.left() - px(150.0)) && near(moved.top(), start.top() - px(60.0)),
        "moved by the drag: {start:?} -> {moved:?}"
    );
    assert!(
        near(moved.size.width, start.size.width) && near(moved.size.height, start.size.height),
        "a move keeps the size: {start:?} -> {moved:?}"
    );
    // Its rows came along.
    let row = bounds(cx, window, "safety-row-0");
    assert!(
        row.top() >= moved.top() && row.bottom() <= moved.bottom(),
        "{row:?} in {moved:?}"
    );
}

#[gpui_kit::test]
fn every_edge_and_corner_resizes_it_with_its_arrow_within_its_limits(cx: &mut TestAppContext) {
    let (_repo, window, view) = opened(cx, 30);
    // Room around the dialog for every grip's pull.
    resize(cx, window, 1400.0, 1000.0);
    // Each grip: the arrow it shows and the edges it moves.
    let cases: [(&str, CursorStyle, f32, f32); 8] = [
        ("right", CursorStyle::ResizeColumn, 40.0, 0.0),
        ("left", CursorStyle::ResizeColumn, -40.0, 0.0),
        ("bottom", CursorStyle::ResizeRow, 0.0, 30.0),
        ("top", CursorStyle::ResizeRow, 0.0, -30.0),
        (
            "bottom-right",
            CursorStyle::ResizeUpLeftDownRight,
            30.0,
            20.0,
        ),
        ("top-left", CursorStyle::ResizeUpLeftDownRight, -30.0, -20.0),
        ("top-right", CursorStyle::ResizeUpRightDownLeft, 30.0, -20.0),
        (
            "bottom-left",
            CursorStyle::ResizeUpRightDownLeft,
            -30.0,
            20.0,
        ),
    ];
    for (which, arrow, dx, dy) in cases {
        let before = surface(cx, window);
        let at = grip(cx, window, which);
        assert_eq!(shape_at(cx, window, at), Some(arrow), "{which}: its arrow");
        let after = drag_by(cx, window, at, dx, dy);
        let (left, right) = (which.contains("left"), which.contains("right"));
        let (top, bottom) = (which.contains("top"), which.contains("bottom"));
        let want_l = before.left() + if left { px(dx) } else { px(0.0) };
        let want_r = before.right() + if right { px(dx) } else { px(0.0) };
        let want_t = before.top() + if top { px(dy) } else { px(0.0) };
        let want_b = before.bottom() + if bottom { px(dy) } else { px(0.0) };
        assert!(
            near(after.left(), want_l)
                && near(after.right(), want_r)
                && near(after.top(), want_t)
                && near(after.bottom(), want_b),
            "{which}: {before:?} -> {after:?}"
        );
        assert_inside(cx, window, after, which);
    }
    // The list follows the size and keeps scrolling: End still brings the oldest row into view.
    press(cx, window, "end");
    let s = surface(cx, window);
    let last = view.read_with(cx, |v, _| v.line_count()) - 1;
    let row = bounds(cx, window, &format!("safety-row-{last}"));
    assert!(
        row.top() >= s.top() && row.bottom() <= s.bottom(),
        "{row:?} in {s:?}"
    );
    // Squeezed as far as the pointer goes: never under its minimum.
    let corner = grip(cx, window, "bottom-right");
    let least = drag_by(cx, window, corner, -1200.0, -900.0);
    assert!(
        least.size.width >= px(MIN_W - 1.0) && least.size.height >= px(MIN_H - 1.0),
        "the minimum: {least:?}"
    );
    // Pulled as far as the pointer goes: never past the window.
    let corner = grip(cx, window, "top-left");
    drag_by(cx, window, corner, -2000.0, -2000.0);
    let corner = grip(cx, window, "bottom-right");
    let most = drag_by(cx, window, corner, 3000.0, 3000.0);
    // The largest a dialog may be: the window less the toolkit's edge margin (16 px) on each side.
    let (vw, vh) = viewport(cx, window);
    assert!(
        near(most.size.width, px(vw - 32.0)) && near(most.size.height, px(vh - 32.0)),
        "the maximum is the window less its margins: {most:?} in {vw}x{vh}"
    );
    assert_inside(cx, window, most, "the largest");
}

#[gpui_kit::test]
fn it_stays_whole_inside_the_window(cx: &mut TestAppContext) {
    let (_repo, window, _view) = opened(cx, 3);
    let (vw, vh) = viewport(cx, window);
    let at = title_point(cx, window);
    let s = drag_by(cx, window, at, 2000.0, 2000.0);
    assert_inside(cx, window, s, "pushed down and right");
    assert!(near(s.right(), px(vw)) && near(s.bottom(), px(vh)), "{s:?}");
    let at = title_point(cx, window);
    let s = drag_by(cx, window, at, -3000.0, -3000.0);
    assert_inside(cx, window, s, "pushed up and left");
    assert!(near(s.left(), px(0.0)) && near(s.top(), px(0.0)), "{s:?}");
    // A smaller window brings a dialog that was in its far corner back inside.
    let at = title_point(cx, window);
    drag_by(cx, window, at, 2000.0, 2000.0);
    resize(cx, window, 1000.0, 640.0);
    let s = surface(cx, window);
    assert_inside(cx, window, s, "after the window shrank");
}

#[gpui_kit::test]
fn its_place_and_size_are_kept_and_the_reset_brings_it_back(cx: &mut TestAppContext) {
    // The view is let go: a view still held is the open one, and the command would only bring it forward.
    let (_repo, window, _) = opened(cx, 3);
    let start = surface(cx, window);
    let at = title_point(cx, window);
    drag_by(cx, window, at, -120.0, -50.0);
    let corner = grip(cx, window, "bottom-right");
    let arranged = drag_by(cx, window, corner, 80.0, 60.0);
    // Closed and opened again: where and as big as it was left.
    press(cx, window, "escape");
    arrive(cx, window);
    assert!(!dialog_open(cx, window), "Escape closed it");
    drop(open_safety(cx, window, "global.undo_history", Tab::History));
    let again = surface(cx, window);
    assert!(
        near(again.left(), arranged.left())
            && near(again.top(), arranged.top())
            && near(again.size.width, arranged.size.width)
            && near(again.size.height, arranged.size.height),
        "kept for the session: {arranged:?} / {again:?}"
    );
    // The palette's reset row, with the keyboard only: Ctrl+P, its name, Enter.
    press(cx, window, "ctrl-p");
    arrive(cx, window);
    for key in [
        "r", "e", "s", "e", "t", "space", "p", "o", "s", "i", "t", "i", "o", "n",
    ] {
        press(cx, window, key);
    }
    press(cx, window, "enter");
    let back = surface(cx, window);
    let centred = |b: Rect| near(b.left(), start.left()) && near(b.top(), start.top());
    assert!(centred(back), "the palette row: {start:?} / {back:?}");
    assert!(near(back.size.width, start.size.width) && near(back.size.height, start.size.height));
    // The arrange mode's `0` (Ctrl+N m), keyboard only too.
    let at = title_point(cx, window);
    drag_by(cx, window, at, 90.0, 40.0);
    press(cx, window, "ctrl-n m");
    assert!(
        drawn(cx, window, "dialog-arrange-banner"),
        "the arrange mode is on"
    );
    press(cx, window, "0");
    press(cx, window, "enter");
    let back = surface(cx, window);
    assert!(
        centred(back),
        "the arrange mode's reset: {start:?} / {back:?}"
    );
    assert!(dialog_open(cx, window));
    // A double click on the title.
    let corner = grip(cx, window, "top-left");
    drag_by(cx, window, corner, -60.0, -40.0);
    let at = title_point(cx, window);
    drag_by(cx, window, at, 70.0, 30.0);
    let at = title_point(cx, window);
    double_click_at(cx, window, at);
    let back = surface(cx, window);
    assert!(
        centred(back)
            && near(back.size.width, start.size.width)
            && near(back.size.height, start.size.height),
        "the double click: {start:?} / {back:?}"
    );
}

/// The Reflog and Lost work views keep the whole window for their panes: no frame there, and a size given
/// to the history does not shrink them.
#[gpui_kit::test]
fn the_reflog_keeps_the_whole_window_after_the_history_was_resized(cx: &mut TestAppContext) {
    let (_repo, window, _view) = opened(cx, 2);
    let corner = grip(cx, window, "bottom-right");
    drag_by(cx, window, corner, -120.0, -60.0);
    press(cx, window, "2");
    let big = surface(cx, window);
    let (vw, _) = viewport(cx, window);
    assert!(
        big.size.width.as_f32() > vw - 80.0,
        "the Reflog takes the window: {big:?}"
    );
    assert!(
        !drawn(cx, window, &format!("dialog-grip-right-{ID}")),
        "no grips on the full-window views"
    );
    press(cx, window, "1");
    let s = surface(cx, window);
    assert!(
        s.size.width.as_f32() < vw - 200.0,
        "the history's own size again: {s:?}"
    );
}
