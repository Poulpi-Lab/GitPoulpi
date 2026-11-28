//! Headless tests of the split editor on the real main window: opening it on the Log's selected commit, giving
//! changes to new commits by key and by button, the daemon's own check (an empty commit, an unassigned
//! change) disabling Split with its reason, applying (one undo entry), and the way to and from the interactive
//! rebase popup. Fixture repositories and a temporary config directory; no network, no visible window.

mod commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::history::rebase;
use gitpoulpi_desktop::history::split::SplitView;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// initial, "both" (adds a.txt and b.txt), "other" (HEAD).
fn repo_with_a_two_file_commit() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b\n").unwrap();
    repo.git(&["add", "--", "a.txt", "b.txt"]);
    repo.git(&["commit", "-q", "-m", "both files"]);
    git_commit(&repo, "c.txt", "c\n", "other");
    repo
}

fn split_view(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<SplitView> {
    ws.read_with(cx, |ws, _| ws.split_view().cloned())
        .expect("the split editor is open")
}

fn open_split(cx: &mut TestAppContext, repo: &FixtureRepo) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    select(cx, &ws, oid(repo, "HEAD~1"));
    run(cx, window, "palette.split_selected_commit");
    wait_until(cx, "the editor's changes", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    (window, ws)
}

#[gpui_kit::test]
fn splitting_a_two_file_commit_gives_one_file_to_a_new_commit_and_one_undo_takes_it_back(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let before = oid_of_head(&repo);
    let view = split_view(cx, &ws);
    assert_eq!(view.read_with(cx, |v, _| v.part_count()), 2);
    // Everything starts in the first commit: the second is empty, so Split says why it is disabled.
    let why = cx.update(|cx| view.read(cx).validation_text(cx));
    assert!(why.is_some(), "an empty new commit disables Split");
    // Down to the second file, `2` gives it to the second commit.
    press(cx, window, "down");
    press(cx, window, "2");
    cx.update_window(window, |_, w, cx| {
        view.update(cx, |v, cx| v.set_message(1, "add b", w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| view.read(cx).validation_text(cx)), None);
    // Ctrl+S splits and leaves the editor.
    press(cx, window, "ctrl-s");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    wait_until(cx, "the split history", |_| subjects(&repo).len() == 4);
    assert_eq!(subjects(&repo), ["other", "add b", "both files", "initial"]);
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

#[gpui_kit::test]
fn an_unassigned_change_and_taking_a_change_back_keep_split_disabled_with_a_reason(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let before = oid_of_head(&repo);
    let view = split_view(cx, &ws);
    press(cx, window, "down");
    press(cx, window, "2");
    cx.update_window(window, |_, w, cx| {
        view.update(cx, |v, cx| v.set_message(1, "add b", w, cx));
    })
    .unwrap();
    // `0` takes the change back: it belongs to no commit, which the daemon would refuse.
    press(cx, window, "0");
    let unassigned = view.read_with(cx, |v, _| v.model().map(|m| m.unassigned_count()));
    assert_eq!(unassigned, Some(1));
    press(cx, window, "ctrl-s");
    assert!(
        ws.read_with(cx, |ws, _| ws.history_open()),
        "a refused plan keeps the editor"
    );
    assert!(view.read_with(cx, |v, _| v.error().is_some()));
    assert_eq!(oid_of_head(&repo), before);
    // Shift+R starts over.
    press(cx, window, "shift-r");
    assert_eq!(
        view.read_with(cx, |v, _| v.model().map(|m| m.unassigned_count())),
        Some(0)
    );
}

#[gpui_kit::test]
fn a_new_commit_by_key_and_moving_it_keeps_its_changes_with_it(cx: &mut TestAppContext) {
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let view = split_view(cx, &ws);
    press(cx, window, "down");
    // `n` gives the row to a new third commit.
    press(cx, window, "n");
    assert_eq!(view.read_with(cx, |v, _| v.part_count()), 3);
    let owner = |cx: &mut TestAppContext| {
        view.read_with(cx, |v, _| {
            v.model().map(|m| {
                format!(
                    "{:?}",
                    m.owner_of(gitpoulpi_desktop::history::split_model::Row::File(1))
                )
            })
        })
    };
    assert_eq!(owner(cx).as_deref(), Some("Part(2)"));
    // Alt+Up moves the selected (third) commit up: its changes go with it.
    press(cx, window, "alt-up");
    assert_eq!(owner(cx).as_deref(), Some("Part(1)"));
    // The editor closes by Esc and the Log is back.
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
}

#[gpui_kit::test]
fn the_rebase_popup_leaves_for_the_split_editor_and_comes_back(cx: &mut TestAppContext) {
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid(&repo, "HEAD~2"));
    run(
        cx,
        window,
        "palette.interactive_rebase_from_selected_commit",
    );
    assert!(dialog_open(cx, window));
    // Rows are "other", "both files": `t` on the second one opens the split editor.
    press(cx, window, "down");
    press(cx, window, "t");
    assert!(!dialog_open(cx, window), "the popup closed");
    wait_until(cx, "the split editor", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    // Leaving the editor returns to the popup on the same range.
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    assert!(dialog_open(cx, window), "the popup is back");
    let rows = cx
        .update(|cx| rebase::current(cx))
        .expect("the popup")
        .read_with(cx, |v, _| v.rows().len());
    assert_eq!(rows, 2);
}
