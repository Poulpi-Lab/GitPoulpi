//! Refusals with proposed actions (`gitpoulpi_link::guided`), asked as the terminal UI asks them
//! (`pty_guided.rs`): the question menu at the Push button, a row per proposed action, then Cancel. Driven
//! with real gestures (right clicks, menu rows, toolbar buttons, the keyboard in the name boxes); each
//! choice runs the action the link built, and Cancel changes nothing.

use crate::gesture_common::{centre, click_at, refs_row_centre, right_click_at, settle};
use crate::refs_ops_common::{
    click_question_row, dialog_open, draw_frames, frames, has_branch, head, name_inline,
    open_waiting, press, question_menu, question_title, wait_until, Opened,
};

use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_i18n::msg::guided as g;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext};

const NO_MODS: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};

fn rev(repo: &FixtureRepo, what: &str) -> String {
    repo.git(&["rev-parse", what]).trim().to_string()
}

/// Clicks the row of the open menu (`prefix-row-<ix>`) whose label `pick` chooses, where it was drawn.
fn click_menu_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    labels: &[String],
    prefix: &str,
    pick: impl Fn(&str) -> bool,
) {
    let ix = labels
        .iter()
        .position(|l| pick(l))
        .unwrap_or_else(|| panic!("no such row in {labels:?}"));
    frames(cx, window, 3);
    let at = centre(cx, window, &format!("{prefix}-row-{ix}"));
    click_at(cx, window, at, NO_MODS);
}

/// Right click on a branch of the Refs pane's LOCAL section, then the menu row `pick` chooses.
fn branch_menu(
    cx: &mut TestAppContext,
    (window, ws): &Opened,
    branch: &str,
    pick: impl Fn(&str) -> bool,
) {
    let at = refs_row_centre(cx, *window, ws, SectionKind::Local, branch);
    right_click_at(cx, *window, at);
    let labels = ws
        .read_with(cx, |ws, cx| ws.ref_menu().map(|m| m.read(cx).labels()))
        .expect("the branch menu opens");
    click_menu_row(cx, *window, &labels, "ref-menu", pick);
}

/// A button of the confirmation box, clicked where it was drawn.
fn click_choice(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) {
    frames(cx, window, 3);
    let at = centre(cx, window, &format!("choice-{ix}"));
    click_at(cx, window, at, NO_MODS);
}

fn wait_question(cx: &mut TestAppContext, (_, ws): &Opened) -> (String, Vec<String>) {
    wait_until(cx, "the question", |cx| question_menu(cx, ws).is_some());
    question_menu(cx, ws).unwrap()
}

#[gpui_kit::test]
fn deleting_a_branch_with_commits_found_nowhere_else_warns_with_their_count(
    cx: &mut TestAppContext,
) {
    let repo = crate::refs_ops_common::repo();
    repo.git(&["checkout", "-q", "-b", "lost"]);
    std::fs::write(repo.root().join("lost.txt"), "l\n").unwrap();
    repo.git(&["add", "lost.txt"]);
    repo.git(&["commit", "-q", "-m", "only here"]);
    repo.git(&["checkout", "-q", "main"]);
    let opened = open_waiting(cx, &repo, "lost");
    let window = opened.0;
    let delete = |l: &str| l.contains("Delete lost");
    branch_menu(cx, &opened, "lost", delete);
    wait_until(cx, "the confirmation", |cx| dialog_open(cx, window));
    assert_eq!(question_title(cx), g::delete_unmerged(1, "lost"));
    // Cancel keeps the branch.
    click_choice(cx, window, 1);
    assert!(!dialog_open(cx, window));
    assert!(has_branch(&repo, "lost"), "Cancel deletes nothing");
    branch_menu(cx, &opened, "lost", delete);
    wait_until(cx, "the confirmation again", |cx| dialog_open(cx, window));
    click_choice(cx, window, 0);
    wait_until(cx, "lost deleted", |_| !has_branch(&repo, "lost"));
}

fn diverged() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .commit_file("local.txt", "l\n", "local work")
        .unwrap()
        .build();
    repo.push_from_elsewhere("main", "remote work");
    repo
}

#[gpui_kit::test]
fn a_fast_forward_only_pull_on_diverged_history_proposes_merge_or_rebase(cx: &mut TestAppContext) {
    let repo = diverged();
    let opened = open_waiting(cx, &repo, "main");
    let (window, ws) = (opened.0, opened.1.clone());
    settle(cx, window);
    let at = centre(cx, window, "tb-pull-arrow");
    click_at(cx, window, at, NO_MODS);
    let labels = ws
        .read_with(cx, |ws, cx| ws.ref_menu().map(|m| m.read(cx).labels()))
        .expect("the Pull menu opens");
    let ff_only = gitpoulpi_i18n::msg::remotes::PULL_FF_ONLY.get();
    click_menu_row(cx, window, &labels, "tb-pull", |l| l.ends_with(ff_only));
    let (title, rows) = wait_question(cx, &opened);
    assert_eq!(title, g::diverged_pull("main", "origin/main"));
    let (merge, rebase) = (
        g::choice_merge("origin/main", "main"),
        g::choice_rebase("main", "origin/main"),
    );
    assert!(rows.contains(&merge) && rows.contains(&rebase), "{rows:?}");
    assert_eq!(
        rows.last().map(String::as_str),
        Some(gitpoulpi_i18n::msg::dialog::CANCEL.get())
    );
    let local = rev(&repo, "HEAD");
    click_question_row(cx, window, &ws, &rebase);
    wait_until(cx, "main rebased onto origin/main", |_| {
        repo.try_git(&["merge-base", "--is-ancestor", "origin/main", "HEAD"])
            .is_some()
            && rev(&repo, "HEAD") != local
    });
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]).trim(),
        "local work",
        "the local commit replayed on top"
    );
    assert!(
        repo.try_git(&["rev-parse", "-q", "--verify", "HEAD^2"])
            .is_none(),
        "a rebase, no merge commit"
    );
}

#[gpui_kit::test]
fn a_push_from_a_detached_head_proposes_a_branch_here(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .build();
    repo.git(&["checkout", "-q", "--detach", "HEAD"]);
    let opened = open_waiting(cx, &repo, "main");
    let (window, ws) = (opened.0, opened.1.clone());
    settle(cx, window);
    let at = centre(cx, window, "tb-push");
    click_at(cx, window, at, NO_MODS);
    let (title, rows) = wait_question(cx, &opened);
    assert_eq!(title, g::DETACHED_PUSH.get());
    assert!(
        rows.iter().any(|r| r == g::CHOICE_CREATE_BRANCH.get()),
        "{rows:?}"
    );
    click_question_row(cx, window, &ws, g::CHOICE_CREATE_BRANCH.get());
    wait_until(cx, "the name box", |cx| dialog_open(cx, window));
    draw_frames(cx, window);
    cx.simulate_input(window, "rescue");
    draw_frames(cx, window);
    press(cx, window, "enter");
    wait_until(cx, "rescue checked out", |_| head(&repo) == "rescue");
}

#[gpui_kit::test]
fn a_checkout_during_a_merge_proposes_to_abort_it_first_and_cancel_changes_nothing(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "base\n", "base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .branch("other")
        .unwrap()
        .checkout("other")
        .unwrap()
        .commit_file("a.txt", "theirs\n", "theirs")
        .unwrap()
        .checkout("main")
        .unwrap()
        .commit_file("a.txt", "ours\n", "ours")
        .unwrap()
        .branch("side")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let _ = repo.try_git(&["merge", "other"]);
    let merging = repo.root().join(".git/MERGE_HEAD");
    assert!(merging.exists(), "the fixture stops in a merge");
    let opened = open_waiting(cx, &repo, "side");
    let (window, ws) = (opened.0, opened.1.clone());
    let check_out = |l: &str| l.contains("Check out");
    branch_menu(cx, &opened, "side", check_out);
    let (title, rows) = wait_question(cx, &opened);
    assert_eq!(title, g::IN_PROGRESS_MERGE.get());
    assert!(
        rows.iter().any(|r| r == g::CHOICE_COMMIT_FINISH.get())
            && rows.iter().any(|r| r == g::CHOICE_ABORT_THEN.get()),
        "{rows:?}"
    );
    // Cancel: still merging, still on main.
    click_question_row(cx, window, &ws, gitpoulpi_i18n::msg::dialog::CANCEL.get());
    assert!(
        question_menu(cx, &ws).is_none(),
        "Cancel closes the question"
    );
    frames(cx, window, 3);
    assert_eq!(head(&repo), "main");
    assert!(merging.exists(), "Cancel aborts nothing");

    branch_menu(cx, &opened, "side", check_out);
    wait_question(cx, &opened);
    click_question_row(cx, window, &ws, g::CHOICE_ABORT_THEN.get());
    wait_until(cx, "the merge aborted, then side checked out", |_| {
        head(&repo) == "side" && !merging.exists()
    });
}

#[gpui_kit::test]
fn an_existing_tag_name_proposes_to_move_the_tag(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "first commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .tag("v1")
        .unwrap()
        .commit_file("a.txt", "2\n", "second commit")
        .unwrap()
        .build();
    let tip = rev(&repo, "HEAD");
    let opened = open_waiting(cx, &repo, "main");
    let (window, ws) = (opened.0, opened.1.clone());
    let tip_oid = gitpoulpi_core::domain::Oid::from_hex(&tip).unwrap();
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(tip_oid).is_some())
    });
    let ix = ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(tip_oid).unwrap());
    settle(cx, window);
    let at = centre(cx, window, &format!("log-row-{ix}"));
    right_click_at(cx, window, at);
    let labels = ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).menu().unwrap().read(cx).labels()
    });
    // "Create tag here...", by its row (the arrows step over the rules).
    let here = gitpoulpi_i18n::msg::menu_log::CREATE_TAG_HERE.get();
    let steps = labels.iter().position(|l| l == here).unwrap();
    for _ in 0..steps {
        press(cx, window, "down");
    }
    press(cx, window, "enter");
    assert!(
        crate::refs_ops_common::inline_open(cx, &ws),
        "the name box on the row"
    );
    name_inline(cx, window, "v1");
    let (title, rows) = wait_question(cx, &opened);
    assert_eq!(title, g::tag_exists("v1"));
    assert!(rows.contains(&g::choice_move_tag("v1")), "{rows:?}");
    click_question_row(cx, window, &ws, &g::choice_move_tag("v1"));
    wait_until(cx, "v1 moved to the tip", |_| {
        rev(&repo, "v1^{commit}") == tip
    });
}

#[gpui_kit::test]
fn a_hard_reset_with_local_changes_offers_to_stash_them_first(cx: &mut TestAppContext) {
    let repo = crate::refs_ops_common::repo();
    // Changed before the window opens: the WIP row is there from the first load and moves no row later.
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    let opened = open_waiting(cx, &repo, "topic");
    let (window, ws) = (opened.0, opened.1.clone());
    let base = rev(&repo, "HEAD~1");
    let base_oid = gitpoulpi_core::domain::Oid::from_hex(&base).unwrap();
    let reset_hard = |cx: &mut TestAppContext| {
        // The WIP row drawn first: it moves every row under it by one.
        wait_until(cx, "the Log with its WIP row", |cx| {
            ws.read_with(cx, |ws, cx| {
                let log = ws.log.read(cx);
                log.has_wip_row() && log.row_of(base_oid).is_some()
            })
        });
        let ix = ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(base_oid).unwrap());
        settle(cx, window);
        let at = centre(cx, window, &format!("log-row-{ix}"));
        right_click_at(cx, window, at);
        settle(cx, window);
        // Reset ... > Hard, by its rows.
        let labels = ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().unwrap().read(cx).labels()
        });
        let reset = gitpoulpi_i18n::msg::menu_log::reset_to("main");
        let steps = labels.iter().position(|l| *l == reset).unwrap();
        for _ in 0..steps {
            press(cx, window, "down");
        }
        press(cx, window, "right");
        press(cx, window, "end enter");
    };
    reset_hard(cx);
    let (title, rows) = wait_question(cx, &opened);
    assert_eq!(title, g::RESET_DIRTY.get());
    assert!(
        rows.iter().any(|r| r == g::CHOICE_STASH_RESET.get())
            && rows.iter().any(|r| r == g::CHOICE_RESET_DISCARD.get()),
        "{rows:?}"
    );
    let tip = rev(&repo, "HEAD");
    click_question_row(cx, window, &ws, g::CHOICE_STASH_RESET.get());
    wait_until(cx, "stashed, then reset", |_| rev(&repo, "HEAD") == base);
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "the changes kept"
    );
    assert!(
        !repo.root().join("a.txt").exists(),
        "the reset took the tree to the base commit"
    );
    assert_ne!(tip, base);
}
