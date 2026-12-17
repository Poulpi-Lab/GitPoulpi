//! End to end through a pty: the discard confirmation tells the truth about
//! Undo. A discard is in the undo history (untracked files included), so with
//! Undo on the dialog says Undo brings it back and names the key bound to
//! Undo now; with `general.undo_enabled` off nothing is recorded and the
//! dialog warns that it cannot be undone.
//!
//! Same rules as `pty_ui.rs`: nothing located by a hard-coded coordinate,
//! and every wait describes the whole state it waits for.

mod common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(20);

/// A modified tracked file and an untracked one: "Discard all changes"
/// asks about two files, one untracked.
fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("kept.txt", "kept\n", "add kept")
        .unwrap()
        .write_worktree("kept.txt", b"edited\n")
        .unwrap()
        .write_worktree("fresh.txt", b"brand new\n")
        .unwrap()
        .build()
}

fn launch(repo: &Path, session: &str, config: &str) -> (Terminal, common::ConfigDir) {
    common::launch(repo)
        .session(session)
        .config(config)
        .size(200, 50)
        .no_exit_pause()
        .ready_when("the fixture's log", |s| s.contains("add kept"))
        .start()
}

/// Clicks the header trash ("Discard all changes") and returns the screen
/// text once the confirmation is up. The dialog may wrap its question, so
/// the rows are joined with single spaces (borders and padding dropped).
fn discard_question(term: &mut Terminal) -> String {
    let screen = term
        .wait_for("the header trash", STEP, |s| s.contains(" \u{2717}"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.wait_for_mouse_capture(STEP).unwrap();
    let (col, row) = screen.find(" \u{2717}").unwrap();
    term.click(col + 1, row).unwrap();
    let screen = term
        .wait_for("the discard confirmation", STEP, |s| {
            s.contains("Discard 2 files") && s.contains("Cancel")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    screen
        .text()
        .split(|c: char| c.is_whitespace() || "\u{2502}\u{2503}\u{2551}|".contains(c))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn with_undo_on_the_discard_dialog_names_the_undo_key() {
    let repo = fixture();
    let (mut term, _config) = launch(repo.root(), "pty-discard-wording-on", "");
    let text = discard_question(&mut term);
    assert!(
        text.contains("Discard 2 files (1 untracked)? You can undo this with Undo (Ctrl+Z)."),
        "{text}"
    );
    assert!(!text.contains("cannot be undone"), "{text}");
    term.send_keys("Esc").unwrap();
    term.stop().unwrap();
}

#[test]
fn a_rebound_undo_key_is_the_one_the_discard_dialog_names() {
    let repo = fixture();
    let (mut term, _config) = launch(
        repo.root(),
        "pty-discard-wording-rebound",
        "[keybindings.global]\nundo = \"Alt+U\"\n",
    );
    let text = discard_question(&mut term);
    assert!(
        text.contains("You can undo this with Undo (Alt+U)."),
        "{text}"
    );
    assert!(!text.contains("Ctrl+Z"), "{text}");
    term.send_keys("Esc").unwrap();
    term.stop().unwrap();
}

#[test]
fn with_undo_off_the_discard_dialog_warns_it_cannot_be_undone() {
    let repo = fixture();
    let (mut term, _config) = launch(
        repo.root(),
        "pty-discard-wording-off",
        "[general]\nundo_enabled = false\n",
    );
    let text = discard_question(&mut term);
    assert!(
        text.contains("Discard 2 files (1 untracked)? This cannot be undone."),
        "{text}"
    );
    assert!(!text.contains("You can undo"), "{text}");
    term.send_keys("Esc").unwrap();
    term.stop().unwrap();
}

/// The rows as a human reads them (`compact_line`: no blank half after a
/// wide glyph), joined without borders or blanks, so a wrapped question
/// still reads in one piece.
fn joined(screen: &Screen) -> String {
    (0..screen.rows())
        .map(|r| screen.compact_line(r))
        .collect::<String>()
        .chars()
        .filter(|c| !c.is_whitespace() && !"\u{2502}\u{2503}\u{2551}|".contains(*c))
        .collect()
}

/// Chinese writes the key in full-width brackets right against the words
/// (`“撤销”（Ctrl+Z）恢复`), not the English ` (Ctrl+Z)`: each catalog
/// places its own spacing and brackets around the bare key.
#[test]
fn in_chinese_the_undo_key_sits_in_full_width_brackets() {
    let repo = fixture();
    let (mut term, _config) = common::launch(repo.root())
        .session("pty-discard-wording-zh")
        .config("[ui]\nlanguage = \"zh-CN\"\n")
        .env("GITPOULPI_LANG", "zh-CN")
        .size(200, 50)
        .no_exit_pause()
        .ready_when("the fixture's log", |s| s.contains("add kept"))
        .start();
    let screen = term
        .wait_for("the header trash", STEP, |s| s.contains(" \u{2717}"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.wait_for_mouse_capture(STEP).unwrap();
    let (col, row) = screen.find(" \u{2717}").unwrap();
    term.click(col + 1, row).unwrap();
    let screen = term
        .wait_for("the Chinese discard confirmation", STEP, |s| {
            joined(s).contains("可以用“撤销”")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let text = joined(&screen);
    assert!(text.contains("可以用“撤销”（Ctrl+Z）恢复。"), "{text}");
    assert!(!text.contains("(Ctrl+Z)"), "{text}");
    term.send_keys("Esc").unwrap();
    term.stop().unwrap();
}
