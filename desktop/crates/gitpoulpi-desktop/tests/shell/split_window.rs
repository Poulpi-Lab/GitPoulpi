//! Headless tests of the split editor on the real main window: opening it on the Log's selected commit, giving
//! changes to new commits by key and by button, the daemon's own check (an empty commit, an unassigned
//! change) disabling Split with its reason, applying (one undo entry), and the way to and from the interactive
//! rebase popup. Fixture repositories and a temporary config directory; no network, no visible window.

use crate::commit_ops_common;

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
            v.model()
                .map(|m| format!("{:?}", m.row_owner(gitpoulpi_app::split::SplitRow::File(1))))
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
    assert!(rebase_open(cx, window));
    // Rows are "other", "both files": `t` on the second one opens the split editor.
    press(cx, window, "down");
    press(cx, window, "t");
    assert!(!rebase_open(cx, window), "the view closed");
    wait_until(cx, "the split editor", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    // Leaving the editor returns to the popup on the same range.
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.split_view().is_none()));
    assert!(rebase_open(cx, window), "the view is back");
    let rows = cx
        .update(|cx| rebase::current(cx))
        .expect("the popup")
        .read_with(cx, |v, _| v.rows().len());
    assert_eq!(rows, 2);
}

// ---- the terminal UI's layout and gestures -----------------------------------------------------------------

#[gpui_kit::test]
fn the_commits_pane_lists_each_message_and_the_selected_one_has_its_controls(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{bounds, drawn};
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let view = split_view(cx, &ws);
    // The commits are rows (a number, the summary or "(no message)"), not message fields.
    assert!(drawn(cx, window, "split-part-0") && drawn(cx, window, "split-part-1"));
    assert!(
        !drawn(cx, window, "split-unassigned"),
        "nothing is unassigned"
    );
    // The keyboard starts on the changes; Tab moves it to the commits.
    assert_eq!(
        view.read_with(cx, |v, _| v.pane()),
        gitpoulpi_app::split::SplitPane::Changes
    );
    press(cx, window, "tab");
    assert_eq!(
        view.read_with(cx, |v, _| v.pane()),
        gitpoulpi_app::split::SplitPane::Parts
    );
    // The first commit is selected: its controls show (edit, down, delete; up has nowhere to go but is drawn).
    assert!(drawn(cx, window, "split-edit-0"));
    assert!(
        !drawn(cx, window, "split-edit-1"),
        "only the selected row has controls"
    );
    press(cx, window, "down");
    assert!(drawn(cx, window, "split-edit-1"));
    // The row of a commit is as tall as one text row, like the terminal UI's.
    let row = bounds(cx, window, "split-part-1");
    assert!(row.size.height <= gpui_kit::px(30.0), "{row:?}");
}

#[gpui_kit::test]
fn enter_on_a_commit_and_a_double_click_open_the_reword_popup_and_apply_puts_the_text_back(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{centre, double_click_at};
    use gitpoulpi_desktop::history::reword;
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let view = split_view(cx, &ws);
    press(cx, window, "tab");
    press(cx, window, "down");
    // Enter edits the selected commit's message in the Reword popup.
    press(cx, window, "enter");
    assert!(dialog_open(cx, window), "the Reword popup is open");
    assert!(view.read_with(cx, |v, _| v.is_editing_message()));
    cx.update_window(window, |_, w, cx| {
        let popup = reword::current(cx).expect("the popup");
        popup.update(cx, |v, cx| v.set_message("add b.txt", w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    press(cx, window, "ctrl-s");
    assert!(!dialog_open(cx, window));
    assert_eq!(
        cx.update(|cx| view.read(cx).messages(cx))[1],
        "add b.txt",
        "Apply put the text into the commit, nothing was sent"
    );
    // A double click on the first commit opens it too.
    let at = centre(cx, window, "split-part-0");
    double_click_at(cx, window, at);
    assert!(dialog_open(cx, window), "a double click edits the message");
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn the_dropdown_of_a_row_lists_the_commits_and_picking_one_gives_the_change_to_it(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{centre, click_at, drawn};
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let view = split_view(cx, &ws);
    // The second file starts with the first commit; its dropdown (`1 v`) opens the list.
    let at = centre(cx, window, "split-assign-1");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert!(drawn(cx, window, "split-combo"), "the list is open");
    // Over the rows under its own row, opaque: they never show through.
    // The pointer on its last row is over the rows below too: none of them lights through it.
    let last = centre(cx, window, "split-combo-row-3");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(last, None, gpui_kit::Modifiers::default());
    v.run_until_parked();
    crate::gesture_common::assert_opaque_on_top(cx, window, "split-combo");
    assert!(view.read_with(cx, |v, _| v.combo_open()));
    // Unassigned, commit 1, commit 2, a new commit.
    for i in 0..4 {
        assert!(
            drawn(cx, window, &format!("split-combo-row-{i}")),
            "row {i}"
        );
    }
    assert!(!drawn(cx, window, "split-combo-row-4"));
    let at = centre(cx, window, "split-combo-row-2");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert!(!view.read_with(cx, |v, _| v.combo_open()));
    let owner = view.read_with(cx, |v, _| {
        v.model()
            .map(|m| format!("{:?}", m.row_owner(gitpoulpi_app::split::SplitRow::File(1))))
    });
    assert_eq!(owner.as_deref(), Some("Part(1)"));
    // `m` opens it on the keyboard; Esc closes it without a change.
    press(cx, window, "m");
    assert!(view.read_with(cx, |v, _| v.combo_open()));
    press(cx, window, "escape");
    assert!(!view.read_with(cx, |v, _| v.combo_open()));
    assert!(
        ws.read_with(cx, |ws, _| ws.history_open()),
        "Esc closed the list, not the editor"
    );
}

/// The sign box sits at the foot of the commits column, as the terminal UI's (not under the list), and a
/// click on it ticks it.
///
/// Falsified: without the spacer above it, the box follows "+ New commit" and is far from the foot (red).
#[gpui_kit::test]
fn the_sign_box_sits_at_the_foot_of_the_commits_column_and_a_click_ticks_it(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{bounds, click_at, settle};
    let repo = repo_with_a_two_file_commit();
    let (window, ws) = open_split(cx, &repo);
    let view = split_view(cx, &ws);
    settle(cx, window);
    let column = bounds(cx, window, "split-parts");
    let sign = bounds(cx, window, "split-sign-box");
    let last = bounds(cx, window, "split-part-1");
    assert!(
        column.bottom() - sign.bottom() < gpui_kit::px(24.0),
        "at the foot: {sign:?} in"
    );
    assert!(
        sign.top() - last.bottom() > gpui_kit::px(100.0),
        "not right under the list: {sign:?} {last:?}"
    );
    let before = view.read_with(cx, |v, _| v.model().map(|m| m.sign()));
    click_at(
        cx,
        window,
        gpui_kit::point(
            sign.left() + gpui_kit::px(8.0),
            sign.top() + gpui_kit::px(8.0),
        ),
        gpui_kit::Modifiers::default(),
    );
    let after = view.read_with(cx, |v, _| v.model().map(|m| m.sign()));
    assert_eq!(after, before.map(|s| !s), "the click ticks the box");
}

/// The split editor's keys one by one, as the terminal UI's (`split.*`): `n` gives the row to a new commit,
/// `Shift+K` / `Alt+Up` move that commit up and `Shift+J` / `Alt+Down` down (its changes go with it), `v`
/// opens the hunk's lines and closes them, `Shift+R` starts over.
#[gpui_kit::test]
fn every_split_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    use gitpoulpi_app::split::SplitRow;
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let lines: String = (1..=12).map(|i| format!("line {i}\n")).collect();
    git_commit(&repo, "x.txt", &lines, "add x");
    std::fs::write(repo.root().join("a.txt"), "a\n").unwrap();
    let changed = lines.replace("line 2\n", "line two\n");
    git_commit(&repo, "x.txt", &changed, "change x");
    std::fs::write(repo.root().join("a.txt"), "a\n").unwrap();
    git_commit(&repo, "a.txt", "a\n", "add a");
    repo.git(&["reset", "-q", "--soft", "HEAD~2"]);
    repo.git(&["commit", "-q", "-m", "both"]);
    git_commit(&repo, "c.txt", "c\n", "other");
    let (window, ws) = open_split(cx, &repo);
    let view = split_view(cx, &ws);
    let model = |cx: &mut TestAppContext| view.read_with(cx, |v, _| v.model().cloned().unwrap());
    // The cursor on the last row (a file), then `n`: a third commit owns it.
    let last = model(cx).rows().len() - 1;
    for _ in 0..last {
        press(cx, window, "down");
    }
    let row = model(cx).cursor_row().unwrap();
    press(cx, window, "n");
    assert_eq!(view.read_with(cx, |v, _| v.part_count()), 3);
    let owner = |cx: &mut TestAppContext| format!("{:?}", model(cx).row_owner(row));
    assert_eq!(owner(cx), "Part(2)");
    for (key, want) in [
        ("shift-k", "Part(1)"),
        ("shift-j", "Part(2)"),
        ("alt-up", "Part(1)"),
        ("alt-down", "Part(2)"),
    ] {
        press(cx, window, key);
        assert_eq!(owner(cx), want, "{key}");
    }
    // `v` on a hunk lists its lines; again, back to hunks.
    for _ in 0..last {
        press(cx, window, "up");
    }
    while !matches!(model(cx).cursor_row(), Some(SplitRow::Hunk(..))) {
        press(cx, window, "down");
    }
    press(cx, window, "v");
    assert!(model(cx).line_mode(), "v opens the hunk's lines");
    press(cx, window, "v");
    assert!(!model(cx).line_mode(), "v again closes them");
    // From the commits pane `v` does nothing.
    press(cx, window, "tab");
    press(cx, window, "v");
    assert!(!model(cx).line_mode(), "v belongs to the changes pane");
    press(cx, window, "tab");
    // `Shift+R` starts over: two commits again.
    press(cx, window, "shift-r");
    assert_eq!(view.read_with(cx, |v, _| v.part_count()), 2);
}
