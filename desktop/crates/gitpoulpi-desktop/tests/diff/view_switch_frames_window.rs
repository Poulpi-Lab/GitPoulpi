//! Picking another file while a file's view is open never shows another view for a frame: every frame
//! drawn between the click and the new file's view shows that view (or the one being replaced), never the
//! Log and never the Log's commits beside a diff the remembered `File` list turns into a History. Real
//! clicks on the commit's file list; what each frame drew is read back from `Workspace::take_drawn_views`.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// Two files added, then both edited in the head commit: each has a History of two commits.
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .commit_file("b.txt", "uno\n", "add b")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "uno\ndos\n").unwrap();
    repo.git(&["commit", "-q", "-am", "edit both"]);
    repo
}

fn open_head(cx: &mut TestAppContext, repo: &FixtureRepo) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 4);
    select(cx, &ws, oid_of_head(repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    settle(cx, window);
    (window, ws)
}

/// Clicks row `ix` of the commit's files and waits for `done`; returns what every frame drew from the click on.
fn click_file(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    ix: usize,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) -> Vec<(&'static str, ColumnState)> {
    // A click within the double-click time of the last one on the list would be a double click.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    let row = centre(cx, window, &format!("cfiles-row-{ix}"));
    ws.read_with(cx, |ws, _| ws.take_drawn_views());
    click_at(cx, window, row, NONE);
    wait_until(cx, what, |cx| done(cx));
    settle(cx, window);
    let frames = ws.read_with(cx, |ws, _| ws.take_drawn_views());
    assert!(!frames.is_empty(), "frames were drawn");
    frames
}

fn history_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, path: &str) -> bool {
    ws.read_with(cx, |ws, cx| {
        ws.history_view().is_some_and(|h| {
            let h = h.read(cx);
            h.model().rows() == 2
                && h.model()
                    .current()
                    .is_some_and(|e| e.path.to_string_lossy() == path)
        }) && ws
            .diff
            .read(cx)
            .current_path()
            .is_some_and(|p| p.to_string_lossy() == path)
            && !ws.diff.read(cx).is_loading()
    })
}

/// With `File` remembered (the default), a commit's file opens as its History: from the Log, and from a
/// History already open, the frames show the History and nothing else.
///
/// Falsified: the remembered list applied after the frame chose its centre (deferred, as before): the
/// diff beside the Log's commits is drawn for a frame (red).
#[gpui_kit::test]
fn picking_another_file_in_a_history_never_draws_the_log_for_a_frame(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_head(cx, &repo);
    let frames = click_file(cx, window, &ws, 0, "a.txt's History", |cx| {
        history_of(cx, &ws, "a.txt")
    });
    // The pointer's move and press repaint the Log first; from the click on, only the History.
    let after: Vec<_> = frames.iter().skip_while(|f| f.0 == "log").collect();
    assert!(
        !after.is_empty()
            && after
                .iter()
                .all(|f| **f == ("file_history", ColumnState::File)),
        "from the Log: {frames:?}"
    );
    let frames = click_file(cx, window, &ws, 1, "b.txt's History", |cx| {
        history_of(cx, &ws, "b.txt")
    });
    assert!(
        frames
            .iter()
            .all(|f| *f == ("file_history", ColumnState::File)),
        "from a.txt's History: {frames:?}"
    );
}

/// With `All` remembered the diff stays a diff beside the Log's commits: another file keeps the diff on
/// screen (its spinner while the new rows are built), never the Log.
#[gpui_kit::test]
fn picking_another_file_beside_the_commit_column_keeps_the_diff(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_head(cx, &repo);
    remember_all(cx, &ws);
    let diff_of = |cx: &mut TestAppContext, path: &str| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open()
                && ws
                    .diff
                    .read(cx)
                    .current_path()
                    .is_some_and(|p| p.to_string_lossy() == path)
                && !ws.diff.read(cx).is_loading()
        })
    };
    click_file(cx, window, &ws, 0, "a.txt's diff", |cx| {
        diff_of(cx, "a.txt")
    });
    let frames = click_file(cx, window, &ws, 1, "b.txt's diff", |cx| {
        diff_of(cx, "b.txt")
    });
    assert!(
        frames.iter().all(|f| f.0 == "diff"),
        "the diff all along: {frames:?}"
    );
}

/// A Blame opened on a commit's file with `File` remembered becomes the file's History in Blame mode:
/// the frames show the History, never the Blame beside the Log's commits or the Log.
///
/// Falsified as the first test (red).
#[gpui_kit::test]
fn a_blame_opened_on_a_commits_file_never_draws_the_log_for_a_frame(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_head(cx, &repo);
    select_commit_file(cx, &ws, "b.txt");
    settle(cx, window);
    ws.read_with(cx, |ws, _| ws.take_drawn_views());
    run(cx, window, "palette.blame");
    wait_until(cx, "b.txt's History in Blame mode", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view().is_some_and(|h| {
                h.read(cx).mode() == gitpoulpi_link::history_model::ViewMode::Blame
            })
        })
    });
    settle(cx, window);
    let frames = ws.read_with(cx, |ws, _| ws.take_drawn_views());
    // The Log may still be the first frame (the command ran from it); after it, only the History.
    let after: Vec<_> = frames.iter().skip_while(|f| f.0 == "log").collect();
    assert!(
        !after.is_empty()
            && after
                .iter()
                .all(|f| **f == ("file_history", ColumnState::File)),
        "{frames:?}"
    );
}
