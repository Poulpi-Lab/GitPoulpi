//! The window's panes driven by real drags of their dividers: the Refs/centre and centre/right dividers
//! dragged to the middle, to the far edge and past the window, never panicking and never leaving the
//! schema's range, with what was dragged saved.

mod commit_ops_common;
mod gesture_common;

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
    // Far to the left edge, to zero and past the window on the left: never below the minimum.
    let edge = wider[0];
    drag_to(cx, edge, 0.0);
    let narrow = sizes(cx, &ws);
    assert!(narrow[0] >= lo - 0.5, "kept above the minimum: {narrow:?}");
    let edge = narrow[0];
    drag_to(cx, edge, -400.0);
    let after = sizes(cx, &ws);
    assert!(after[0] >= lo - 0.5, "{after:?}");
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
    drag_to(cx, right_edge, 9000.0);
    let small_right = sizes(cx, &ws);
    assert!(small_right[2] >= rlo - 0.5, "{small_right:?}");
    // The widths are saved.
    wait_until(cx, "the widths saved", |cx| {
        let saved = cx.update(|cx| PrefsStore::get(cx).layout());
        (saved.right_width - small_right[2]).abs() < 1.5
    });
    let _ = VisualTestContext::from_window(window, cx);
}
