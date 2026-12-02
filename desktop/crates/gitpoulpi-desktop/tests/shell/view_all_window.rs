//! Headless test of "Files: View All Files" (`a`, `log.view_all_files`) on the real main window: the right
//! pane lists the whole tree of the selected commit instead of its changed files, a file the commit left as
//! it was opens the File View at that revision (no diff), and the key again goes back to the changed files.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.rs", "fn main() {}\n", "add a")
        .unwrap()
        .commit_file("notes.txt", "one\ntwo\n", "add notes")
        .unwrap()
        .build()
}

#[gpui_kit::test]
fn view_all_files_lists_the_whole_tree_and_opens_an_unchanged_file_at_the_revision(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    remember_all(cx, &ws);
    // HEAD added notes.txt only: the changed list has that one file.
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 1
        })
    });
    run(cx, window, "log.view_all_files");
    wait_until(cx, "the whole tree", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths().len() > 1)
    });
    let paths = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths());
    assert!(
        paths.iter().any(|p| p == "a.rs") && paths.iter().any(|p| p == "notes.txt"),
        "{paths:?}"
    );
    // An unchanged file opens the File View at the revision, not a diff.
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file("a.rs", gitpoulpi_desktop::ref_target::FileSide::Commit, cx);
            r.open_selected_commit_file(cx);
        })
    });
    wait_until(cx, "the file view", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.insight_view().is_some() && !ws.diff_is_open()
        })
    });
    // The key again: back to the changed files only.
    press(cx, window, "escape");
    run(cx, window, "palette.focus_log");
    press(cx, window, "a");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths().len()),
        1
    );
}

#[gpui_kit::test]
fn the_status_pane_key_toggles_the_same_listing(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 1
        })
    });
    run(cx, window, "status.view_all_files");
    wait_until(cx, "the whole tree", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths().len() > 1)
    });
    run(cx, window, "status.view_all_files");
    wait_until(cx, "the changed files again", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 1
        })
    });
}
