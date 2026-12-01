//! What sits beside a file's diff opened from a commit, with real gestures. The terminal UI (a pty dump
//! of a diff opened by a click on the commit's file, default config): the commit column with the Log's
//! graph (`All`, every commit), the bar's `File | All` selector over it; `File` swaps to the open file's
//! own commits (the File History). The desktop must show the same by default, not a tree.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_desktop::panels::commit_column::Mode;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    settle(cx, window);
}

#[gpui_kit::test]
fn a_diff_opened_from_a_commit_shows_the_commit_column_and_file_swaps_to_the_files_commits(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("f.txt", "one\ntwo\n", "add f")
        .unwrap()
        .commit_file("g.txt", "x\n", "add g")
        .unwrap()
        .commit_file("f.txt", "one\nTWO\n", "edit f")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 4);
    // The default: the Log's graph column is the one remembered, `All`.
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.column.read(cx).mode()),
        Mode::All
    );
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    // The file list is the flat Path list by default, not a tree.
    assert!(!ws.read_with(cx, |ws, cx| ws.right.read(cx).is_tree()));
    paint(cx, window);
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    paint(cx, window);
    // The window is wide enough: the commit column (the graph) is beside the diff.
    cx.update_window(window, |_, w, _| {
        assert!(w.viewport_size().width.as_f32() >= 1100.0)
    })
    .unwrap();
    let state = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| ws.read(cx).column_state(w, cx))
            .unwrap()
    };
    assert_eq!(
        state(cx),
        ColumnState::Graph,
        "the Log's commits, as the terminal UI"
    );

    // A click on `File` opens the file's own commits: the two that touched f.txt.
    let file = centre(cx, window, "column-file");
    click_at(cx, window, file, NONE);
    wait_until(cx, "the file history", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_some())
    });
    assert_eq!(state(cx), ColumnState::File);
    wait_until(cx, "the file's commits", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().rows() == 2)
        })
    });
    // A click on `All` goes back to the Log's commits beside the diff.
    paint(cx, window);
    let all = centre(cx, window, "column-all");
    click_at(cx, window, all, NONE);
    wait_until(cx, "the diff again", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    assert_eq!(state(cx), ColumnState::Graph);
}
