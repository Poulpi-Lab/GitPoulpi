//! Headless tests of Log commands that act on the commit's changed files: `m` (Path or Tree) from the Log,
//! on the real main window with a fixture repository and a temporary config directory.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn m_in_the_log_switches_the_commit_files_between_path_and_tree(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("dir/a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    select(cx, &ws, oid_of_head(&repo));
    let tree = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).is_tree());
    let before = tree(cx);
    // The Log has the keyboard: the key of the `log` context, not the Status pane's.
    press(cx, window, "m");
    assert_eq!(tree(cx), !before);
    run(cx, window, "log.toggle_file_mode");
    assert_eq!(tree(cx), before);
}
