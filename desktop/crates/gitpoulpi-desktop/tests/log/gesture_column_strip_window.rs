//! The commit column's bar and reopen strip driven by real clicks, as in the terminal UI: the `File | All`
//! bar is over every Diff (a working-tree one too, where the choice is remembered and the column says it
//! has no commit to follow), and while the column is hidden beside a commit's view a strip brings it back
//! (Alt+C is its keyboard twin).

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{notice, open, press, run, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::commit_column::{Mode, Pref};
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\ntwo\n", "add a")
        .unwrap()
        .commit_file("a.txt", "one\nTWO\n", "shout two")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "one\nTWO\nthree\n").unwrap();
    repo
}

fn state(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> ColumnState {
    cx.update_window(window, |_, w, cx| ws.read(cx).column_state(w, cx))
        .unwrap()
}

#[gpui_kit::test]
fn a_working_tree_diff_has_the_file_all_bar_and_remembers_the_choice(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged) == 1
                && ws.right.read(cx).shows_working_changes()
        })
    });
    let p = centre(cx, window, "wip-row-ufiles-0");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
    assert!(drawn(cx, window, "column-file"), "the File segment");
    assert!(drawn(cx, window, "column-all"), "the All segment");
    assert!(
        !drawn(cx, window, "column-strip"),
        "no commit to list beside a working-tree diff"
    );
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
    // A click on All: remembered, with the TUI's note that nothing is open to show it beside.
    ws.update(cx, |ws, cx| {
        ws.column
            .update(cx, |c, cx| c.set_pref(Pref::Off, Some(Mode::File), cx))
    });
    let p = centre(cx, window, "column-all");
    click_at(cx, window, p, NONE);
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.column.read(cx).pref(), Pref::On);
        assert_eq!(ws.column.read(cx).mode(), Mode::All);
    });
    assert!(
        notice(cx, &ws).contains(gitpoulpi_i18n::msg::commit_column::NOT_OPEN.get()),
        "{}",
        notice(cx, &ws)
    );
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
}

#[gpui_kit::test]
fn a_hidden_column_beside_a_commits_view_leaves_a_strip_that_brings_it_back(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = commit_ops_common::open_log(cx, &repo, 3);
    commit_ops_common::remember_all(cx, &ws);
    let head = commit_ops_common::oid_of_head(&repo);
    commit_ops_common::select(cx, &ws, head);
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("a.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    run(cx, window, "palette.commit_column_set_graph");
    settle(cx, window);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    assert!(!drawn(cx, window, "column-strip"), "no strip while shown");
    // The lit segment hides the column, and the strip appears.
    let p = centre(cx, window, "column-all");
    click_at(cx, window, p, NONE);
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
    assert!(drawn(cx, window, "column-strip"), "the strip while hidden");
    // A click on the strip brings it back.
    let p = centre(cx, window, "column-strip");
    click_at(cx, window, p, NONE);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    assert!(!drawn(cx, window, "column-strip"));
    // The keys do the same both ways.
    press(cx, window, "alt-c");
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
    assert!(drawn(cx, window, "column-strip"));
    press(cx, window, "alt-c");
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
}
