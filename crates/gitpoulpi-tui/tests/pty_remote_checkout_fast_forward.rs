//! Double click (or `Enter`) on a remote-tracking branch whose local branch
//! exists lands on the commit that was clicked, driven through a pty by
//! `xtask::pty` -- the real binary, the real daemon, real `git`.
//!
//! The fixture: `main` at `base commit`; `feature` tracks `origin/feature`,
//! which is two commits ahead of it (`remote one`, `remote two`, both
//! editing line 1 of `a.txt`). The variants make `feature` diverge, or the
//! working tree dirty. Same rules as `pty_ui.rs`: temp config dirs and
//! fixture repositories, nothing located by a hard-coded coordinate.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Color, Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const SIDEBAR_RIGHT: u16 = 40;
/// `SELECTION_BG` in `gitpoulpi_tui`.
const SELECTION_BG: Color = Color::Rgb(52, 58, 90);

fn try_git(repo: &FixtureRepo, args: &[&str]) -> Option<String> {
    common::git_try(repo.root(), args)
}

fn fixture() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n2\n3\n4\n5\n", "base commit")
        .unwrap()
        .build();
    repo.git(&["branch", "feature"]);
    repo.git(&["checkout", "-q", "-b", "tmp"]);
    for (text, message) in [
        ("1 one\n2\n3\n4\n5\n", "remote one"),
        ("1 two\n2\n3\n4\n5\n", "remote two"),
    ] {
        std::fs::write(repo.root().join("a.txt"), text).unwrap();
        repo.git(&["commit", "-q", "-am", message]);
    }
    repo.git(&["update-ref", "refs/remotes/origin/feature", "tmp"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "tmp"]);
    repo.git(&["remote", "add", "origin", "../nowhere-origin"]);
    repo.git(&["branch", "--set-upstream-to=origin/feature", "feature"]);
    repo
}

/// `feature` has a commit of its own: it and `origin/feature` diverged.
fn diverge(repo: &FixtureRepo) {
    repo.git(&["checkout", "-q", "feature"]);
    std::fs::write(repo.root().join("b.txt"), "mine\n").unwrap();
    repo.git(&["add", "b.txt"]);
    repo.git(&["commit", "-q", "-m", "local work"]);
    repo.git(&["checkout", "-q", "main"]);
}

fn head(repo: &FixtureRepo) -> String {
    repo.git(&["symbolic-ref", "--short", "HEAD"])
}

fn launch(repo: &FixtureRepo, session: &str, config_toml: &str) -> (Terminal, tempfile::TempDir) {
    common::launch(repo.root())
        .session(session)
        .config(config_toml)
        .size(200, 50)
        .ready_when("the fixture's log and its REMOTE tree", |s| {
            s.contains("remote two") && s.contains("base commit") && s.contains("origin")
        })
        .start()
}

/// The `feature` leaf under the REMOTE header (the LOCAL one is above it).
fn remote_feature(screen: &Screen) -> Option<(u16, u16)> {
    let header = screen
        .find_all("REMOTE (")
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT)?
        .1;
    screen
        .find_all("feature")
        .into_iter()
        .filter(|(col, row)| *col < SIDEBAR_RIGHT && *row > header)
        .min_by_key(|(_, row)| *row)
}

fn expect_remote_feature(term: &Terminal) -> (u16, u16) {
    let screen = term
        .wait_for("origin/feature in the REMOTE section", STEP, |s| {
            remote_feature(s).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    remote_feature(&screen).expect("just waited for it")
}

fn wait_for_head(repo: &FixtureRepo, term: &Terminal, branch: &str) {
    term.wait_for(&format!("{branch} checked out"), STEP, |_| {
        try_git(repo, &["symbolic-ref", "--short", "HEAD"]).is_some_and(|h| h == branch)
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

fn at_remote_tip(repo: &FixtureRepo) -> bool {
    try_git(repo, &["rev-parse", "feature"]).is_some_and(|tip| {
        try_git(repo, &["rev-parse", "origin/feature"]) == Some(tip.clone())
            && try_git(repo, &["rev-parse", "HEAD"]) == Some(tip)
    })
}

/// The owner's request: from `main`, double-clicking `origin/feature`
/// (two commits ahead of `feature`) ends on `feature` at `origin/feature`'s
/// commit, with the status line saying what happened.
#[test]
fn double_clicking_a_remote_branch_ahead_of_its_local_one_checks_out_and_fast_forwards() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-rcff-click", "");
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    term.wait_for("on feature at origin/feature", STEP, |_| {
        head(&repo) == "feature" && at_remote_tip(&repo)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.wait_for("the status line", STEP, |s| {
        s.contains("fast-forwarded it to origin/feature (2 commits)")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1 two\n2\n3\n4\n5\n"
    );
}

/// `Enter` on the selected row is the keyboard's double click.
#[test]
fn enter_on_the_remote_branch_does_the_same() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-rcff-enter", "");
    let (col, row) = expect_remote_feature(&term);
    term.click(col + 1, row).unwrap();
    term.wait_for("the row selected", STEP, |s| {
        s.cell(col, row).is_some_and(|c| c.bg == SELECTION_BG)
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    term.wait_for("on feature at origin/feature", STEP, |_| {
        head(&repo) == "feature" && at_remote_tip(&repo)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// Already on the local branch: it is only fast-forwarded.
#[test]
fn already_on_the_local_branch_only_fast_forwards_it() {
    let repo = fixture();
    repo.git(&["checkout", "-q", "feature"]);
    let (mut term, _config) = launch(&repo, "pty-rcff-on", "");
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    term.wait_for("feature fast-forwarded", STEP, |_| at_remote_tip(&repo))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.wait_for("the status line", STEP, |s| {
        s.contains("fast-forwarded feature to origin/feature")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(head(&repo), "feature");
}

/// One double click is one journal entry: one Ctrl+Z goes back to `main`
/// and puts `feature` where it was.
#[test]
fn one_undo_takes_back_the_checkout_and_the_fast_forward() {
    let repo = fixture();
    let old_feature = repo.git(&["rev-parse", "feature"]);
    let (mut term, _config) = launch(&repo, "pty-rcff-undo", "");
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    term.wait_for("on feature at origin/feature", STEP, |_| {
        head(&repo) == "feature" && at_remote_tip(&repo)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // The daemon journals after HEAD moves: retry Ctrl+Z until it lands.
    for _ in 0..30 {
        term.send_keys("C-z").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        if head(&repo) == "main" {
            break;
        }
    }
    assert_eq!(head(&repo), "main", "{}", term.text());
    assert_eq!(repo.git(&["rev-parse", "feature"]), old_feature);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1\n2\n3\n4\n5\n"
    );
}

/// A dirty tree blocking the checkout and fast-forward: the same dialog as
/// any checkout (`ask`), and yes stashes, does both, and pops.
#[test]
fn a_dirty_tree_asks_like_any_checkout_and_yes_stashes_and_pops() {
    let repo = fixture();
    std::fs::write(repo.root().join("a.txt"), "1\n2\n3\n4\n5 local\n").unwrap();
    let (mut term, _config) = launch(&repo, "pty-rcff-ask", "");
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    let screen = term
        .wait_for("the auto-stash dialog", STEP, |s| {
            s.contains("Local changes block the checkout") && s.contains("Stash changes")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Nothing happened yet: not even the checkout.
    assert_eq!(head(&repo), "main");
    let (c, r) = screen.find("Stash changes and continue").unwrap();
    term.click(c + 1, r).unwrap();
    term.wait_for("on feature at origin/feature, stash popped", STEP, |_| {
        head(&repo) == "feature"
            && at_remote_tip(&repo)
            && try_git(&repo, &["stash", "list"]).is_some_and(|l| l.is_empty())
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1 two\n2\n3\n4\n5 local\n"
    );
}

#[test]
fn a_dirty_tree_with_auto_stash_always_skips_the_dialog() {
    let repo = fixture();
    std::fs::write(repo.root().join("a.txt"), "1\n2\n3\n4\n5 local\n").unwrap();
    let (mut term, _config) = launch(
        &repo,
        "pty-rcff-always",
        "[general]\nauto_stash = \"always\"\n",
    );
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    term.wait_for("on feature at origin/feature, stash popped", STEP, |s| {
        !s.contains("Local changes block the checkout")
            && head(&repo) == "feature"
            && at_remote_tip(&repo)
            && try_git(&repo, &["stash", "list"]).is_some_and(|l| l.is_empty())
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1 two\n2\n3\n4\n5 local\n"
    );
}

/// `never`: the plain refusal, and the repository is as it was (HEAD put
/// back on `main`, `feature` not moved).
#[test]
fn a_dirty_tree_with_auto_stash_never_refuses_and_changes_nothing() {
    let repo = fixture();
    let old_feature = repo.git(&["rev-parse", "feature"]);
    std::fs::write(repo.root().join("a.txt"), "1\n2\n3\n4\n5 local\n").unwrap();
    let (mut term, _config) = launch(
        &repo,
        "pty-rcff-never",
        "[general]\nauto_stash = \"never\"\n",
    );
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    term.wait_for("the refusal, no dialog", STEP, |s| {
        s.contains("overwritten") || s.contains("prevent") || s.contains("error")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!term.text().contains("Local changes block the checkout"));
    assert_eq!(head(&repo), "main");
    assert_eq!(repo.git(&["rev-parse", "feature"]), old_feature);
}

/// Diverged: the branch is checked out like any checkout, then merge or
/// rebase is asked; Merge brings `origin/feature` in.
#[test]
fn a_diverged_branch_is_checked_out_then_asks_merge_or_rebase() {
    let repo = fixture();
    diverge(&repo);
    let own_tip = repo.git(&["rev-parse", "feature"]);
    let (mut term, _config) = launch(&repo, "pty-rcff-diverged", "");
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    let screen = term
        .wait_for("the merge or rebase choice", STEP, |s| {
            s.contains("Merge origin/feature into feature")
                && s.contains("Rebase feature onto origin/feature")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Checked out, nothing reset.
    assert_eq!(head(&repo), "feature");
    assert_eq!(repo.git(&["rev-parse", "feature"]), own_tip);

    let (c, r) = screen.find("Merge origin/feature into feature").unwrap();
    term.click(c + 1, r).unwrap();
    term.wait_for("the merge done", STEP, |_| {
        try_git(&repo, &["rev-parse", "HEAD^2"]) == try_git(&repo, &["rev-parse", "origin/feature"])
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// Cancel: stays on the checked-out branch, nothing moved.
#[test]
fn canceling_the_diverged_choice_leaves_the_branch_checked_out_and_unmoved() {
    let repo = fixture();
    diverge(&repo);
    let own_tip = repo.git(&["rev-parse", "feature"]);
    let (mut term, _config) = launch(&repo, "pty-rcff-diverged-cancel", "");
    let (col, row) = expect_remote_feature(&term);
    term.double_click(col + 1, row).unwrap();
    term.wait_for("the merge or rebase choice", STEP, |s| {
        s.contains("Merge origin/feature into feature")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Esc").unwrap();
    term.wait_for_text_to_go("Merge origin/feature into feature", STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    wait_for_head(&repo, &term, "feature");
    assert_eq!(repo.git(&["rev-parse", "feature"]), own_tip);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), own_tip);
}
