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
use gitpoulpi_desktop::panels::file_views::insight::InsightPanel;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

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

/// `g.txt` changed twice, then a head commit that leaves it alone (the file "View all files" lists at HEAD
/// without the head commit having touched it).
fn repo_g_untouched_by_head() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("g.txt", "one\n", "add g")
        .unwrap()
        .commit_file("g.txt", "one\ntwo\n", "edit g")
        .unwrap()
        .commit_file("f.txt", "f\n", "add f")
        .unwrap()
        .build()
}

/// Opens `g.txt` at HEAD with real clicks: the head commit, "View all files", then its row. With `File`
/// remembered the File View becomes the file's History (two rows: "edit g", "add g"). Returns every File
/// View made from the click on (each counts its reads of the file).
fn open_g_from_view_all(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    repo: &FixtureRepo,
) -> Rc<RefCell<Vec<Entity<InsightPanel>>>> {
    select(cx, ws, oid_of_head(repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    paint(cx, window);
    let all = centre(cx, window, "view-all");
    click_at(cx, window, all, NONE);
    wait_until(cx, "the whole tree", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths().len() > 1)
    });
    paint(cx, window);
    let ix = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .commit_file_paths()
            .iter()
            .position(|p| p.as_str() == "g.txt")
            .expect("g.txt listed")
    });
    let made = Rc::new(RefCell::new(Vec::new()));
    let sink = made.clone();
    cx.update(|cx| {
        cx.observe_new(move |_: &mut InsightPanel, _, cx| sink.borrow_mut().push(cx.entity()))
            .detach()
    });
    let row = centre(cx, window, &format!("cfiles-row-{ix}"));
    click_at(cx, window, row, NONE);
    // The click opens the File View; the remembered list turns it into the History right after.
    wait_until(cx, "the history's rows", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().rows() == 2)
        })
    });
    paint(cx, window);
    made
}

/// `ms` go by on the real clock and on the executor's.
fn pass(cx: &mut TestAppContext, window: AnyWindowHandle, ms: u64) {
    let d = std::time::Duration::from_millis(ms);
    std::thread::sleep(d);
    cx.executor().advance_clock(d);
    paint(cx, window);
}

fn history_side(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<InsightPanel> {
    ws.read_with(cx, |ws, cx| {
        ws.history_view()
            .and_then(|h| h.read(cx).insight().cloned())
            .expect("the History's File side")
    })
}

/// A file opened at a commit that did not touch it, with `File` remembered: the History takes the File View
/// over as it is (one read of the file) and stays at the commit opened, though its newest row is an older
/// commit with the same file (the terminal UI's `handed_over` and `HistoryModel::stands_for_cursor`).
///
/// Falsified: a History that builds its own File side (two reads, the view at "edit g"), and a follow that
/// re-points whenever the request differs from the row's (the view at "edit g", two reads): both red.
#[gpui_kit::test]
fn a_file_view_handed_to_its_history_is_read_once_and_stays_at_the_commit_opened(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_link::history_model::ViewMode;
    let repo = repo_g_untouched_by_head();
    let (window, ws) = open_log(cx, &repo, 4);
    let head = oid_of_head(&repo);
    let made = open_g_from_view_all(cx, window, &ws, &repo);
    let mode_now = ws.read_with(cx, |ws, cx| ws.history_view().unwrap().read(cx).mode());
    assert_eq!(mode_now, ViewMode::File);
    // Past the History's debounce, and more (1.5 s): nothing re-points. The debounce reads the real clock and
    // waits on the executor's timer: both go forward.
    for _ in 0..3 {
        pass(cx, window, 500);
    }
    let side = history_side(cx, &ws);
    let made = made.borrow().clone();
    let reads: usize = made.iter().map(|p| p.read_with(cx, |p, _| p.reads())).sum();
    assert_eq!(reads, 1, "the file is read once");
    assert_eq!(made.len(), 1, "one File View");
    assert_eq!(
        side.entity_id(),
        made[0].entity_id(),
        "the view is handed over"
    );
    side.read_with(cx, |p, _| {
        assert_eq!(p.target().at, head, "the view stays at the commit opened");
        assert!(p.rows() > 0, "the file's lines are shown");
    });
    let cursor = ws.read_with(cx, |ws, cx| {
        ws.history_view().unwrap().read(cx).model().cursor
    });
    assert_eq!(cursor, 0);
}

/// The History's other rows still re-point the File side: a click on the older row reads the file there.
///
/// Falsified: a follow that never re-points once a File side is there (red).
#[gpui_kit::test]
fn the_history_cursor_on_another_row_re_points_the_handed_over_file_view(cx: &mut TestAppContext) {
    let repo = repo_g_untouched_by_head();
    let (window, ws) = open_log(cx, &repo, 4);
    open_g_from_view_all(cx, window, &ws, &repo);
    let older = ws.read_with(cx, |ws, cx| {
        let h = ws.history_view().unwrap().read(cx);
        h.model().row_at(1).unwrap().commit
    });
    let row = centre(cx, window, "history-row-1");
    click_at(cx, window, row, NONE);
    pass(cx, window, 500);
    wait_until(cx, "the file at the older row", |cx| {
        let side = history_side(cx, &ws);
        side.read_with(cx, |p, _| p.target().at == older && p.rows() > 0)
    });
    assert_eq!(history_side(cx, &ws).read_with(cx, |p, _| p.reads()), 2);
}
