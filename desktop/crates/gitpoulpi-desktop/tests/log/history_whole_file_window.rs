//! File History's diff with the bar's Hunks button clicked: the whole file at the selected commit, with
//! the change in place. The diff of a history row used to come without the comparison it was read for,
//! so the whole-file layout had nothing to read and the button did nothing. Fixture repository, temporary
//! config directory, no visible window.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::{centre, click_at};
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// `notes.txt`, 60 lines, then one line in the middle rewritten.
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("notes.txt", &numbered(60), "add notes")
        .unwrap()
        .build();
    git_commit(
        &repo,
        "notes.txt",
        &numbered(60).replace("line 30\n", "line thirty\n"),
        "edit notes",
    );
    repo
}

/// `wait_until` that also moves the clock: the history's selection is debounced by a timer.
fn wait(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    commit_ops_common::wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        done(cx)
    });
}

#[gpui_kit::test]
fn the_hunks_button_shows_the_whole_file_in_the_file_history(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("notes.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.history");
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    wait(cx, "the history and its diff", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 2)
        }) && pane.read_with(cx, |p, _| p.row_count() > 0)
    });
    gesture_common::settle(cx, window);
    if !pane.read_with(cx, |p, _| p.hunks_only()) {
        let p = centre(cx, window, "view-bar-hunks");
        click_at(cx, window, p, NONE);
        wait(cx, "only the hunks", |cx| {
            pane.read_with(cx, |p, _| p.hunks_only())
        });
        gesture_common::settle(cx, window);
    }
    let hunks = pane.read_with(cx, |p, _| p.row_count());
    assert!(hunks < 20, "only the hunk: {hunks} rows");

    let p = centre(cx, window, "view-bar-hunks");
    click_at(cx, window, p, NONE);
    wait(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| !p.hunks_only() && p.row_count() > 60)
    });
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    assert!(
        changed.iter().all(|r| *r > 20 && *r < 45),
        "the change is in place in the middle of the file: {changed:?}"
    );
}
