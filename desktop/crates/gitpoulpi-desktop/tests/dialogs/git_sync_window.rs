//! Headless tests of the pull and push variants on the real main window, against a local bare remote: a
//! pull in one mode, Pull all branches, Push to a chosen remote, Force push with lease (it asks first),
//! the grouped push to every target, and Refresh all. Each mutation is one undo entry where it is
//! journaled.

use crate::refs_ops_common;

use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::TestAppContext;
use refs_ops_common::*;

fn remote_tip(repo: &FixtureRepo, branch: &str) -> String {
    repo.git(&["ls-remote", "origin", &format!("refs/heads/{branch}")])
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

fn local_tip(repo: &FixtureRepo, rev: &str) -> String {
    repo.git(&["rev-parse", rev]).trim().to_string()
}

fn commit_more(repo: &FixtureRepo, file: &str) {
    std::fs::write(repo.root().join(file), "x\n").unwrap();
    repo.git(&["add", file]);
    repo.git(&["commit", "-q", "-m", "more"]);
}

#[gpui_kit::test]
fn pull_with_a_mode_pulls_the_checked_out_branch_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let before = local_tip(&repo, "main");
    repo.push_from_elsewhere("main", "from elsewhere");
    run(cx, window, "palette.pull_with_mode_rebase");
    wait_until(cx, "pulled", |_| {
        repo.git(&["log", "-1", "--format=%s", "main"]).trim() == "from elsewhere"
    });
    undo(cx, window, &ws);
    wait_until(cx, "the pull undone", |_| {
        local_tip(&repo, "main") == before
    });
}

#[gpui_kit::test]
fn pull_all_branches_pulls_the_checked_out_branch_and_is_one_undo_entry(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let before = local_tip(&repo, "main");
    repo.push_from_elsewhere("main", "main from elsewhere");
    run(cx, window, "git_prefix.pull_all_branches");
    wait_until(cx, "main pulled", |_| {
        repo.git(&["log", "-1", "--format=%s", "main"]).trim() == "main from elsewhere"
    });
    undo(cx, window, &ws);
    wait_until(cx, "the pull undone", |_| {
        local_tip(&repo, "main") == before
    });
}

#[gpui_kit::test]
fn pull_all_branches_asks_about_a_behind_branch_checked_out_in_another_worktree(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::branch_sync as m;
    let repo = repo();
    repo.git(&["branch", "--set-upstream-to=origin/topic", "topic"]);
    let wt = tempfile::tempdir().unwrap();
    let wt_path = wt.path().join("topic-wt");
    repo.git(&["worktree", "add", wt_path.to_str().unwrap(), "topic"]);
    repo.push_from_elsewhere("topic", "topic from elsewhere");
    repo.git(&["fetch", "origin"]);
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "git_prefix.pull_all_branches");
    wait_until(cx, "the question", |cx| dialog_open(cx, window));
    let q = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap();
    let (title, lines, labels, selected) = q.read_with(cx, |q, _| {
        (
            q.spec().title.clone(),
            q.spec().lines.clone(),
            q.spec()
                .choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
            q.highlighted(),
        )
    });
    assert_eq!(title, m::DLG_TITLE.get());
    assert_eq!(lines[0], m::DLG_QUESTION.get());
    assert!(
        lines
            .iter()
            .any(|l| l.contains("topic") && l.contains("topic-wt")),
        "{lines:?}"
    );
    assert_eq!(
        labels,
        vec![m::OPT_UPDATE.get(), m::OPT_SKIP.get(), m::OPT_CANCEL.get()]
    );
    assert_eq!(selected, Some(0), "row 1 is preselected");
    // Update those worktrees too: the other worktree is fast-forwarded in its own folder.
    answer(cx, window, 0);
    wait_until(cx, "the other worktree updated", |_| {
        repo.git(&["-C", wt_path.to_str().unwrap(), "log", "-1", "--format=%s"])
            .trim()
            == "topic from elsewhere"
    });
}

#[gpui_kit::test]
fn push_to_remote_asks_which_remote_and_pushes_there(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    commit_more(&repo, "m.txt");
    assert_ne!(remote_tip(&repo, "main"), local_tip(&repo, "main"));
    run(cx, window, "palette.push_to_remote");
    wait_until(cx, "the remotes", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "pushed", |_| {
        remote_tip(&repo, "main") == local_tip(&repo, "main")
    });
}

#[gpui_kit::test]
fn a_force_push_asks_first_and_enter_confirms_as_the_terminal_uis_confirm_box(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    // Rewrite the pushed tip: a plain push would be refused.
    repo.git(&["commit", "-q", "--amend", "-m", "rewritten"]);
    let remote_before = remote_tip(&repo, "main");
    run(cx, window, "palette.force_push_with_lease");
    wait_until(cx, "the question", |cx| dialog_open(cx, window));
    // The terminal UI's Confirm box: Cancel pushes nothing, Enter (or y) force pushes.
    answer(cx, window, 1);
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(
        remote_tip(&repo, "main"),
        remote_before,
        "Cancel pushes nothing"
    );
    run(cx, window, "palette.force_push_with_lease");
    wait_until(cx, "the question", |cx| dialog_open(cx, window));
    press(cx, window, "enter");
    wait_until(cx, "force pushed", |_| {
        remote_tip(&repo, "main") == local_tip(&repo, "main")
    });
}

#[gpui_kit::test]
fn push_to_all_targets_runs_the_plan_for_the_branch(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    commit_more(&repo, "all.txt");
    run(cx, window, "palette.push_to_all_targets");
    wait_until(cx, "pushed to the target", |_| {
        remote_tip(&repo, "main") == local_tip(&repo, "main")
    });
}

#[gpui_kit::test]
fn refresh_all_fetches_every_remote(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    repo.push_from_elsewhere("main", "from elsewhere");
    run(cx, window, "global.refresh_all");
    wait_until(cx, "fetched", |_| {
        repo.git(&["log", "-1", "--format=%s", "origin/main"])
            .trim()
            == "from elsewhere"
    });
}

/// The palette's Git: Pull Options... is the terminal UI's `ChoosePullButtonAction`: the Pull button's own
/// dropdown (Fetch All, the modes, Pull all branches), hanging from the Pull button, not a question box.
#[gpui_kit::test]
fn the_pull_options_open_the_pull_dropdown_at_the_pull_button(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    draw_frames(cx, window);
    run(cx, window, "palette.choose_pull_button_action");
    draw_frames(cx, window);
    assert!(!dialog_open(cx, window), "a menu, not a question");
    let button = crate::gesture_common::bounds(cx, window, "tb-pull");
    let first = crate::gesture_common::bounds(cx, window, "tb-pull-row-0");
    let last = crate::gesture_common::bounds(cx, window, "tb-pull-row-7");
    assert!(
        (first.left() - button.left()).abs() < gpui_kit::px(16.0),
        "hangs from the Pull button: {first:?} / {button:?}"
    );
    assert!(
        last.bottom() <= button.top() + gpui_kit::px(1.0),
        "above the bottom toolbar: {last:?} / {button:?}"
    );
}
