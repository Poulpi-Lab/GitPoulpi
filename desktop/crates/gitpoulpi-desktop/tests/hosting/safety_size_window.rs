//! The undo history dialog fits its journal rows: a readable width, as tall as its rows (up to a ceiling,
//! then the list scrolls), centred, on a 1280x800 window and on a large screen. The Reflog and Lost work
//! views keep the whole window for their commit and diff panes.

use crate::activity_common::*;
use crate::gesture_common::{bounds, settle};
use crate::refs_ops_common::*;

use gitpoulpi_core::domain::Direction;
use gitpoulpi_desktop::panels::activity::safety_model::Tab;
use gpui_kit::{
    px, size, AnyWindowHandle, AppContext as _, Bounds, Pixels, TestAppContext, VisualTestContext,
};

/// The widest the history dialog may be at 100% zoom.
const MAX_W: f32 = 900.0;
/// The tallest the history dialog may be at 100% zoom.
const MAX_H: f32 = 760.0;
/// Its default width at 100% zoom (760 px was a little narrow, the whole window too wide).
const DEFAULT_W: f32 = 880.0;
/// The dialog's 1 px border on each side, around the panel.
const BORDERS: f32 = 2.0;
/// Its default height for a short history at 100% zoom: the rest of the dialog and room for nine rows.
const DEFAULT_SHORT_H: f32 = 240.0 + 9.0 * 24.0;
/// Its default ceiling at 100% zoom, where a long history stops and its list scrolls.
const DEFAULT_MAX_H: f32 = 736.0;

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn viewport(cx: &mut TestAppContext, window: AnyWindowHandle) -> (f32, f32) {
    cx.update_window(window, |_, w, _| {
        let s = w.viewport_size();
        (s.width.as_f32(), s.height.as_f32())
    })
    .unwrap()
}

/// The panel's bounds, checked against the limits and centred in the window.
fn checked_panel(cx: &mut TestAppContext, window: AnyWindowHandle, what: &str) -> Bounds<Pixels> {
    // The dialog slides down into its place as it opens: let it arrive.
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        settle(cx, window);
    }
    let panel = bounds(cx, window, "safety-panel");
    let (vw, vh) = viewport(cx, window);
    let (w, h) = (panel.size.width.as_f32(), panel.size.height.as_f32());
    assert!(
        (480.0..=MAX_W).contains(&w) && w <= vw - 16.0,
        "{what}: width {w} in a {vw}x{vh} window"
    );
    assert!(
        h <= MAX_H && h <= vh - 48.0,
        "{what}: height {h} in a {vw}x{vh} window"
    );
    let (left, right) = (panel.left().as_f32(), vw - panel.right().as_f32());
    let (top, bottom) = (panel.top().as_f32(), vh - panel.bottom().as_f32());
    assert!(
        (left - right).abs() < 4.0,
        "{what}: centred {left} / {right}"
    );
    assert!(
        (top - bottom).abs() < 4.0,
        "{what}: centred {top} / {bottom}"
    );
    panel
}

fn tagged(cx: &mut TestAppContext, n: usize) -> (FixtureRepoAndWindow, Vec<String>) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let names: Vec<String> = (0..n).map(|i| format!("s{i:02}")).collect();
    for name in &names {
        new_tag(cx, &ws, &repo, name);
    }
    wait_until(cx, "the entries", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend().with_link(|l| l.journal_state().undo_count) >= n
        })
    });
    assert!(ws.read_with(cx, |ws, _| ws.backend().can_undo_redo(Direction::Undo)));
    ((repo, window), names)
}

type FixtureRepoAndWindow = (gitpoulpi_testkit::FixtureRepo, AnyWindowHandle);

#[gpui_kit::test]
fn a_short_history_is_a_small_centred_dialog_showing_every_row(cx: &mut TestAppContext) {
    let ((_repo, window), _) = tagged(cx, 3);
    resize(cx, window, 1280.0, 800.0);
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    wait_until(cx, "three rows", |cx| history_texts(cx, &view).len() >= 3);
    settle(cx, window);
    let panel = checked_panel(cx, window, "1280x800, 3 entries");
    // As tall as its rows: far from the window's height.
    assert!(
        panel.size.height.as_f32() < 800.0 * 0.6,
        "fits its rows: {panel:?}"
    );
    // Every line of the list is drawn inside the dialog.
    let lines = view.read_with(cx, |v, _| v.line_count());
    for ix in 0..lines {
        let row = bounds(cx, window, &format!("safety-row-{ix}"));
        assert!(
            row.top() >= panel.top() && row.bottom() <= panel.bottom(),
            "row {ix} inside the dialog: {row:?} / {panel:?}"
        );
    }
    // The key line and the Close button are kept.
    let hints = bounds(cx, window, "safety-hints");
    assert!(hints.bottom() <= panel.bottom() + px(1.0));
    // The same limits on a large screen.
    resize(cx, window, 2560.0, 1440.0);
    checked_panel(cx, window, "2560x1440, 3 entries");
    // Escape still closes it.
    press(cx, window, "escape");
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        settle(cx, window);
    }
    assert!(
        !cx.update_window(window, |_, w, cx| {
            gpui_kit::component::WindowExt::has_active_dialog(w, cx)
        })
        .unwrap(),
        "Escape closes it"
    );
}

#[gpui_kit::test]
fn a_long_history_stops_at_the_ceiling_and_its_list_scrolls(cx: &mut TestAppContext) {
    let ((_repo, window), _) = tagged(cx, 40);
    resize(cx, window, 1280.0, 800.0);
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    wait_until(cx, "forty rows", |cx| history_texts(cx, &view).len() >= 40);
    settle(cx, window);
    let panel = checked_panel(cx, window, "1280x800, 40 entries");
    let lines = view.read_with(cx, |v, _| v.line_count());
    let drawn = |cx: &mut TestAppContext, ix: usize| {
        VisualTestContext::from_window(window, cx)
            .debug_bounds(Box::leak(format!("safety-row-{ix}").into_boxed_str()))
            .filter(|b| b.top() >= panel.top() && b.bottom() <= panel.bottom())
            .is_some()
    };
    assert!(drawn(cx, 0), "the newest row is shown");
    assert!(
        !drawn(cx, lines - 1),
        "the oldest row waits below: the list scrolls"
    );
    // The keyboard still walks the list, and the list follows the selection.
    press(cx, window, "end");
    settle(cx, window);
    assert!(drawn(cx, lines - 1), "End brings the oldest row into view");
    // A large screen keeps the same ceiling.
    resize(cx, window, 2560.0, 1440.0);
    checked_panel(cx, window, "2560x1440, 40 entries");
}

#[gpui_kit::test]
fn the_reflog_view_keeps_the_whole_window_for_its_panes(cx: &mut TestAppContext) {
    let ((_repo, window), _) = tagged(cx, 1);
    resize(cx, window, 1280.0, 800.0);
    open_safety(cx, window, "global.undo_history", Tab::History);
    let small = bounds(cx, window, "safety-panel");
    press(cx, window, "2");
    settle(cx, window);
    let big = bounds(cx, window, "safety-panel");
    assert!(
        big.size.width > small.size.width && big.size.width.as_f32() > 1200.0,
        "the Reflog takes the window: {big:?}"
    );
}

#[gpui_kit::test]
fn its_default_size_is_pinned_for_a_short_history(cx: &mut TestAppContext) {
    let ((_repo, window), _) = tagged(cx, 3);
    resize(cx, window, 1280.0, 800.0);
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    wait_until(cx, "three rows", |cx| history_texts(cx, &view).len() >= 3);
    settle(cx, window);
    let panel = checked_panel(cx, window, "1280x800, 3 entries");
    let (w, h) = (panel.size.width.as_f32(), panel.size.height.as_f32());
    assert!(
        (w - (DEFAULT_W - BORDERS)).abs() <= 1.0,
        "default width {w}, want {DEFAULT_W}"
    );
    assert!(
        (h - DEFAULT_SHORT_H).abs() <= 1.0,
        "default height of a short history {h}, want {DEFAULT_SHORT_H}"
    );
    // The entry's words take the extra width: the label is most of the row.
    let label = bounds(cx, window, "safety-label-0");
    assert!(
        label.size.width.as_f32() > w * 0.6,
        "the label uses the width: {label:?} in {w}"
    );
}

#[gpui_kit::test]
fn its_default_ceiling_is_pinned_for_a_long_history(cx: &mut TestAppContext) {
    let ((_repo, window), _) = tagged(cx, 40);
    resize(cx, window, 1280.0, 800.0);
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    wait_until(cx, "forty rows", |cx| history_texts(cx, &view).len() >= 40);
    settle(cx, window);
    let panel = checked_panel(cx, window, "1280x800, 40 entries");
    let (w, h) = (panel.size.width.as_f32(), panel.size.height.as_f32());
    assert!(
        (w - (DEFAULT_W - BORDERS)).abs() <= 1.0,
        "default width {w}, want {DEFAULT_W}"
    );
    assert!(
        (h - DEFAULT_MAX_H).abs() <= 1.0,
        "default ceiling {h}, want {DEFAULT_MAX_H}"
    );
}
