//! The bar's Hunks button on real pointer clicks: one click lays the rows out once (a big file was laid
//! out twice, once for the click and once more when the saved choice came back), the whole file has the
//! terminal UI's overview ruler on the scrollbar (a tick per changed row and the cursor), and with only
//! the hunks it has none. Fixture repository, temporary config directory, no visible window.

use crate::commit_ops_common;
use crate::diff_toggles_window::{frames, open_diff, repo};
use crate::gesture_common;

use commit_ops_common::{wait_until, NONE};
use gesture_common::{centre, click_at, drawn};
use gitpoulpi_desktop::panels::diff::ruler::Tick;
use gitpoulpi_desktop::panels::diff::DiffPane;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn hunks_button(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let p = centre(cx, window, "view-bar-hunks");
    click_at(cx, window, p, NONE);
}

/// Clicks Hunks and waits for the rows of the other layout.
fn toggle(cx: &mut TestAppContext, window: AnyWindowHandle, pane: &Entity<DiffPane>) -> bool {
    let was = pane.read_with(cx, |p, _| p.hunks_only());
    hunks_button(cx, window);
    let now = !was;
    wait_until(cx, "the other layout", |cx| {
        pane.read_with(cx, |p, _| {
            p.hunks_only() == now && !p.is_reading() && p.row_count() > 0
        }) && (now || pane.read_with(cx, |p, _| p.row_count() > 40))
    });
    // The saved choice comes back through the settings file: give it every chance to land.
    for _ in 0..5 {
        frames(cx, window, 2);
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
    }
    now
}

#[gpui_kit::test]
fn one_click_on_hunks_lays_the_rows_out_once(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, pane) = open_diff(cx, &repo, "notes.txt");
    frames(cx, window, 3);
    // The first whole file reads the file's sides first and lays the rows out again when they come.
    toggle(cx, window, &pane);
    for _ in 0..3 {
        let before = pane.read_with(cx, |p, _| p.builds());
        toggle(cx, window, &pane);
        let after = pane.read_with(cx, |p, _| p.builds());
        assert_eq!(
            after - before,
            1,
            "one click, one layout ({before} -> {after})"
        );
    }
}

#[gpui_kit::test]
fn the_whole_file_has_an_overview_ruler_and_the_hunks_have_none(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, pane) = open_diff(cx, &repo, "notes.txt");
    frames(cx, window, 3);
    if !pane.read_with(cx, |p, _| p.hunks_only()) {
        toggle(cx, window, &pane);
    }
    assert!(
        !drawn(cx, window, "diff-ruler"),
        "no ruler with only the hunks"
    );

    assert!(!toggle(cx, window, &pane), "the whole file");
    frames(cx, window, 2);
    assert!(
        drawn(cx, window, "diff-ruler"),
        "the whole file has the ruler"
    );
    let marks = pane.read_with(cx, |p, _| p.ruler_rows());
    let changed: Vec<usize> = pane.read_with(cx, |p, _| p.changed_rows());
    assert!(!changed.is_empty());
    for row in &changed {
        assert!(
            marks.iter().any(|(r, t)| r == row && *t != Tick::Cursor),
            "changed row {row} has a tick: {marks:?}"
        );
    }
    let cursor = pane.read_with(cx, |p, _| p.cursor_row());
    assert!(marks.contains(&(cursor, Tick::Cursor)), "the cursor's tick");
    // The rows of the change sit in the middle of the 40 lines, so are their ticks.
    let rows = pane.read_with(cx, |p, _| p.row_count());
    assert!(changed.iter().all(|r| *r > rows / 4 && *r < rows * 3 / 4));

    assert!(toggle(cx, window, &pane), "only the hunks again");
    frames(cx, window, 2);
    assert!(
        !drawn(cx, window, "diff-ruler"),
        "the ruler goes with the whole file"
    );
}

/// The diff's scrollbar is on screen without scrolling first, as the terminal UI's is (the toolkit's
/// default showed it only while scrolling, which read as no scrollbar at all).
#[gpui_kit::test]
fn the_diff_scrollbar_is_on_screen_without_scrolling(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, pane) = open_diff(cx, &repo, "notes.txt");
    frames(cx, window, 3);
    if pane.read_with(cx, |p, _| p.hunks_only()) {
        toggle(cx, window, &pane);
    }
    frames(cx, window, 3);
    let skin = gesture_common::window_skin(cx);
    let marks = [
        skin.minimap.add,
        skin.minimap.del,
        skin.minimap.modified,
        skin.minimap.cursor,
    ];
    let body = gesture_common::bounds(cx, window, "diff-body");
    let fills = gesture_common::fills(cx, window);
    assert!(
        gesture_common::scroll_thumb(&fills, body, &marks).is_some(),
        "no scrollbar thumb on screen at the right of {body:?}"
    );
}
