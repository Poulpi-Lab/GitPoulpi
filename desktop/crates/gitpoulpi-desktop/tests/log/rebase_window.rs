//! Headless tests of the interactive-rebase popup on the real main window: opening it from the Log's selected
//! commit, the row actions by key, mouse and the keyboard twin of a drag, the autosquash preview, Reset, the
//! Reword row's message editor, Start (one undo entry), the refusals, and the rebase banner's Continue. Fixture
//! repositories and a temporary config directory; no network, no visible window.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_core::domain::RebaseAction;
use gitpoulpi_desktop::history::rebase::{self, RebaseView};
use gitpoulpi_desktop::history::reword;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// initial, one, two, three (HEAD).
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
        .commit_file("three.txt", "3\n", "three")
        .unwrap()
        .build()
}

fn view(cx: &mut TestAppContext) -> Entity<RebaseView> {
    cx.update(|cx| rebase::current(cx))
        .expect("the popup is open")
}

fn summaries(cx: &mut TestAppContext) -> Vec<String> {
    view(cx).read_with(cx, |v, _| v.rows().into_iter().map(|r| r.summary).collect())
}

fn actions(cx: &mut TestAppContext) -> Vec<RebaseAction> {
    view(cx).read_with(cx, |v, _| v.rows().into_iter().map(|r| r.action).collect())
}

/// Opens the popup on the commits after `base`.
fn open_popup(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    base: &str,
) -> commit_ops_common::Opened {
    let opened = open_log(cx, repo, 4);
    select(cx, &opened.1, oid(repo, base));
    run(
        cx,
        opened.0,
        "palette.interactive_rebase_from_selected_commit",
    );
    assert!(rebase_open(cx, opened.0), "the popup is open");
    opened
}

#[gpui_kit::test]
fn the_popup_lists_the_commits_after_the_selected_one_newest_first(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_popup(cx, &repo, "HEAD~3");
    assert_eq!(summaries(cx), ["three", "two", "one"]);
    assert_eq!(
        actions(cx),
        [RebaseAction::Pick, RebaseAction::Pick, RebaseAction::Pick]
    );
    // Esc closes it without changing anything.
    let before = oid_of_head(&repo);
    press(cx, window, "escape");
    assert!(!rebase_open(cx, window));
    assert_eq!(oid_of_head(&repo), before);
}

#[gpui_kit::test]
fn squash_by_key_folds_into_the_older_row_and_start_is_one_undo_entry(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_popup(cx, &repo, "HEAD~3");
    let before = oid_of_head(&repo);
    // `s` on the newest row folds "three" into "two": the older row becomes a Reword carrying both messages.
    press(cx, window, "s");
    assert_eq!(
        actions(cx),
        [
            RebaseAction::Squash,
            RebaseAction::Reword,
            RebaseAction::Pick
        ]
    );
    press(cx, window, "ctrl-s");
    assert!(!rebase_open(cx, window), "Start closes the popup");
    // The rebase has several steps: the last one writes the combined message.
    wait_until(cx, "the rebase", |_| {
        subjects(&repo).len() == 3 && repo.git(&["log", "-1", "--format=%B"]).contains("three")
    });
    assert_eq!(subjects(&repo), ["two", "one", "initial"]);
    undo(cx, window, &ws);
    wait_until(cx, "one undo took the whole rebase back", |_| {
        oid_of_head(&repo) == before
    });
}

#[gpui_kit::test]
fn drop_pick_and_fixup_keys_set_the_selected_row_and_the_arrows_move_the_selection(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, _ws) = open_popup(cx, &repo, "HEAD~3");
    press(cx, window, "d");
    assert_eq!(actions(cx)[0], RebaseAction::Drop);
    press(cx, window, "down");
    assert_eq!(view(cx).read_with(cx, |v, _| v.cursor()), 1);
    press(cx, window, "f");
    assert_eq!(actions(cx)[1], RebaseAction::Fixup);
    press(cx, window, "p");
    assert_eq!(actions(cx)[1], RebaseAction::Pick);
    // The oldest row has nothing below it to fold into: refused with a reason, nothing changes.
    press(cx, window, "down");
    press(cx, window, "s");
    assert_eq!(actions(cx)[2], RebaseAction::Pick);
    let why = view(cx).read_with(cx, |v, _| v.error().map(str::to_string));
    assert_eq!(
        why.as_deref(),
        Some(gitpoulpi_i18n::msg::rebase_ui::ERR_OLDEST.get())
    );
    // Reset puts everything back (Ctrl+R).
    press(cx, window, "ctrl-r");
    assert_eq!(actions(cx), [RebaseAction::Pick; 3]);
    assert!(!view(cx).read_with(cx, |v, _| v.is_edited()));
}

#[gpui_kit::test]
fn a_key_moves_a_row_like_a_drag_and_the_plan_is_replayed_in_that_order(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_popup(cx, &repo, "HEAD~3");
    let before = oid_of_head(&repo);
    // Alt+Down moves the selected (newest) row below "two".
    press(cx, window, "alt-down");
    assert_eq!(summaries(cx), ["two", "three", "one"]);
    // The mouse's drop of a row on another is the same move.
    view(cx).update(cx, |v, cx| v.move_row_to(1, 2, cx));
    assert_eq!(summaries(cx), ["two", "one", "three"]);
    press(cx, window, "alt-up");
    assert_eq!(summaries(cx), ["two", "three", "one"]);
    press(cx, window, "ctrl-s");
    // Mid-rebase HEAD sits on the base with fewer commits: the predicate must not slice past them.
    wait_until(cx, "the reordered history", |_| {
        let s = subjects(&repo);
        s.len() >= 3 && s[..3] == ["two", "three", "one"] && oid_of_head(&repo) != before
    });
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

#[gpui_kit::test]
fn autosquash_previews_the_fixup_under_its_target_and_runs_it(cx: &mut TestAppContext) {
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "alpha")
        .unwrap()
        .commit_file("b.txt", "b\n", "beta")
        .unwrap()
        .commit_file("c.txt", "c\n", "fixup! alpha")
        .unwrap()
        .build();
    let (window, ws) = open_popup(cx, &repo, "HEAD~3");
    let before = oid_of_head(&repo);
    assert_eq!(summaries(cx), ["fixup! alpha", "beta", "alpha"]);
    press(cx, window, "a");
    assert!(view(cx).read_with(cx, |v, _| v.autosquash()));
    // The fixup moved under its target and is a Fixup.
    assert_eq!(summaries(cx), ["beta", "fixup! alpha", "alpha"]);
    assert_eq!(
        actions(cx),
        [RebaseAction::Pick, RebaseAction::Fixup, RebaseAction::Pick]
    );
    press(cx, window, "ctrl-s");
    wait_until(cx, "the autosquashed history", |_| {
        subjects(&repo).len() == 3
    });
    assert_eq!(subjects(&repo), ["beta", "alpha", "initial"]);
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

#[gpui_kit::test]
fn reword_opens_the_message_editor_and_the_new_message_is_applied(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_popup(cx, &repo, "HEAD~3");
    let before = oid_of_head(&repo);
    // Enter on a row is the twin of a double click: Reword, with the message editor open.
    press(cx, window, "enter");
    assert!(view(cx).read_with(cx, |v, _| v.is_editing_message()));
    assert_eq!(actions(cx)[0], RebaseAction::Reword);
    // The editor is the Reword popup of the terminal UI, a dialog over the window (not a panel in the list).
    assert!(dialog_open(cx, window), "the message editor is a popup");
    cx.update_window(window, |_, w, cx| {
        let popup = reword::current(cx).expect("the Reword popup is open");
        popup.update(cx, |v, cx| {
            v.set_message("three reworded\n\nwith a body", w, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    // Ctrl+S takes the text into the row (not Start).
    press(cx, window, "ctrl-s");
    assert!(!view(cx).read_with(cx, |v, _| v.is_editing_message()));
    assert!(!dialog_open(cx, window), "the popup closed");
    assert!(rebase_open(cx, window), "Start was not sent");
    press(cx, window, "ctrl-s");
    wait_until(cx, "the reworded commit", |_| {
        subjects(&repo)[0] == "three reworded"
    });
    assert!(repo
        .git(&["log", "-1", "--format=%B"])
        .contains("with a body"));
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}

#[gpui_kit::test]
fn a_commit_that_is_not_on_the_branch_and_the_head_itself_refuse_with_a_reason(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 5);
    // A side-branch commit is not an ancestor of HEAD.
    select(cx, &ws, oid(&repo, "side~1"));
    run(
        cx,
        window,
        "palette.interactive_rebase_from_selected_commit",
    );
    assert!(!rebase_open(cx, window));
    let said = notice(cx, &ws);
    assert!(said.contains("not an ancestor"), "{said}");
    // HEAD itself: nothing after it, so Start has nothing to rebase.
    select(cx, &ws, oid(&repo, "HEAD"));
    run(
        cx,
        window,
        "palette.interactive_rebase_from_selected_commit",
    );
    assert!(rebase_open(cx, window));
    press(cx, window, "ctrl-s");
    assert!(rebase_open(cx, window), "an empty plan is not started");
    let why = view(cx).read_with(cx, |v, _| v.error().map(str::to_string));
    assert_eq!(
        why.as_deref(),
        Some(gitpoulpi_i18n::msg::rebase_ui::ERR_NOTHING.get())
    );
}

#[gpui_kit::test]
fn an_edit_row_stops_the_rebase_and_the_palettes_continue_finishes_it(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_popup(cx, &repo, "HEAD~3");
    // `e` on the second row ("two"): the rebase stops there to amend it.
    press(cx, window, "down");
    press(cx, window, "e");
    assert_eq!(actions(cx)[1], RebaseAction::Edit);
    press(cx, window, "ctrl-s");
    let git_dir = repo.root().join(".git");
    wait_until(cx, "the rebase stopped", |_| {
        git_dir.join("rebase-merge").exists()
    });
    wait_until(cx, "the banner", |cx| {
        ws.read_with(cx, |ws, cx| ws.banner_button_labels(cx).len() >= 2)
    });
    // `Rebase: Continue` from the palette finishes it.
    run(cx, window, "palette.rebase_continue");
    wait_until(cx, "the rebase finished", |_| {
        !git_dir.join("rebase-merge").exists()
    });
    assert_eq!(subjects(&repo), ["three", "two", "one", "initial"]);
}

#[gpui_kit::test]
fn the_reword_popup_of_a_row_asks_before_discarding_an_edit_like_the_terminal_ui(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, _ws) = open_popup(cx, &repo, "HEAD~3");
    press(cx, window, "enter");
    assert!(dialog_open(cx, window));
    // Untouched: Esc closes it at once.
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    assert!(!view(cx).read_with(cx, |v, _| v.is_editing_message()));
    // Edited: the first Esc asks, in the popup's status line; a second one discards.
    press(cx, window, "enter");
    assert!(dialog_open(cx, window));
    cx.update_window(window, |_, w, cx| {
        let popup = reword::current(cx).expect("the Reword popup is open");
        popup.update(cx, |v, cx| v.set_message("something else", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    press(cx, window, "escape");
    assert!(dialog_open(cx, window), "the first Esc only asks");
    let asking = cx.update(|cx| reword::current(cx)).unwrap();
    assert!(asking.read_with(cx, |v, _| v.discarding()));
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "the second Esc discards");
    assert!(!view(cx).read_with(cx, |v, _| v.is_editing_message()));
}

/// The popup's keys pressed one by one, as the terminal UI's (`rebase` context): each key and the plan it
/// leaves behind.
#[gpui_kit::test]
fn every_rebase_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::rebase_ui;
    use RebaseAction::{Drop, Edit, Fixup, Pick, Reword};
    let repo = linear();
    let (window, _ws) = open_popup(cx, &repo, "HEAD~3");
    type Want = (
        Option<[RebaseAction; 3]>,
        Option<[&'static str; 3]>,
        Option<&'static str>,
    );
    let none = (None, None, None);
    let steps: Vec<(&'static str, Want)> = vec![
        ("f", (Some([Fixup, Pick, Pick]), None, None)),
        ("down d", (Some([Fixup, Drop, Pick]), None, None)),
        ("down e", (Some([Fixup, Drop, Edit]), None, None)),
        // The oldest row has nothing below it to fold into.
        ("s", (None, None, Some(rebase_ui::ERR_OLDEST.get()))),
        ("ctrl-up", (None, Some(["three", "one", "two"]), None)),
        ("ctrl-down", (None, Some(["three", "two", "one"]), None)),
        ("alt-up", (None, Some(["three", "one", "two"]), None)),
        ("alt-down", (None, Some(["three", "two", "one"]), None)),
        (
            "ctrl-r",
            (
                Some([Pick, Pick, Pick]),
                Some(["three", "two", "one"]),
                None,
            ),
        ),
        ("d", none),
        ("p", none),
        ("r", (Some([Reword, Pick, Pick]), None, None)),
        ("escape", none),
        // The plan was edited: split asks for a second press.
        ("t", (None, None, Some(rebase_ui::SPLIT_CONFIRM.get()))),
    ];
    for (i, (keys, (acts, sums, error))) in steps.iter().enumerate() {
        press(cx, window, keys);
        if let Some(want) = acts {
            assert_eq!(actions(cx), want.to_vec(), "step {i} `{keys}`");
        }
        if let Some(want) = sums {
            assert_eq!(summaries(cx), want.to_vec(), "step {i} `{keys}`");
        }
        if let Some(want) = error {
            let got = view(cx).read_with(cx, |v, _| v.error().map(str::to_owned));
            assert_eq!(got.as_deref(), Some(*want), "step {i} `{keys}`");
        }
        match *keys {
            "r" => assert!(view(cx).read_with(cx, |v, _| v.is_editing_message())),
            "p" => assert_eq!(actions(cx)[0], Pick, "step {i}: p after d"),
            "d" => assert_eq!(actions(cx)[0], Drop, "step {i}"),
            _ => {}
        }
    }
    // `a` previews the autosquash and back.
    press(cx, window, "a");
    assert!(view(cx).read_with(cx, |v, _| v.autosquash()));
    press(cx, window, "a");
    assert!(!view(cx).read_with(cx, |v, _| v.autosquash()));
    assert!(rebase_open(cx, window));
}
