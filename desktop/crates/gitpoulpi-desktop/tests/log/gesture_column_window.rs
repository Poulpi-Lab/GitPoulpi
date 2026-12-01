//! What sits beside a file's diff opened from a commit, with real gestures. The terminal UI: the bar's
//! `File | All` selector; the list remembered (`commit_column_mode`) is the one a commit's file opens with
//! (`WindowState::apply_remembered_list`): `File` opens the file's own commits (the File History), `All`
//! the commit column with the Log's graph. The desktop opens with `File` until `All` is chosen.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::commit_column::Mode;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    settle(cx, window);
}

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("f.txt", "one\ntwo\n", "add f")
        .unwrap()
        .commit_file("g.txt", "x\n", "add g")
        .unwrap()
        .commit_file("f.txt", "one\nTWO\n", "edit f")
        .unwrap()
        .build()
}

/// Clicks the head commit's `f.txt` in the file list: the diff (or, with `File` remembered, the history).
fn open_f(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    repo: &FixtureRepo,
) {
    select(cx, ws, oid_of_head(repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    // The file list is the flat Path list by default, not a tree.
    assert!(!ws.read_with(cx, |ws, cx| ws.right.read(cx).is_tree()));
    paint(cx, window);
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
}

fn state(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> ColumnState {
    cx.update_window(window, |_, w, cx| ws.read(cx).column_state(w, cx))
        .unwrap()
}

fn mode(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Mode {
    ws.read_with(cx, |ws, cx| ws.column.read(cx).mode())
}

#[gpui_kit::test]
fn a_commits_file_opens_with_the_remembered_list_all_by_default_then_file_once_chosen(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    // The session's default (`commit_column_mode = 0`), as the terminal UI: `All`.
    assert_eq!(mode(cx, &ws), Mode::All);
    open_f(cx, window, &ws, &repo);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    cx.update_window(window, |_, w, _| {
        assert!(w.viewport_size().width.as_f32() >= 1100.0)
    })
    .unwrap();
    paint(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_none()));
    // A click on `File` opens the file's commits (the two that touched f.txt) and is remembered.
    let file = centre(cx, window, "column-file");
    click_at(cx, window, file, NONE);
    wait_until(cx, "the file's commits", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().rows() == 2)
        })
    });
    paint(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::File);
    assert_eq!(mode(cx, &ws), Mode::File);
    // The next file opened from a commit opens as its history straight away (`apply_remembered_list`).
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.close_view(w, cx))
    })
    .unwrap();
    paint(cx, window);
    // The diff is still showing f.txt: a click on it would back out of it (the terminal UI's rule).
    if ws.read_with(cx, |ws, _| ws.diff_is_open()) {
        let row = centre(cx, window, "cfiles-row-0");
        click_at(cx, window, row, NONE);
    }
    open_f(cx, window, &ws, &repo);
    wait_until(cx, "the history again", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_some())
    });
    paint(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::File);
    // A click on `All` goes back to the Log's commits beside the diff, and is remembered.
    let all = centre(cx, window, "column-all");
    click_at(cx, window, all, NONE);
    wait_until(cx, "the diff again", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open() && ws.history_view().is_none())
    });
    paint(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    assert_eq!(mode(cx, &ws), Mode::All);
}
