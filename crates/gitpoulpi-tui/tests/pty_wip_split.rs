//! The WIP pane's `Unstaged Files` and `Staged Files` sub-panes share the
//! room equally whatever they hold: the `Staged Files` header stays on the
//! same row while files move from one to the other, and folding one leaves
//! its header and gives the other the rest. Driven through a pty by
//! `xtask::pty`; nothing is located by a hard-coded coordinate.

mod common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const FILES: [&str; 6] = ["f1.txt", "f2.txt", "f3.txt", "f4.txt", "f5.txt", "f6.txt"];

/// Six committed files, all changed in the working tree.
fn fixture() -> FixtureRepo {
    let mut builder = FixtureRepoBuilder::new().unwrap();
    for name in FILES {
        builder = builder
            .commit_file(name, "one\n", "pty-split-base")
            .unwrap();
    }
    let repo = builder.build();
    for name in FILES {
        std::fs::write(repo.root().join(name), "two\n").unwrap();
    }
    repo
}

/// Stages exactly `staged` of the six files, the others unstaged.
fn stage(repo: &FixtureRepo, staged: usize) {
    repo.git(&["reset", "-q"]);
    let mut args = vec!["add", "--"];
    args.extend(FILES.iter().take(staged));
    repo.git(&args);
}

fn launch(repo: &Path, session: &str) -> (Terminal, common::ConfigDir) {
    launch_at(repo, session, 160, 48)
}

fn launch_at(repo: &Path, session: &str, cols: u16, rows: u16) -> (Terminal, common::ConfigDir) {
    common::launch(repo)
        .session(session)
        .size(cols, rows)
        .no_exit_pause()
        .ready_when("the working changes", |s| {
            s.contains("Unstaged Files (1)") && s.contains("Staged Files (5)")
        })
        .mouse_capture()
        .start()
}

/// The row of the sub-pane header whose title starts with `title`.
fn header_row(screen: &Screen, title: &str) -> u16 {
    screen
        .find_all(title)
        .first()
        .map(|(_, r)| *r)
        .unwrap_or_else(|| panic!("no {title} header\n{}", screen.text()))
}

#[test]
fn the_staged_header_stays_put_while_files_move_and_folding_gives_the_rest() {
    let repo = fixture();
    stage(&repo, 5);
    let (mut term, _config) = launch(repo.root(), "pty-wip-split");

    let screen = term.screen();
    let unstaged_at = header_row(&screen, "Unstaged Files (1)");
    let staged_at = header_row(&screen, "Staged Files (5)");
    assert!(staged_at > unstaged_at + 6, "{}", screen.text());

    // Five unstaged, one staged: the same rows.
    stage(&repo, 1);
    let screen = term
        .wait_for("five unstaged, one staged", STEP, |s| {
            s.contains("Unstaged Files (5)") && s.contains("Staged Files (1)")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(header_row(&screen, "Unstaged Files (5)"), unstaged_at);
    assert_eq!(
        header_row(&screen, "Staged Files (1)"),
        staged_at,
        "the Staged Files header moved\n{}",
        screen.text()
    );

    // Folding Unstaged Files leaves its header (and bottom border): the
    // Staged Files header comes right under it and takes the rest.
    let (c, r) = screen.find("Unstaged Files (5)").unwrap();
    term.click(c + 2, r).unwrap();
    let screen = term
        .wait_for("Unstaged Files folded", STEP, |s| {
            s.find_all("Staged Files (1)")
                .iter()
                .any(|(_, r)| *r == unstaged_at + 2)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!screen.contains("f2.txt"), "the folded files are hidden");

    // Unfolded again: back to halves.
    term.click(c + 2, r).unwrap();
    term.wait_for("Unstaged Files unfolded", STEP, |s| {
        s.contains("f2.txt")
            && s.find_all("Staged Files (1)")
                .iter()
                .any(|(_, r)| *r == staged_at)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

/// A short terminal still shows both headers and the composer's Commit
/// button: the halves shrink, nothing disappears.
#[test]
fn a_short_terminal_keeps_a_row_in_each_sub_pane() {
    let repo = fixture();
    stage(&repo, 5);
    let (term, _config) = launch_at(repo.root(), "pty-wip-split-short", 100, 24);
    let screen = term
        .wait_for("the composer's button", STEP, |s| {
            s.contains("Enter a commit summary")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let unstaged_at = header_row(&screen, "Unstaged Files (1)");
    let staged_at = header_row(&screen, "Staged Files (5)");
    // Each sub-pane keeps at least one file row under its header.
    assert!(
        screen.line(unstaged_at + 1).contains("f6.txt"),
        "{}",
        screen.text()
    );
    assert!(
        screen.line(staged_at + 1).contains("f1.txt"),
        "{}",
        screen.text()
    );
    term.stop().unwrap();
}
