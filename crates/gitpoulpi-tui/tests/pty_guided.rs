//! Refusals with proposed actions in the real TUI (`gitpoulpi_link::guided`):
//! a refused action opens a question menu, the proposed action(s) plus
//! Cancel, and the chosen row does it. The delete of an unmerged branch
//! confirms with a warning naming the commits it loses. Driven through a
//! pty by `xtask::pty`; nothing is located by a hard-coded coordinate.

mod common;

use common::git_trimmed as git;
use common::git_try;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);
const SIDEBAR_RIGHT: u16 = 40;

fn launch(repo: &Path, session: &str, ready: &'static str) -> Terminal {
    let (term, config) = common::launch(repo)
        .session(session)
        .size(200, 50)
        .no_exit_pause()
        // The stale-lock case asks whether a git process runs; none of
        // this test's does.
        .env("GITPOULPI_TEST_GIT_RUNNING", "0")
        .ready_when("the fixture's log", move |s| s.contains(ready))
        .start();
    term.hold(config);
    term
}

fn palette(term: &mut Terminal, typed: &str, entry: &str) {
    term.send_keys("C-p").unwrap();
    term.send_text(typed).unwrap();
    term.wait_for("the palette entry", STEP, |s| s.contains(entry))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
}

/// Clicks `name` in the Refs sidebar (selects it).
fn click_sidebar(term: &mut Terminal, name: &str) {
    let screen = term
        .wait_for("the branch in the Refs sidebar", STEP, |s| {
            s.find_all(name).into_iter().any(|(c, _)| c < SIDEBAR_RIGHT)
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (col, row) = screen
        .find_all(name)
        .into_iter()
        .find(|(c, _)| *c < SIDEBAR_RIGHT)
        .unwrap();
    term.click(col + 1, row).unwrap();
}

fn choose(term: &mut Terminal, row_text: &str) {
    let screen = term
        .wait_for("the question row", STEP, |s| s.contains(row_text))
        .unwrap_or_else(|e| panic!("{e}"));
    let (col, row) = screen.find(row_text).unwrap();
    term.click(col + 1, row).unwrap();
}

#[test]
fn deleting_an_unmerged_branch_warns_with_the_commit_count() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base commit")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("b.txt", "b\n", "topic one")
        .unwrap()
        .commit_file("c.txt", "c\n", "topic two")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let mut term = launch(repo.root(), "pty-guided-delete", "base commit");
    click_sidebar(&mut term, "topic");
    palette(
        &mut term,
        "Delete Selected Branch or",
        "Delete Selected Branch or Tag",
    );
    term.wait_for("the warning", STEP, |s| {
        s.contains("Delete branch 'topic'?") && s.contains("2 commits are in neither")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(!git(repo.root(), &["branch", "--list", "topic"]).is_empty());
    term.send_keys("y").unwrap();
    term.wait_for("the branch gone", STEP, |_| {
        git_try(repo.root(), &["branch", "--list", "topic"]).is_some_and(|l| l.is_empty())
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

fn diverged() -> FixtureRepo {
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

#[test]
fn a_fast_forward_only_pull_on_diverged_history_proposes_merge_or_rebase() {
    let repo = diverged();
    let mut term = launch(repo.root(), "pty-guided-pull", "local work");
    palette(
        &mut term,
        "Pull (fast-forward only",
        "Git: Pull (fast-forward only)",
    );
    term.wait_for("the question", STEP, |s| {
        s.contains("main and origin/main have diverged")
            && s.contains("Merge origin/main into main")
            && s.contains("Rebase main onto origin/main")
            && s.contains("Cancel")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    choose(&mut term, "Merge origin/main into main");
    term.wait_for("the merge made", STEP, |_| {
        git_try(repo.root(), &["rev-parse", "-q", "--verify", "HEAD^2"]).is_some()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_push_from_a_detached_head_proposes_a_branch_here() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .build();
    repo.git(&["checkout", "--detach", "HEAD"]);
    let mut term = launch(repo.root(), "pty-guided-detached", "base commit");
    palette(&mut term, "Git: Push", "Git: Push");
    term.wait_for("the question", STEP, |s| {
        s.contains("is detached") && s.contains("Create a branch here...") && s.contains("Cancel")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    choose(&mut term, "Create a branch here...");
    term.wait_for("the name box", STEP, |s| s.contains("enter branch name"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_text("rescue").unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("the branch checked out", STEP, |_| {
        git_try(repo.root(), &["rev-parse", "--abbrev-ref", "HEAD"]).as_deref() == Some("rescue")
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_checkout_during_a_merge_proposes_to_abort_it_first() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "base\n", "base commit")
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
    let mut term = launch(repo.root(), "pty-guided-op", "ours");
    click_sidebar(&mut term, "side");
    palette(
        &mut term,
        "Check Out Selected",
        "Refs: Check Out Selected Ref",
    );
    term.wait_for("the question", STEP, |s| {
        s.contains("in progress") && s.contains("Abort it, then go on") && s.contains("Cancel")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        git(repo.root(), &["rev-parse", "--abbrev-ref", "HEAD"]),
        "main"
    );
    choose(&mut term, "Abort it, then go on");
    term.wait_for("side checked out, no merge", STEP, |_| {
        git_try(repo.root(), &["rev-parse", "--abbrev-ref", "HEAD"]).as_deref() == Some("side")
            && !repo.root().join(".git/MERGE_HEAD").exists()
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn an_existing_tag_name_proposes_to_move_the_tag() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "first commit")
        .unwrap()
        .tag("v1")
        .unwrap()
        .commit_file("a.txt", "2\n", "second commit")
        .unwrap()
        .build();
    let head = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let mut term = launch(repo.root(), "pty-guided-tag", "second commit");
    palette(&mut term, "New Tag at HEAD", "Git: New Tag at HEAD...");
    term.wait_for("the name box", STEP, |s| s.contains("enter tag name"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_text("v1").unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("the question", STEP, |s| {
        s.contains("v1 already exists") && s.contains("Move tag v1 here") && s.contains("Cancel")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    choose(&mut term, "Move tag v1 here");
    term.wait_for("the tag moved", STEP, |_| {
        git_try(repo.root(), &["rev-parse", "v1^{commit}"]).is_some_and(|t| t.trim() == head)
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_stale_lock_that_blocks_an_action_is_offered_for_removal() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base commit")
        .unwrap()
        .build();
    let lock = repo.root().join(".git").join("index.lock");
    let mut term = launch(repo.root(), "pty-guided-lock", "base commit");
    std::fs::write(repo.root().join("a.txt"), "2\n").unwrap();
    // A fresh lock: too young for the stuck-state strip, so only the
    // guided question offers to remove it.
    std::fs::write(&lock, "").unwrap();
    palette(&mut term, "Stage All Changes", "Git: Stage All Changes");
    term.wait_for("the question", STEP, |s| {
        s.contains("index.lock behind") && s.contains("Remove the lock") && s.contains("Cancel")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(lock.exists());
    choose(&mut term, "Remove the lock");
    term.wait_for("the lock gone", STEP, |_| !lock.exists())
        .unwrap_or_else(|e| panic!("{e}"));
}
