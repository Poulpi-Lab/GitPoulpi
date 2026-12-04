//! A merge that stops on conflicts fills the commit message field with git's
//! merge message (`MERGE_MSG`), only when the field is empty: what the user
//! typed is never replaced. When the merge is aborted, an untouched fill is
//! cleared and typed text stays. Driven through a pty by `xtask::pty`;
//! nothing is located by a hard-coded coordinate.

mod common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::{ConflictFixture, FixtureRepo, FixtureRepoBuilder};
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);
const MERGE_MESSAGE: &str = "Merge branch 'feature'";

fn launch(repo: &Path, session: &str, ready: &'static str) -> (Terminal, common::ConfigDir) {
    common::launch(repo)
        .session(session)
        .size(200, 50)
        .no_exit_pause()
        .ready_when("the working changes", move |s| {
            s.contains("Unstaged Files") && s.contains(ready)
        })
        .mouse_capture()
        .start()
}

/// The merge is gone from the screen and the git directory, the untracked
/// `extra.txt` keeps the working-changes pane (and its composer) on screen.
fn wait_for_the_abort(term: &Terminal, root: &Path) -> xtask::pty::Screen {
    let screen = term
        .wait_for("the merge aborted", STEP, |s| {
            !s.contains("Merge in progress")
                && !s.contains("notes.txt")
                && s.contains("extra.txt")
                && s.contains("Staged Files")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!root.join(".git/MERGE_HEAD").exists());
    screen
}

#[test]
fn a_stopped_merge_fills_the_message_and_aborting_it_clears_the_fill() {
    let fx = ConflictFixture::text();
    std::fs::write(fx.root().join("extra.txt"), "extra\n").unwrap();
    assert_eq!(
        std::fs::read_to_string(fx.root().join(".git/MERGE_MSG"))
            .unwrap()
            .lines()
            .next(),
        Some(MERGE_MESSAGE)
    );
    let (term, _config) = launch(fx.root(), "pty-merge-message-fill", "extra.txt");
    let screen = term
        .wait_for("the merge message in the composer", STEP, |s| {
            s.contains(MERGE_MESSAGE)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Only the message, not git's commented conflict list.
    assert!(!screen.contains("# Conflicts"), "{}", screen.text());

    common::git_ok(fx.root(), &["merge", "--abort"]);
    let screen = wait_for_the_abort(&term, fx.root());
    assert!(
        !screen.contains(MERGE_MESSAGE),
        "the untouched merge message was not cleared\n{}",
        screen.text()
    );
    term.stop().unwrap();
}

/// `notes.txt` differs on `main` and `feature`; `extra.txt` is untracked.
fn diverged() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("notes.txt", "base\n", "pty-merge-msg-base")
        .unwrap()
        .branch("feature")
        .unwrap()
        .checkout("feature")
        .unwrap()
        .commit_file("notes.txt", "theirs\n", "pty-merge-msg-feature")
        .unwrap()
        .checkout("main")
        .unwrap()
        .commit_file("notes.txt", "ours\n", "pty-merge-msg-main")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("extra.txt"), "extra\n").unwrap();
    repo
}

#[test]
fn typed_text_is_never_replaced_by_the_merge_message_nor_cleared_by_the_abort() {
    let repo = diverged();
    let (mut term, _config) = launch(repo.root(), "pty-merge-message-typed", "extra.txt");

    // `Ctrl+G Enter` with nothing staged puts the caret in the Summary.
    term.send_keys("C-g").unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("the Summary focused", STEP, |s| {
        s.contains("Stage changes to commit")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_text("typed by the user").unwrap();
    term.wait_for("the typed summary", STEP, |s| {
        s.contains("typed by the user")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Escape").unwrap();

    assert!(
        repo.try_git(&["merge", "feature"]).is_none(),
        "the merge stops on conflicts"
    );
    let screen = term
        .wait_for("the stopped merge", STEP, |s| {
            s.contains("Merge in progress") && s.contains("notes.txt")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(screen.contains("typed by the user"), "{}", screen.text());
    assert!(
        !screen.contains(MERGE_MESSAGE),
        "the typed summary was replaced\n{}",
        screen.text()
    );

    common::git_ok(repo.root(), &["merge", "--abort"]);
    let screen = wait_for_the_abort(&term, repo.root());
    assert!(
        screen.contains("typed by the user"),
        "the abort cleared typed text\n{}",
        screen.text()
    );
    term.stop().unwrap();
}
