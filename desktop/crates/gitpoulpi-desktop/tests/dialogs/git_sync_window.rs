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
fn a_force_push_asks_first_and_only_a_yes_overwrites_the_remote(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    // Rewrite the pushed tip: a plain push would be refused.
    repo.git(&["commit", "-q", "--amend", "-m", "rewritten"]);
    let remote_before = remote_tip(&repo, "main");
    run(cx, window, "palette.force_push_with_lease");
    wait_until(cx, "the question", |cx| dialog_open(cx, window));
    // No answer is highlighted: Enter answers nothing.
    press(cx, window, "enter");
    assert!(dialog_open(cx, window));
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
    answer(cx, window, 0);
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

#[gpui_kit::test]
fn the_pull_options_list_the_modes_and_pull_all_branches(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.choose_pull_button_action");
    assert!(dialog_open(cx, window));
    let spec = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().choices.len());
    assert_eq!(spec, 5);
}
