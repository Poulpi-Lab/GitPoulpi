//! Headless tests of the Reflog and Lost work views' right-hand panes (the terminal UI's
//! `safety_panel::panes`): the commit header, its changed files with the Path / Tree toggle, the keys that
//! walk the panes and the cursor that picks the file whose changes the third box shows. Real clicks and
//! key chords on a fixture repository.

use crate::activity_common::*;
use crate::gesture_common as g;
use crate::refs_ops_common::*;

use gitpoulpi_app::file_tree::FileListMode;
use gitpoulpi_desktop::panels::activity::safety_model::Tab;
use gitpoulpi_desktop::panels::activity::safety_panes::Pane;
use gpui_kit::{Modifiers, TestAppContext, VisualTestContext};

fn key(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, keys: &str) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes(keys);
    v.run_until_parked();
}

#[gpui_kit::test]
fn the_reflog_shows_the_commit_header_its_files_and_the_selected_files_changes(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    std::fs::create_dir_all(repo.root().join("src/deeper/nested")).unwrap();
    std::fs::write(
        repo.root().join("src/deeper/nested/module.rs"),
        "fn a() {}\n",
    )
    .unwrap();
    std::fs::write(repo.root().join("z.txt"), "z\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "two files\n\nthe body"]);
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's files", |cx| {
        view.read_with(cx, |v, _| v.pane_paths().len() == 2)
    });
    g::settle(cx, window);
    // The header, the files box and the changes box are all drawn, the list on the left.
    for sel in [
        "safety-commit-header",
        "safety-files",
        "safety-diff",
        "safety-list-box",
    ] {
        assert!(g::drawn(cx, window, sel), "{sel}");
    }
    let (list, files) = (
        g::bounds(cx, window, "safety-list-box"),
        g::bounds(cx, window, "safety-files"),
    );
    assert!(
        list.right() <= files.left() + gpui_kit::px(1.0),
        "list | right pane"
    );
    // The first file is under the cursor (Path mode is the default): its changes are the third box.
    let first = view.read_with(cx, |v, _| v.pane_file().map(|f| f.path.clone()));
    assert_eq!(first, Some("src/deeper/nested/module.rs".into()));
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Path);
    // The row paints the path (cut in the middle only when it does not fit), the file name last.
    let painted = gitpoulpi_desktop::util::path_label::painted("safety-file-name-0").unwrap();
    assert!(painted.ends_with("module.rs"), "{painted}");
    // The changes box is as tall as its share of the column: at least a few rows.
    assert!(g::size_of(cx, window, "safety-diff").height > gpui_kit::px(60.0));
    // Tree through a real click on its toggle: folders appear.
    let at = g::centre(cx, window, "safety-mode-tree");
    g::click_at(cx, window, at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Tree);
    assert!(view.read_with(cx, |v, _| v.pane_rows().len()) > 2);
    // `v` flips back; Tab walks to the files, then the changes, then the list.
    key(cx, window, "v");
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Path);
    // The click on the toggle gave the files box the keyboard.
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    key(cx, window, "down");
    let second = view.read_with(cx, |v, _| v.pane_file().map(|f| f.path.clone()));
    assert_eq!(second, Some("z.txt".into()));
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Diff);
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::List);
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    // A click on a file row selects it and gives the pane the keyboard.
    for sel in [
        "safety-right",
        "safety-commit-header",
        "safety-files",
        "safety-diff",
        "safety-list-box",
    ] {
        eprintln!("DBG {sel} {:?}", g::bounds(cx, window, sel));
    }
    let at = g::centre(cx, window, "safety-file-row-0");
    g::click_at(cx, window, at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    assert_eq!(
        view.read_with(cx, |v, _| v.pane_file().map(|f| f.path.clone())),
        first
    );
    // Ctrl+Tab switches the view, plain Tab does not.
    key(cx, window, "ctrl-tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), Tab::Lost);
}
