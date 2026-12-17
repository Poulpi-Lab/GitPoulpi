//! The bar's Hunks button on real pointer clicks: one click lays the rows out once (a big file was laid
//! out twice, once for the click and once more when the saved choice came back), and both layouts have the
//! terminal UI's overview ruler on the scrollbar (a tick per changed row and the cursor). Fixture
//! repository, temporary config directory, no visible window.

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

/// The change ticks painted in the ruler (a drawn strip with nothing in it reads as no change map).
fn painted_ticks(cx: &mut TestAppContext, window: AnyWindowHandle) -> usize {
    let skin = gesture_common::window_skin(cx);
    let marks = [skin.minimap.add, skin.minimap.del, skin.minimap.modified];
    let strip = gesture_common::bounds(cx, window, "diff-ruler");
    gesture_common::fills(cx, window)
        .iter()
        .filter(|f| marks.contains(&f.color) && strip.intersects(&f.bounds))
        .count()
}

/// The change map is on the scrollbar in both layouts (the default, only the hunks, had none, so the
/// desktop's diff never showed it): a tick per changed row and the cursor, painted.
#[gpui_kit::test]
fn both_layouts_have_the_overview_ruler_with_its_ticks_painted(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, pane) = open_diff(cx, &repo, "notes.txt");
    frames(cx, window, 3);
    if !pane.read_with(cx, |p, _| p.hunks_only()) {
        toggle(cx, window, &pane);
    }
    frames(cx, window, 2);
    assert!(drawn(cx, window, "diff-ruler"), "only the hunks: the ruler");
    assert!(
        painted_ticks(cx, window) > 0,
        "only the hunks: ticks painted"
    );

    assert!(!toggle(cx, window, &pane), "the whole file");
    frames(cx, window, 2);
    assert!(drawn(cx, window, "diff-ruler"), "the whole file: the ruler");
    assert!(
        painted_ticks(cx, window) > 0,
        "the whole file: ticks painted"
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

/// Side by side, the diff's scrollbar is on screen as it is in one column: a thumb at the right of the body
/// without scrolling first, a drag on it moves the rows, and a wheel over the rows moves the thumb. The
/// changed line is longer than half the pane, so the rows scroll sideways too: the bar was drawn at the right
/// edge of that wider content, off screen, so only Side by side (where half a pane is the column) lost it.
#[gpui_kit::test]
fn the_split_diff_scrollbar_is_on_screen_drags_and_follows(cx: &mut TestAppContext) {
    let repo = repo();
    let long = format!("line twenty {}\n", "and a long tail of words ".repeat(12));
    let text: String = (1..=40)
        .map(|i| match i {
            20 => long.clone(),
            _ => format!("line {i}\n"),
        })
        .collect();
    std::fs::write(repo.root().join("notes.txt"), text).unwrap();
    let (window, _ws, pane) = open_diff(cx, &repo, "notes.txt");
    frames(cx, window, 3);
    if pane.read_with(cx, |p, _| p.hunks_only()) {
        toggle(cx, window, &pane);
    }
    let p = centre(cx, window, "view-bar-mode-split");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the split layout", |cx| {
        pane.read_with(cx, |p, _| p.is_split() && p.row_count() > 30)
    });
    frames(cx, window, 3);
    let skin = gesture_common::window_skin(cx);
    let marks = [
        skin.minimap.add,
        skin.minimap.del,
        skin.minimap.modified,
        skin.minimap.cursor,
    ];
    let body = gesture_common::bounds(cx, window, "diff-body");
    let thumb = |cx: &mut TestAppContext| {
        let fills = gesture_common::fills(cx, window);
        gesture_common::scroll_thumb(&fills, body, &marks)
    };
    let at_rest =
        thumb(cx).unwrap_or_else(|| panic!("no scrollbar thumb at the right of {body:?}"));
    // A drag of the thumb down moves the rows.
    let top = pane.read_with(cx, |p, _| p.top_row());
    let to = gpui_kit::Point::new(at_rest.center().x, body.bottom() - gpui_kit::px(4.0));
    gesture_common::drag(cx, window, at_rest.center(), to);
    frames(cx, window, 3);
    let after = pane.read_with(cx, |p, _| p.top_row());
    assert!(after > top, "the drag scrolled the rows ({top} -> {after})");
    let dragged = thumb(cx).expect("the thumb after the drag");
    assert!(
        dragged.center().y > at_rest.center().y + gpui_kit::px(10.0),
        "the thumb went down with the drag: {at_rest:?} -> {dragged:?}"
    );
    // A wheel up over the rows brings the rows and the thumb back up.
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_event(gpui_kit::ScrollEvent {
            position: body.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::Point::new(
                gpui_kit::px(0.0),
                gpui_kit::px(2000.0),
            )),
            ..Default::default()
        });
        v.run_until_parked();
    }
    frames(cx, window, 3);
    let back = thumb(cx).expect("the thumb after the wheel");
    assert!(
        back.center().y < dragged.center().y - gpui_kit::px(10.0),
        "the thumb follows the wheel: {dragged:?} -> {back:?}"
    );
}
