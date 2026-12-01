//! Creating a branch from the name box checks it out; that is one user
//! action, so one `Ctrl+Z` puts the old branch back and removes the new one.
//! Same rules as `pty_ui.rs`: temp config dirs and fixture repositories.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

const STEP: Duration = Duration::from_secs(30);

fn head(repo: &FixtureRepo) -> String {
    repo.git(&["symbolic-ref", "--short", "HEAD"])
}

#[test]
fn one_undo_takes_back_the_created_and_checked_out_branch() {
    let before: String = (1..=40).map(|n| format!("row {n:02}\n")).collect();
    let after = before.replace("row 20\n", "row 20 changed\n");
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("big.txt", &before, "forty rows")
        .unwrap()
        .commit_file("big.txt", &after, "change row 20")
        .unwrap()
        .build();
    let old = head(&repo);
    let (mut term, _config) = common::launch(repo.root())
        .session("pty-branch-create-undo")
        .size(160, 50)
        .ready_when("the commit detail", |s| s.contains("big.txt"))
        .start();
    // A diff open: the name box (not the inline Log row) takes the name.
    let (c, r) = term.wait_for_text("big.txt", STEP).unwrap();
    term.click(c, r).unwrap();
    term.wait_for("the diff in the center", STEP, |s| {
        s.contains("row 20 changed") && !s.contains("SHA")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("C-g").unwrap();
    term.wait_for_text("Ctrl+G:", STEP).unwrap();
    term.send_text("b").unwrap();
    term.wait_for("the name box", STEP, |s| {
        s.contains("New branch") && s.contains("enter branch name")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_text("topic-one").unwrap();
    term.send_keys("Enter").unwrap();

    let mut checked_out = false;
    for _ in 0..300 {
        if head(&repo) == "topic-one" {
            checked_out = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(checked_out, "never checked out:\n{}", term.text());

    // The daemon journals after HEAD moves; retry Ctrl+Z until it lands,
    // and stop at the first one that moved HEAD (a second would hide a
    // two-entry journal).
    for _ in 0..30 {
        term.send_keys("C-z").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        if head(&repo) == old {
            break;
        }
    }
    assert_eq!(head(&repo), old, "Ctrl+Z never returned:\n{}", term.text());
    assert!(
        !repo
            .git(&["branch", "--list", "topic-one"])
            .contains("topic-one"),
        "the created branch survived the undo:\n{}",
        term.text()
    );
    term.stop().unwrap();
}
