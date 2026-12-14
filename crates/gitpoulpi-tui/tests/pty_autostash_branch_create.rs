//! Creating a branch (and checking it out) on a dirty tree in the real TUI:
//! the checkout is blocked by the local change, so the auto-stash dialog
//! opens (`general.auto_stash = ask`, the default) instead of git's error,
//! and its yes stashes, creates, checks out and pops on the new branch.
//! Same rules as `pty_ui.rs`: fixture repositories, temp config dirs,
//! nothing located by a hard-coded coordinate.

mod common;

use common::git_try;
use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

const STEP: Duration = Duration::from_secs(30);

/// `main`: "base commit", then "head edit" (line 1). The working tree edits
/// line 5, so checking out a branch at the base commit is blocked and the
/// stash pops cleanly there.
fn fixture() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n2\n3\n4\n5\n", "base commit")
        .unwrap()
        .commit_file("a.txt", "1 head\n2\n3\n4\n5\n", "head edit")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "1 head\n2\n3\n4\n5 local\n").unwrap();
    repo
}

#[test]
fn creating_a_branch_on_a_dirty_tree_asks_then_stashes_creates_checks_out_and_pops() {
    let repo = fixture();
    let (mut term, _config) = common::launch(repo.root())
        .session("pty-autostash-branch-create")
        .size(200, 50)
        .ready_when("the fixture's log", |s| {
            s.contains("head edit") && s.contains("base commit")
        })
        .start();

    // The base commit's menu: Create branch here (created and checked out).
    let mut opened = false;
    for _ in 0..20 {
        let (col, row) = term.wait_for_text("base commit", STEP).unwrap();
        term.right_click(col + 1, row).unwrap();
        if term
            .wait_for("the commit's menu", Duration::from_secs(2), |s| {
                s.contains("Create branch here...")
            })
            .is_ok()
        {
            opened = true;
            break;
        }
    }
    assert!(opened, "no commit menu:\n{}", term.text());
    let (col, row) = term.screen().find("Create branch here...").unwrap();
    term.click(col + 1, row).unwrap();
    term.wait_for("the branch-name prompt", STEP, |s| {
        !s.contains("Create branch here...")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_text("topic-dirty").unwrap();
    term.wait_for_text("topic-dirty", STEP).unwrap();
    term.send_keys("Enter").unwrap();

    // The dialog, not git's "would be overwritten by checkout".
    let screen = term
        .wait_for("the auto-stash dialog", STEP, |s| {
            s.contains("Local changes block the checkout")
                && s.contains("Stash changes and continue")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(
        git_try(repo.root(), &["rev-parse", "--abbrev-ref", "HEAD"]).as_deref(),
        Some("main"),
        "nothing happened before the answer"
    );
    assert_eq!(
        git_try(repo.root(), &["branch", "--list", "topic-dirty"]).as_deref(),
        Some(""),
        "no half-created branch"
    );

    let (col, row) = screen.find("Stash changes and continue").unwrap();
    term.click(col + 1, row).unwrap();
    term.wait_for(
        "topic-dirty checked out with the edit popped back",
        STEP,
        |s| {
            !s.contains("Local changes block the checkout")
                && git_try(repo.root(), &["rev-parse", "--abbrev-ref", "HEAD"]).as_deref()
                    == Some("topic-dirty")
                && git_try(repo.root(), &["stash", "list"]).is_some_and(|l| l.is_empty())
        },
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1\n2\n3\n4\n5 local\n",
        "the base commit's file with the local edit on top"
    );
    term.stop().unwrap();
}
