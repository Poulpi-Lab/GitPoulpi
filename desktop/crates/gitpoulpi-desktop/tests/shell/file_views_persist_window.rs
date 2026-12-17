//! Path / Tree of the working changes and of a commit's files, the commit list's sort and View all files
//! are remembered per repository (the terminal UI's 1.4.3 fix), in the field the terminal UI reads: set
//! with real clicks, they come back in the next window opened on the repository.

use crate::commit_ops_common;
use crate::gesture_common::{bounds, click_at, settle};

use commit_ops_common::*;
use gitpoulpi_desktop::app::{self, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext};

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("src/a.rs", "fn main() {}\n", "add a")
        .unwrap()
        .commit_file("notes.txt", "one\n", "add notes")
        .unwrap()
        .build();
    // A change in the working tree: the WIP row and its lists.
    std::fs::write(repo.root().join("src/a.rs"), "fn main() { }\n").unwrap();
    repo
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
}

/// (working changes as Tree, commit files as Tree, A-Z, View all files).
fn live(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (bool, bool, bool, bool) {
    ws.read_with(cx, |ws, cx| {
        let v = ws.right.read(cx).file_views();
        (v.status_tree, v.commit_tree, v.sort_az, v.view_all)
    })
}

/// What the repository's state file holds for the terminal UI: (status_tree, commit_tree,
/// commit_sort_desc, view_all_files).
type Stored = (Option<bool>, Option<bool>, Option<bool>, Option<bool>);

fn stored(repo: &FixtureRepo) -> Stored {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let v = gitpoulpi_session::RepoState::load(&path)
        .unwrap_or_default()
        .file_views;
    (
        v.status_tree,
        v.commit_tree,
        v.commit_sort_desc,
        v.view_all_files,
    )
}

#[gpui_kit::test]
fn the_file_list_choices_come_back_in_the_next_window_on_the_repository(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 4
    });
    // The built-in defaults: the working tree as a Tree, a commit's files as Paths, A-Z, changed files.
    assert_eq!(live(cx, &ws), (true, false, true, false));
    // The working changes: Path.
    wait_until(cx, "the WIP lists", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).is_wip())
    });
    click(cx, window, "m-path");
    // A commit's files: Tree, Z-A, View all files.
    select(cx, &ws, oid(&repo, "HEAD"));
    settle(cx, window);
    click(cx, window, "m-tree");
    click(cx, window, "files-sort");
    click(cx, window, "view-all");
    assert_eq!(live(cx, &ws), (false, true, false, true));
    // Saved where the terminal UI reads them.
    wait_until(cx, "the choices saved", |_| {
        stored(&repo) == (Some(false), Some(true), Some(true), Some(true))
    });

    // The next window on the repository opens the lists the same way, and View all lists the whole tree.
    let backend = Backend::start(repo.root()).unwrap();
    let (_, ws2) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    wait_until(cx, "the second window's Log", |cx| {
        ws2.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 4
    });
    assert_eq!(live(cx, &ws2), (false, true, false, true));
    select(cx, &ws2, oid(&repo, "HEAD"));
    wait_until(cx, "the whole tree", |cx| {
        ws2.read_with(cx, |ws, cx| {
            let paths = ws.right.read(cx).commit_file_paths();
            paths.iter().any(|p| p == "src/a.rs") && paths.iter().any(|p| p == "notes.txt")
        })
    });
}
