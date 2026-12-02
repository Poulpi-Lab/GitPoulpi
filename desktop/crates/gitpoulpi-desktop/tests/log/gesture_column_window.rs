//! What sits beside a file's diff opened from a commit, with real gestures. The terminal UI: the bar's
//! `File | All` selector; the list remembered (`commit_column_mode`) is the one a commit's file opens with
//! (`WindowState::apply_remembered_list`): `File` opens the file's own commits (the File History), `All`
//! the commit column with the Log's graph. The desktop opens with `File` until `All` is chosen (saved as 2, 1.4.0).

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
fn a_commits_file_opens_with_the_file_list_by_default_then_all_once_chosen(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    // The session's default (`commit_column_mode = 0`) is `File`, as the terminal UI's `ColumnMode::from_saved`.
    assert_eq!(mode(cx, &ws), Mode::File);
    open_f(cx, window, &ws, &repo);
    wait_until(cx, "the file's history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().rows() == 2)
        })
    });
    paint(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::File);
    // The History's diff is that commit's own diff: a click on its row in the file list closes the view.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
    wait_until(cx, "the view closed", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.history_view().is_none() && !ws.diff_is_open()
        })
    });
    open_f(cx, window, &ws, &repo);
    wait_until(cx, "the history again", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_some())
    });
    paint(cx, window);
    // A click on `All` goes back to the Log's commits beside the diff and is remembered as 2.
    let all = centre(cx, window, "column-all");
    click_at(cx, window, all, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open() && ws.history_view().is_none())
    });
    paint(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    assert_eq!(mode(cx, &ws), Mode::All);
}

/// A file opened from "View all files" keeps its File View beside the File list: the History starts on the
/// File mode, not on the diff.
///
/// Falsified: opening the History in Diff mode (red).
#[gpui_kit::test]
fn a_file_opened_from_view_all_files_keeps_its_file_view_beside_the_file_list(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_link::history_model::ViewMode;
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    run(cx, window, "log.view_all_files");
    wait_until(cx, "the whole tree", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths().len() > 1)
    });
    // g.txt was not changed by the head commit: its row opens the content.
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file("g.txt", gitpoulpi_desktop::ref_target::FileSide::Commit, cx);
            r.open_selected_commit_file(cx);
        })
    });
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_some())
    });
    paint(cx, window);
    let mode_now = ws.read_with(cx, |ws, cx| ws.history_view().unwrap().read(cx).mode());
    assert_eq!(mode_now, ViewMode::File);
    assert_eq!(state(cx, window, &ws), ColumnState::File);
}
