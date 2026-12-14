//! A filter field above a list hands the keyboard to the list with `Down`
//! (its first visible row selected) and takes it back with `Up` on that first
//! row, all of its text selected so typing replaces it. With nothing listed,
//! `Down` leaves the keyboard in the field. Both fields: the commit's
//! "Filter files" and the Refs pane's filter.

mod common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);

fn launch(
    repo: &Path,
    session: &str,
    ready: &'static [&'static str],
) -> (Terminal, common::ConfigDir) {
    common::launch(repo)
        .session(session)
        .size(200, 40)
        .no_exit_pause()
        .ready_when("the window with its lists", move |s| {
            ready.iter().all(|t| s.contains(t))
        })
        .start()
}

/// Two files in one commit, each with a line only its own diff shows.
fn two_files() -> gitpoulpi_testkit::FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .write_worktree("0a.txt", b"alpha only line\n")
        .unwrap()
        .write_worktree("0b.txt", b"beta only line\n")
        .unwrap()
        .stage(".")
        .unwrap()
        .commit("add two files")
        .unwrap()
        .build()
}

#[test]
fn down_and_up_cross_between_the_files_filter_and_its_list() {
    let repo = two_files();
    let (mut term, _config) = launch(
        repo.root(),
        "pty-filter-arrows-files",
        &["Filter files:", "0a.txt", "0b.txt"],
    );
    term.send_keys("Enter").unwrap();
    term.wait_for("the files list focused", STEP, |s| s.contains("j/k browse"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("/").unwrap();
    term.send_text("0bzz").unwrap();
    term.wait_for("a filter that lists nothing", STEP, |s| {
        s.contains("Filter files: 0bzz") && !s.contains("0a.txt") && !s.contains("0b.txt")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    // Nothing listed: Down keeps the keyboard in the field.
    term.send_keys("Down").unwrap();
    term.send_text("q").unwrap();
    term.wait_for("the field still typing", STEP, |s| {
        s.contains("Filter files: 0bzzq")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    for _ in 0..3 {
        term.send_keys("BSpace").unwrap();
    }
    term.wait_for("only 0b.txt listed", STEP, |s| {
        s.contains("Filter files: 0b") && !s.contains("0bz") && s.contains("0b.txt")
    })
    .unwrap_or_else(|e| panic!("{e}"));

    // Down to the list, Up on its first row: back in the field, the text
    // selected, so typing replaces it.
    term.send_keys("Down").unwrap();
    term.send_keys("Up").unwrap();
    term.send_text("0a").unwrap();
    term.wait_for("the filter replaced by the typing", STEP, |s| {
        s.contains("Filter files: 0a")
            && !s.contains("0b0a")
            && !s.contains("0a0b")
            && s.contains("0a.txt")
    })
    .unwrap_or_else(|e| panic!("{e}"));

    // Down selects the first file listed: Enter opens its diff.
    term.send_keys("Down").unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("0a.txt's diff open", STEP, |s| {
        s.contains("alpha only line") && !s.contains("beta only line")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.stop().unwrap();
}

fn head_is(repo: &Path, branch: &str) -> bool {
    std::fs::read_to_string(repo.join(".git").join("HEAD"))
        .is_ok_and(|h| h.trim() == format!("ref: refs/heads/{branch}"))
}

#[test]
fn down_and_up_cross_between_the_refs_filter_and_its_rows() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "initial commit")
        .unwrap()
        .branch("topic-y")
        .unwrap()
        .branch("aaa-first")
        .unwrap()
        .build();
    let root = repo.root().to_path_buf();
    let (mut term, _config) = launch(
        &root,
        "pty-filter-arrows-refs",
        &["(click or press / to filter)", "topic-y", "aaa-first"],
    );
    term.send_keys("/").unwrap();
    term.send_text("topic").unwrap();
    term.wait_for("the Refs filter typing", STEP, |s| s.contains("/ topic"))
        .unwrap_or_else(|e| panic!("{e}"));
    // Down applies the filter and selects the first row it leaves: Enter
    // checks it out.
    term.send_keys("Down").unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("topic-y checked out", STEP, |_| head_is(&root, "topic-y"))
        .unwrap_or_else(|e| panic!("{e}"));

    // Up on that first row: back in the field, its text selected.
    term.send_keys("Up").unwrap();
    term.send_text("aaa").unwrap();
    term.wait_for("the filter replaced by the typing", STEP, |s| {
        s.contains("/ aaa") && !s.contains("topicaaa") && !s.contains("aaatopic")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Down").unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("aaa-first checked out", STEP, |_| {
        head_is(&root, "aaa-first")
    })
    .unwrap_or_else(|e| panic!("{e}"));

    // A filter that leaves nothing: Down keeps the keyboard in the field.
    term.send_keys("Up").unwrap();
    term.send_text("zzz").unwrap();
    term.wait_for("the field typing again", STEP, |s| s.contains("/ zzz"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Down").unwrap();
    term.send_text("q").unwrap();
    term.wait_for("the field still typing", STEP, |s| s.contains("/ zzzq"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.stop().unwrap();
}
