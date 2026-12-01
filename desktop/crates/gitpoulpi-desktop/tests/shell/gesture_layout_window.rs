//! The window's panes driven by real drags of their dividers: the Refs/centre and centre/right dividers
//! dragged to the middle, to the far edge and past the window, never panicking and never leaving the
//! schema's range, with what was dragged saved.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{open, wait_until};
use gesture_common::*;
use gitpoulpi_desktop::prefs::{LayoutPrefs, PrefsStore};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{point, px, TestAppContext, VisualTestContext};

fn sizes(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<f32> {
    ws.read_with(cx, |ws, cx| ws.pane_widths(cx))
}

#[gpui_kit::test]
fn dragging_the_dividers_resizes_the_side_panes_within_their_range_and_saves_it(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });
    settle(cx, window);
    let start = sizes(cx, &ws);
    assert_eq!(start.len(), 3, "Refs, centre, right: {start:?}");
    let (lo, hi) = LayoutPrefs::left_range();
    let y = 300.0;
    let drag_to = |cx: &mut TestAppContext, from: f32, to: f32| {
        drag(cx, window, point(px(from), px(y)), point(px(to), px(y)));
        settle(cx, window);
    };
    // The left divider sits at the Refs pane's right edge.
    let left_edge = start[0];
    drag_to(cx, left_edge, left_edge + 120.0);
    let wider = sizes(cx, &ws);
    assert!(wider[0] > start[0], "wider: {start:?} -> {wider:?}");
    assert!(wider[0] <= hi + 0.5, "within the range: {wider:?}");
    // Towards the minimum, short of the collapse zone: pinned at the minimum, still shown.
    let edge = wider[0];
    drag_to(cx, edge, lo * 0.5 + 60.0);
    let narrow = sizes(cx, &ws);
    assert!(narrow[0] >= lo - 0.5, "kept above the minimum: {narrow:?}");
    assert!(narrow[0] > 0.0, "still shown: {narrow:?}");
    let after = narrow;
    // Far right: capped at the maximum, the centre keeps some room.
    let edge = after[0];
    drag_to(cx, edge, 5000.0);
    let huge = sizes(cx, &ws);
    assert!(huge[0] <= hi + 0.5, "{huge:?}");
    assert!(huge[1] > 0.0, "the centre is never squeezed away: {huge:?}");
    // The right divider the same way.
    let total: f32 = huge.iter().sum();
    let right_edge = total - huge[2];
    drag_to(cx, right_edge, 0.0);
    let big_right = sizes(cx, &ws);
    let (rlo, rhi) = LayoutPrefs::right_range();
    assert!(big_right[2] <= rhi + 0.5, "{big_right:?}");
    assert!(big_right[1] > 0.0, "{big_right:?}");
    let right_edge = big_right.iter().sum::<f32>() - big_right[2];
    let total = big_right.iter().sum::<f32>();
    drag_to(cx, right_edge, total - rlo * 0.5 - 60.0);
    let small_right = sizes(cx, &ws);
    assert!(small_right[2] >= rlo - 0.5, "{small_right:?}");
    assert!(small_right[2] > 0.0, "still shown: {small_right:?}");
    // The widths are saved.
    wait_until(cx, "the widths saved", |cx| {
        let saved = cx.update(|cx| PrefsStore::get(cx).layout());
        (saved.right_width - small_right[2]).abs() < 1.5
    });
    let _ = VisualTestContext::from_window(window, cx);
}

/// Dragging a divider to the end of the window collapses the pane, as in the terminal UI: the drag ends,
/// the pane is gone and the choice is saved. Red when the pane stays pinned at its minimum width.
#[gpui_kit::test]
fn dragging_the_right_divider_to_the_end_collapses_the_right_pane_and_saves_it(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });
    settle(cx, window);
    let start = sizes(cx, &ws);
    assert_eq!(start.len(), 3, "{start:?}");
    let y = 300.0;
    // The right divider to the right edge of the window: the pane collapses.
    let edge = start.iter().sum::<f32>() - start[2];
    drag(cx, window, point(px(edge), px(y)), point(px(2000.0), px(y)));
    settle(cx, window);
    let after = sizes(cx, &ws);
    assert_eq!(after[2], 0.0, "the right pane collapsed: {after:?}");
    assert!(after[1] > 500.0, "the centre keeps its room: {after:?}");
    wait_until(cx, "the collapse saved", |cx| {
        !cx.update(|cx| PrefsStore::get(cx).layout()).show_right
    });
    // Bringing it back keeps working (the toggle).
    ws.update(cx, |ws, cx| ws.toggle_right(cx));
    settle(cx, window);
    assert!(sizes(cx, &ws)[2] > 0.0, "{:?}", sizes(cx, &ws));
}

/// The same for the Refs divider dragged to the left edge.
#[gpui_kit::test]
fn dragging_the_left_divider_to_the_start_collapses_the_refs_pane_and_saves_it(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });
    settle(cx, window);
    let start = sizes(cx, &ws);
    assert_eq!(start.len(), 3, "{start:?}");
    let y = 300.0;
    let edge = start[0];
    drag(cx, window, point(px(edge), px(y)), point(px(2.0), px(y)));
    settle(cx, window);
    assert!(
        !ws.read_with(cx, |ws, _| ws.left_pane_shown()),
        "Refs collapsed: {:?}",
        sizes(cx, &ws)
    );
    assert_eq!(sizes(cx, &ws)[0], 0.0);
    wait_until(cx, "the collapse saved", |cx| {
        !cx.update(|cx| PrefsStore::get(cx).layout()).show_left
    });
    ws.update(cx, |ws, cx| ws.toggle_left(cx));
    settle(cx, window);
    assert!(ws.read_with(cx, |ws, _| ws.left_pane_shown()));
}

/// One window, two drags: after one divider collapsed its pane, the other divider still takes hold.
fn collapse_then_drag_other(cx: &mut TestAppContext, left_first: bool) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });
    settle(cx, window);
    let start = sizes(cx, &ws);
    let y = 300.0;
    if left_first {
        drag(
            cx,
            window,
            point(px(start[0]), px(y)),
            point(px(2.0), px(y)),
        );
    } else {
        let edge = start.iter().sum::<f32>() - start[2];
        drag(cx, window, point(px(edge), px(y)), point(px(2000.0), px(y)));
    }
    settle(cx, window);
    let mid = sizes(cx, &ws);
    assert_eq!(mid.len(), 3, "{mid:?}");
    let collapsed = if left_first { 0 } else { 2 };
    assert_eq!(mid[collapsed], 0.0, "one pane collapsed: {mid:?}");
    assert!(!ws.read_with(cx, |ws, cx| ws.dividers_resizing(cx)));
    let kept = 2 - collapsed;
    assert_eq!(
        mid[kept], start[kept],
        "the other side pane keeps its width: {start:?} -> {mid:?}"
    );
    let total: f32 = start.iter().sum();
    let (edge, to, watched) = if left_first {
        // centre | right: the right divider moves left, widening the right pane.
        let e = total - mid[2];
        (e, e - 60.0, 2)
    } else {
        // Refs | centre: the Refs divider moves right.
        (mid[0], mid[0] + 60.0, 0)
    };
    drag(cx, window, point(px(edge), px(y)), point(px(to), px(y)));
    settle(cx, window);
    let end = sizes(cx, &ws);
    assert!(
        (end[watched] - mid[watched]).abs() > 30.0,
        "the second divider took hold: {mid:?} -> {end:?}"
    );
}

#[gpui_kit::test]
fn right_divider_still_drags_after_the_left_pane_collapsed(cx: &mut TestAppContext) {
    collapse_then_drag_other(cx, true);
}

#[gpui_kit::test]
fn left_divider_still_drags_after_the_right_pane_collapsed(cx: &mut TestAppContext) {
    collapse_then_drag_other(cx, false);
}
