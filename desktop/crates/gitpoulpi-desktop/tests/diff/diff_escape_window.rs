//! One Esc leaves a commit's file for the graph, as the terminal UI's: with the commit column's `File` list
//! shown beside the diff (the File History, the default), Esc in the diff half or in the list goes straight
//! back to the Log, and the column keeps its `File` pick. File / Blame sides go back to the diff first, as
//! the terminal UI's `leave_insight_mode`.

use crate::commit_ops_common::*;
use gitpoulpi_desktop::panels::commit_column::Pref;
use gitpoulpi_link::history_model::{Pane, ViewMode};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Focusable as _, TestAppContext};

use gitpoulpi_desktop::app::Workspace;

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("notes.txt", "one\ntwo\n", "add notes")
        .unwrap()
        .build();
    git_commit(&repo, "notes.txt", "one\ntwo\nthree\n", "more notes");
    repo
}

/// The window on `repo`, HEAD's `notes.txt` opened from the commit's files with the column's default
/// (`File`): the File History, its list with the keyboard, the commit's diff in its right half.
fn open_file_history(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    select(cx, &ws, oid(repo, "HEAD"));
    select_commit_file(cx, &ws, "notes.txt");
    run(cx, window, "palette.open_diff");
    wait_until(cx, "the File History beside the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_some())
    });
    (window, ws)
}

fn on_graph(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| {
        !ws.view_open() && ws.history_view().is_none() && !ws.diff_is_open()
    })
}

fn column_pref(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Pref {
    ws.read_with(cx, |ws, cx| ws.column.read(cx).pref())
}

/// Falsified: with the list's Esc closing the History onto the commit's diff (the old `ViewEvent::Close`,
/// which also turned the column off), a second Esc was needed.
#[gpui_kit::test]
fn one_esc_in_the_file_list_beside_the_diff_goes_back_to_the_graph(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_file_history(cx, &repo);
    let pref = column_pref(cx, &ws);
    let h = ws.read_with(cx, |ws, _| ws.history_view().unwrap().clone());
    assert_eq!(h.read_with(cx, |h, _| h.model().pane), Pane::List);
    press(cx, window, "escape");
    assert!(on_graph(cx, &ws), "one Esc is back on the graph");
    assert_eq!(column_pref(cx, &ws), pref, "the column keeps its pick");
    let focused = cx
        .update_window(window, |_, w, cx| {
            ws.read(cx).log.read(cx).focus_handle(cx).is_focused(w)
        })
        .unwrap();
    assert!(focused, "the Log has the keyboard");
}

/// Esc with the keyboard in the diff half (Tab): back to the graph too, the column's `File` pick kept (only
/// the cross turns the column off). Falsified: the old `escape_from_right` gave the keyboard to the list.
#[gpui_kit::test]
fn one_esc_in_the_diff_half_goes_back_to_the_graph(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_file_history(cx, &repo);
    let pref = column_pref(cx, &ws);
    press(cx, window, "tab");
    let h = ws.read_with(cx, |ws, _| ws.history_view().unwrap().clone());
    assert_eq!(h.read_with(cx, |h, _| h.model().pane), Pane::Diff);
    press(cx, window, "escape");
    assert!(on_graph(cx, &ws), "one Esc is back on the graph");
    assert_eq!(column_pref(cx, &ws), pref, "the column keeps its pick");
}

/// The File side of the File History: Esc goes back to its diff first (the terminal UI's
/// `leave_insight_mode`), the next one to the graph.
#[gpui_kit::test]
fn esc_on_the_file_side_goes_back_to_the_diff_then_the_graph(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_file_history(cx, &repo);
    let h = ws.read_with(cx, |ws, _| ws.history_view().unwrap().clone());
    h.update(cx, |h, cx| h.set_mode(ViewMode::File, cx));
    cx.run_until_parked();
    press(cx, window, "escape");
    assert_eq!(h.read_with(cx, |h, _| h.model().mode), ViewMode::Diff);
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_some()));
    press(cx, window, "escape");
    assert!(on_graph(cx, &ws), "the second Esc is back on the graph");
}

/// The column turned off (`All` would be the same): the commit's diff alone, one Esc back to the graph.
#[gpui_kit::test]
fn one_esc_in_a_commits_diff_without_the_file_list_goes_back_to_the_graph(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    remember_all(cx, &ws);
    select(cx, &ws, oid(&repo, "HEAD"));
    select_commit_file(cx, &ws, "notes.txt");
    run(cx, window, "palette.open_diff");
    wait_until(cx, "the commit file's diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    press(cx, window, "escape");
    assert!(on_graph(cx, &ws), "one Esc is back on the graph");
}
