//! Headless tests of "Edit commit message" and "Amend" on the real main window: the popup over the Log's
//! selected commit, its refusals (empty, unchanged), the already-pushed warning that needs a second Apply, the
//! question for a commit another branch holds, and undo after each rewrite. Fixture repositories (a local
//! bare repository as the remote) and a temporary config directory; no network, no visible window.

use crate::commit_ops_common;

use crate::gesture_common::{bounds, drawn};
use commit_ops_common::*;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::history::reword::{self, RewordView};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .build()
}

fn popup(cx: &mut TestAppContext) -> Entity<RewordView> {
    cx.update(|cx| reword::current(cx))
        .expect("the popup is open")
}

fn type_message(cx: &mut TestAppContext, window: AnyWindowHandle, text: &'static str) {
    cx.update_window(window, |_, w, cx| {
        let view = reword::current(cx).expect("the popup is open");
        view.update(cx, |v, cx| v.set_message(text, w, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

fn error(cx: &mut TestAppContext) -> Option<String> {
    popup(cx).read_with(cx, |v, _| v.error().map(str::to_string))
}

#[gpui_kit::test]
fn edit_message_rewrites_the_selected_commit_and_one_undo_takes_it_back(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    let before = oid_of_head(&repo);
    select(cx, &ws, before);
    run(cx, window, "git_prefix.edit_message");
    assert!(dialog_open(cx, window), "the popup is open");
    type_message(cx, window, "two, reworded\n\nlonger description");
    // Ctrl+S is `reword.apply`.
    press(cx, window, "ctrl-s");
    assert!(!dialog_open(cx, window));
    wait_until(cx, "the new message", |_| {
        subjects(&repo)[0] == "two, reworded"
    });
    assert!(repo
        .git(&["log", "-1", "--format=%B"])
        .contains("longer description"));
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

/// Ctrl+Enter is `reword.apply`'s other key, as in the terminal UI.
#[gpui_kit::test]
fn ctrl_enter_applies_the_new_message_too(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    run(cx, window, "git_prefix.edit_message");
    type_message(cx, window, "two, by ctrl enter");
    press(cx, window, "ctrl-enter");
    assert!(!dialog_open(cx, window));
    wait_until(cx, "the new message", |_| {
        subjects(&repo)[0] == "two, by ctrl enter"
    });
}

#[gpui_kit::test]
fn an_empty_or_unchanged_message_is_refused_in_the_popup(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    let before = oid_of_head(&repo);
    select(cx, &ws, before);
    run(cx, window, "git_prefix.edit_message");
    press(cx, window, "ctrl-s");
    assert_eq!(
        error(cx).as_deref(),
        Some(gitpoulpi_i18n::msg::reword_ui::ERR_UNCHANGED.get())
    );
    type_message(cx, window, "");
    press(cx, window, "ctrl-s");
    assert_eq!(
        error(cx).as_deref(),
        Some(gitpoulpi_i18n::msg::reword_ui::ERR_EMPTY.get())
    );
    assert!(
        dialog_open(cx, window),
        "a refused entry keeps the popup open"
    );
    assert_eq!(oid_of_head(&repo), before, "nothing was sent");
}

#[gpui_kit::test]
fn amend_changes_the_author_and_undo_restores_it(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    let before = oid_of_head(&repo);
    select(cx, &ws, before);
    run(cx, window, "git_prefix.edit_author");
    assert!(dialog_open(cx, window));
    cx.update_window(window, |_, w, cx| {
        let view = reword::current(cx).unwrap();
        view.update(cx, |v, cx| v.set_author_name("Jane Doe", w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    press(cx, window, "ctrl-s");
    wait_until(cx, "the new author", |_| {
        repo.git(&["log", "-1", "--format=%an"]).trim() == "Jane Doe"
    });
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

/// A repository whose `main` is pushed to a local bare remote: the commits are on the upstream.
fn pushed() -> (FixtureRepo, tempfile::TempDir) {
    let repo = linear();
    let remote = tempfile::tempdir().unwrap();
    let path = remote.path().to_str().unwrap().to_string();
    repo.git(&["init", "-q", "--bare", &path]);
    repo.git(&["remote", "add", "origin", &path]);
    let branch = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["push", "-q", "-u", "origin", &branch]);
    (repo, remote)
}

#[gpui_kit::test]
fn a_pushed_commit_needs_a_second_apply_and_says_a_force_push_follows(cx: &mut TestAppContext) {
    let (repo, _remote) = pushed();
    let (window, ws) = open_log(cx, &repo, 3);
    let before = oid_of_head(&repo);
    select(cx, &ws, before);
    run(cx, window, "git_prefix.edit_message");
    type_message(cx, window, "two, rewritten after the push");
    press(cx, window, "ctrl-s");
    // The first Apply only arms the warning.
    assert!(popup(cx).read_with(cx, |v, _| v.confirming()));
    assert!(dialog_open(cx, window));
    assert_eq!(oid_of_head(&repo), before, "nothing was rewritten yet");
    // Editing again takes the confirmation back.
    type_message(cx, window, "two, rewritten once more");
    assert!(!popup(cx).read_with(cx, |v, _| v.confirming()));
    press(cx, window, "ctrl-s");
    press(cx, window, "ctrl-s");
    assert!(!dialog_open(cx, window));
    wait_until(cx, "the rewrite", |_| {
        subjects(&repo)[0] == "two, rewritten once more"
    });
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

#[gpui_kit::test]
fn a_commit_another_branch_holds_asks_what_to_do_and_cancel_changes_nothing(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 5);
    let head = oid_of_head(&repo);
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    select(cx, &ws, oid(&repo, "side"));
    run(cx, window, "git_prefix.edit_message");
    // No popup: the question offers a checkout of `side`, the rewrite workbench and Cancel.
    let labels = cx.update(|cx| {
        dialogs::current(cx).map(|d| {
            d.read(cx)
                .spec()
                .choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>()
        })
    });
    let labels = labels.expect("the question is open");
    // The terminal UI's guide: each answer carries its key, the branch a digit, Cancel its letter.
    assert!(
        labels[0].contains("side") && labels[0].ends_with("(1)"),
        "{labels:?}"
    );
    assert_eq!(
        labels.last().unwrap(),
        &format!("{} (C)", gitpoulpi_i18n::msg::dialog::CANCEL.get())
    );
    let title = cx.update(|cx| dialogs::current(cx).map(|d| d.read(cx).spec().title.clone()));
    assert_eq!(
        title.as_deref(),
        Some(gitpoulpi_i18n::msg::edit_off_branch::TITLE.get())
    );
    // `c` cancels, as in the terminal UI.
    press(cx, window, "c");
    assert!(!dialog_open(cx, window));
    assert_eq!(oid_of_head(&repo), head);
    assert_eq!(repo.git(&["branch", "--show-current"]).trim(), main);

    // Checking out the branch that holds it, as the first answer does.
    run(cx, window, "git_prefix.edit_message");
    answer(cx, window, 0);
    wait_until(cx, "the branch checked out", |_| {
        repo.git(&["branch", "--show-current"]).trim() == "side"
    });
}

#[cfg(feature = "history-rewrite")]
#[gpui_kit::test]
fn modify_history_deeper_leaves_the_popup_for_the_workbench_from_this_commit(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    let head = oid_of_head(&repo);
    select(cx, &ws, head);
    run(cx, window, "git_prefix.amend");
    assert!(dialog_open(cx, window));
    // Alt+H is `reword.deeper`.
    press(cx, window, "alt-h");
    assert!(!dialog_open(cx, window), "the popup closed");
    assert!(
        ws.read_with(cx, |ws, _| ws.history_open()),
        "the workbench is open"
    );
    let since = ws.read_with(cx, |ws, cx| {
        ws.rewrite_view()
            .and_then(|v| match &v.read(cx).recipe().scope {
                gitpoulpi_core::domain::rewrite::Scope::CurrentBranch { since } => *since,
                _ => None,
            })
    });
    assert_eq!(
        since,
        Some(oid(&repo, "HEAD~1")),
        "from the commit and everything after it"
    );
    assert_eq!(oid_of_head(&repo), head, "nothing was rewritten");
}

#[gpui_kit::test]
fn the_popup_counts_the_summary_down_and_its_status_line_is_the_terminal_uis(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    run(cx, window, "git_prefix.edit_message");
    // The counter shows what is left of the 72 characters ("two" is 3), going negative past it.
    assert!(drawn(cx, window, "message-counter-69"));
    type_message(cx, window, "x");
    assert!(drawn(cx, window, "message-counter-71"));
    let long: &'static str = Box::leak("y".repeat(80).into_boxed_str());
    type_message(cx, window, long);
    assert!(drawn(cx, window, "message-counter--8"));
    // The status line starts as the keys hint (the title carries no hash).
    type_message(cx, window, "two, reworded");
    assert!(drawn(cx, window, "reword-keys"));
    // Esc on an edited message asks to discard; any other key takes the question back; a second Esc closes.
    press(cx, window, "escape");
    assert!(drawn(cx, window, "reword-discard"));
    assert!(dialog_open(cx, window));
    press(cx, window, "a");
    assert!(drawn(cx, window, "reword-keys"));
    press(cx, window, "escape");
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "the second Esc discards");
}

#[gpui_kit::test]
fn the_pushed_warning_is_the_first_row_of_the_popup(cx: &mut TestAppContext) {
    let (repo, _remote) = pushed();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    run(cx, window, "git_prefix.edit_message");
    let warning = bounds(cx, window, "reword-pushed");
    let counter = bounds(cx, window, "message-counter-69");
    assert!(
        warning.bottom() <= counter.top(),
        "the warning sits above the fields: {warning:?} {counter:?}"
    );
    // Esc backs out of the force-push confirmation first.
    type_message(cx, window, "two, reworded");
    press(cx, window, "ctrl-s");
    assert!(popup(cx).read_with(cx, |v, _| v.confirming()));
    press(cx, window, "escape");
    assert!(!popup(cx).read_with(cx, |v, _| v.confirming()));
    assert!(dialog_open(cx, window));
}

/// The terminal UI's reword window is movable (and resizable): a drag on its title bar moves it, the
/// message editor under the title keeps its own clicks.
#[gpui_kit::test]
fn dragging_the_title_bar_moves_the_reword_popup(cx: &mut TestAppContext) {
    use gpui_kit::{px, Point};
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
        v.run_until_parked();
    }
    select(cx, &ws, oid_of_head(&repo));
    run(cx, window, "git_prefix.edit_message");
    assert!(dialog_open(cx, window), "the popup is open");
    let before = bounds(cx, window, "dialog-0");
    let bar = bounds(cx, window, "dialog-bar-reword");
    let from = Point::new(bar.left() + px(120.0), bar.top() + px(10.0));
    let to = Point::new(from.x + px(100.0), from.y + px(70.0));
    crate::gesture_common::drag(cx, window, from, to);
    let after = bounds(cx, window, "dialog-0");
    assert_eq!(after.size, before.size);
    assert_eq!(after.left(), before.left() + px(100.0));
    assert_eq!(after.top(), before.top() + px(70.0));
    // Typing still reaches the editor where the popup was put.
    type_message(cx, window, "moved");
    assert!(dialog_open(cx, window));
}
