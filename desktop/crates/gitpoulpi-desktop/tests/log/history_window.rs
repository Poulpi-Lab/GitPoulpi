//! Headless tests of the File History split view on the real main window: the commits that touched a file
//! (renames followed), the diff, file and blame of the selected commit, a range, the comparison with the
//! working tree, Show in the Log, copy, Restore (asked first, one undo entry), the splitter, the row menu and
//! closing. Fixture repositories and a temporary config directory; no visible window.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gitpoulpi_core::domain::Oid;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::file_views::history::HistoryPanel;
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_link::history_model::{Pane, ViewMode, DEFAULT_SPLIT_PCT};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// `wait_until` that also moves the executor's clock: the debounce of a selection is a timer.
fn wait_until(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    commit_ops_common::wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        done(cx)
    });
}

/// `a.txt` is added, edited, renamed to `b.txt` and edited again: four commits touch it.
pub(crate) fn history_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .build();
    git_commit(&repo, "a.txt", "one\ntwo\n", "a two");
    repo.git(&["mv", "a.txt", "b.txt"]);
    repo.git(&["commit", "-q", "-m", "rename a to b"]);
    git_commit(&repo, "b.txt", "one\ntwo\nthree\n", "b three");
    repo
}

pub(crate) fn open_history(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<HistoryPanel>) {
    let (window, ws) = open_log(cx, repo, 5);
    let head = oid_of_head(repo);
    select(cx, &ws, head);
    // The file of the selected commit, then the palette's File History: the dispatcher's own path.
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("b.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.history");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 4)
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.history_view().cloned())
        .unwrap();
    paint(cx, window);
    (window, ws, panel)
}

pub(crate) fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn cursor(cx: &mut TestAppContext, panel: &Entity<HistoryPanel>) -> usize {
    panel.read_with(cx, |p, _| p.model().cursor)
}

fn diff_path(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, cx| {
        ws.diff
            .read(cx)
            .current_path()
            .map(|p| p.to_string_lossy().into_owned())
    })
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()))
}

#[gpui_kit::test]
fn the_history_follows_renames_and_shows_the_diff_of_the_selected_commit(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    let summaries: Vec<String> = panel.read_with(cx, |p, _| {
        p.model()
            .entries
            .iter()
            .map(|e| e.summary.clone())
            .collect()
    });
    assert_eq!(summaries, ["b three", "rename a to b", "a two", "add a"]);
    // The rename is one row and the old name's rows carry the old path.
    let paths: Vec<String> = panel.read_with(cx, |p, _| {
        p.model()
            .entries
            .iter()
            .map(|e| e.path.to_string_lossy().into_owned())
            .collect()
    });
    assert_eq!(paths, ["b.txt", "b.txt", "a.txt", "a.txt"]);
    // The newest commit's diff is on the right, in the window's diff pane.
    wait_until(cx, "the first diff", |cx| {
        diff_path(cx, &ws).as_deref() == Some("b.txt")
    });

    // Down moves the cursor; the diff follows the selection (after the debounce).
    press(cx, window, "down down");
    assert_eq!(cursor(cx, &panel), 2);
    wait_until(cx, "the diff of the old name", |cx| {
        diff_path(cx, &ws).as_deref() == Some("a.txt")
    });
    // The keys of the list do not leave the view.
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));
}

#[gpui_kit::test]
fn a_range_the_modes_and_the_working_tree_comparison_follow_the_keys(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    wait_until(cx, "the first diff", |cx| diff_path(cx, &ws).is_some());

    // Shift+Down extends the selection (registry key history.range_down).
    press(cx, window, "shift-down");
    assert!(panel.read_with(cx, |p, _| p.model().is_range()));
    assert_eq!(panel.read_with(cx, |p, _| p.model().range()), (0, 1));
    // Esc drops the range before anything closes.
    press(cx, window, "escape");
    assert!(!panel.read_with(cx, |p, _| p.model().is_range()));
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_some()));

    // Blame at the commit (`b`), the file (`o`), the diff again (`d`).
    press(cx, window, "b");
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), ViewMode::Blame);
    wait_until(cx, "the blame", |cx| {
        panel.read_with(cx, |p, cx| {
            p.insight()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    press(cx, window, "o");
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), ViewMode::File);
    // The cursor is on the rename commit (row 1): its b.txt has two lines.
    wait_until(cx, "the file", |cx| {
        panel.read_with(cx, |p, cx| {
            p.insight().is_some_and(|i| {
                let i = i.read(cx);
                i.rows() == 2 && i.blame_state().is_none()
            })
        })
    });
    // Esc from the File side goes back to the diff, the view stays.
    press(cx, window, "escape");
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), ViewMode::Diff);
    press(cx, window, "alt-3");
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), ViewMode::Blame);
    press(cx, window, "alt-1");
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), ViewMode::Diff);

    // `c` compares the row with the working tree, again goes back.
    press(cx, window, "c");
    assert!(panel.read_with(cx, |p, _| p.model().vs_worktree));
    press(cx, window, "c");
    assert!(!panel.read_with(cx, |p, _| p.model().vs_worktree));
}

#[gpui_kit::test]
fn copy_show_in_log_and_the_menu_act_on_the_row_under_the_cursor(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    press(cx, window, "down");
    let entry = panel
        .read_with(cx, |p, _| p.model().current().cloned())
        .unwrap();
    assert_eq!(entry.summary, "rename a to b");

    press(cx, window, "y");
    assert_eq!(clipboard(cx), Some(entry.commit.to_hex()));
    assert!(
        notice(cx, &ws).contains(&gitpoulpi_core::domain::short(entry.commit)),
        "{}",
        notice(cx, &ws)
    );
    press(cx, window, "shift-y");
    assert_eq!(clipboard(cx).as_deref(), Some("rename a to b"));

    // The row menu lists the registry's actions, Restore last.
    panel.update(cx, |p, cx| {
        let _ = (p, cx);
    });
    cx.update_window(window, |_, w, cx| {
        panel.update(cx, |p, cx| p.open_menu_at_cursor(w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let labels = panel
        .read_with(cx, |p, cx| p.menu().map(|m| m.read(cx).labels()))
        .expect("the menu is open");
    assert_eq!(labels.first().map(String::as_str), Some("Show in the Log"));
    assert!(labels.last().unwrap().contains("Restore"), "{labels:?}");
    press(cx, window, "escape");

    // Enter: the commit is selected in the Log and the view is gone.
    press(cx, window, "enter");
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_none() && !ws.view_open()));
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(entry.commit)
    );
}

#[gpui_kit::test]
fn restore_asks_first_writes_the_old_version_and_undo_puts_the_file_back(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    let now = std::fs::read_to_string(repo.root().join("b.txt")).unwrap();
    assert_eq!(now, "one\ntwo\nthree\n");
    // Row 1 is the rename commit: its version of b.txt is "one\ntwo\n".
    press(cx, window, "down");
    press(cx, window, "shift-r");
    assert!(dialog_open(cx, window), "Restore asks first");
    // Cancel (the last answer) changes nothing.
    answer(cx, window, 1);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("b.txt")).unwrap(),
        now
    );
    assert!(panel.read_with(cx, |_, _| true));

    press(cx, window, "shift-r");
    assert!(dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the file restored", |_| {
        std::fs::read_to_string(repo.root().join("b.txt")).unwrap() == "one\ntwo\n"
    });
    // One action, one undo entry: Undo brings the newest version back.
    undo(cx, window, &ws);
    wait_until(cx, "the file put back", |_| {
        std::fs::read_to_string(repo.root().join("b.txt")).unwrap() == now
    });
}

#[gpui_kit::test]
fn the_splitter_the_focus_and_the_close_control_work_from_the_keyboard(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    assert_eq!(
        panel.read_with(cx, |p, _| p.model().split_pct),
        DEFAULT_SPLIT_PCT
    );
    press(cx, window, "alt-right");
    assert_eq!(
        panel.read_with(cx, |p, _| p.model().split_pct),
        DEFAULT_SPLIT_PCT + 5
    );
    press(cx, window, "alt-left alt-left");
    assert_eq!(
        panel.read_with(cx, |p, _| p.model().split_pct),
        DEFAULT_SPLIT_PCT - 5
    );
    press(cx, window, "alt-0");
    assert_eq!(
        panel.read_with(cx, |p, _| p.model().split_pct),
        DEFAULT_SPLIT_PCT
    );

    // Tab gives the keyboard to the diff and back.
    press(cx, window, "tab");
    assert_eq!(panel.read_with(cx, |p, _| p.model().pane), Pane::Diff);
    press(cx, window, "tab");
    assert_eq!(panel.read_with(cx, |p, _| p.model().pane), Pane::List);

    // The close control (the cross of the header) is the same event as Esc.
    panel.update(cx, |_, cx| {
        cx.emit(gitpoulpi_desktop::panels::file_views::ViewEvent::Close)
    });
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_none() && !ws.view_open()));
    let _ = Oid([0; 20]);
}

// -- leftovers: the File History's centre is the one bar, its panes have no headers ------------------------

#[gpui_kit::test]
fn the_file_history_has_the_one_bar_with_the_tabs_and_no_second_diff_bar(cx: &mut TestAppContext) {
    use gesture_common::{centre, click_at, drawn, settle};
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    settle(cx, window);
    for sel in [
        "view-bar-file-view",
        "view-bar-diff-view",
        "view-bar-blame",
        "column-file",
        "column-all",
        "view-bar-edit",
        "view-bar-mode-inline",
        "view-bar-wrap",
    ] {
        assert!(
            drawn(cx, window, sel),
            "the bar has `{sel}` over the History"
        );
    }
    // The view's own header is the title and the cross: no tabs, no actions, no second Diff bar.
    assert!(drawn(cx, window, "history-title"));
    assert!(drawn(cx, window, "history-close"));
    for gone in [
        "mode-diff",
        "mode-file",
        "mode-blame",
        "mode-worktree",
        "show-in-log",
        "restore",
        "diff-bar-mode-inline",
        "diff-bar-prev-hunk",
    ] {
        assert!(!drawn(cx, window, gone), "`{gone}` is not drawn");
    }
    // The diff on the right keeps its frame's path and cross, as the terminal UI's diff frame does there.
    assert!(drawn(cx, window, "diff-title"));

    // The terminal UI lights no view tab in the File History, whichever the right side shows.
    let lit = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.lit_bar_tab(cx));
    assert_eq!(lit(cx), None, "no tab lit over the Diff of the History");
    // The tabs choose what the right side shows of the selected commit, and stay in the History.
    let p = centre(cx, window, "view-bar-file-view");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the file view", |cx| {
        panel.read_with(cx, |p, _| p.mode() == ViewMode::File)
    });
    settle(cx, window);
    assert_eq!(
        lit(cx),
        None,
        "no tab lit over the File View of the History"
    );
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_some()));
    assert!(
        !drawn(cx, window, "view-bar-mode-inline"),
        "the Diff's controls go with the Diff"
    );
    // "File View - path @ sha" over the half, as the terminal UI's `render_file_panel_in` draws it.
    assert!(
        drawn(cx, window, "insight-title"),
        "the File View half has its title"
    );
    let p = centre(cx, window, "view-bar-blame");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the blame", |cx| {
        panel.read_with(cx, |p, _| p.mode() == ViewMode::Blame)
    });
    settle(cx, window);
    assert_eq!(lit(cx), None, "no tab lit over the Blame of the History");
    assert!(
        drawn(cx, window, "insight-title"),
        "the Blame half has its title"
    );
    assert!(
        !drawn(cx, window, "blame-prev"),
        "no Blame actions in a header"
    );
    let p = centre(cx, window, "view-bar-diff-view");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        panel.read_with(cx, |p, _| p.mode() == ViewMode::Diff)
    });
    settle(cx, window);
    assert!(drawn(cx, window, "view-bar-mode-inline"));

    // The cross closes the History.
    let p = centre(cx, window, "history-close");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the History to close", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_none())
    });
}
