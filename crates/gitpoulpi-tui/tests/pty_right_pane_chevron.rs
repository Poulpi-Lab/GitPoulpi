//! The right pane's collapse chevron mirrors the Refs pane's in every
//! right-pane view: one cell in from the corner, with the border line on its
//! far side (`──‹╮` on Refs, `╭›──` on the right), and a click on it still
//! collapses the pane.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);

/// The three cells around the chevron `glyph` on `row`: (before, after),
/// and the chevron's column.
fn around(screen: &Screen, glyph: &str, row: u16) -> (String, String, u16) {
    let (col, _) = screen
        .find_all(glyph)
        .into_iter()
        .find(|(_, r)| *r == row)
        .unwrap_or_else(|| panic!("no {glyph} on row {row}"));
    let sym = |c: u16| {
        screen
            .cell(c, row)
            .map(|c| c.text.clone())
            .unwrap_or_default()
    };
    (sym(col - 1), sym(col + 1), col)
}

/// Asserts both chevrons sit inside their border line, on the panes' top row.
fn assert_mirrored(term: &Terminal, row: u16) {
    let screen = term.screen();
    let (before, after, _) = around(&screen, "\u{2039}", row);
    assert_eq!(
        (before.as_str(), after.as_str()),
        ("\u{2500}", "\u{256E}"),
        "Refs: ──‹╮\n{}",
        term.text()
    );
    let (before, after, _) = around(&screen, "\u{203A}", row);
    assert_eq!(
        (before.as_str(), after.as_str()),
        ("\u{256D}", "\u{2500}"),
        "right pane: ╭›─ (the mirror)\n{}",
        term.text()
    );
}

#[test]
fn the_right_pane_chevron_sits_inside_the_border_in_wip_and_commit_detail() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "a\n", "first commit")
        .unwrap()
        .commit_file("b.txt", "b\n", "second commit")
        .unwrap()
        .write_worktree("a.txt", b"changed\n")
        .unwrap()
        .build();
    let (mut term, _config) = common::launch(repo.root())
        .session("pty-right-chevron")
        .size(160, 36)
        .no_exit_pause()
        .ready_when("the fixture's log", |s| {
            s.contains("second commit") && s.contains("1 file change")
        })
        .start();
    term.wait_for_mouse_capture(STEP).unwrap();

    // Working changes.
    let (_, row) = term.screen().find("1 file change").unwrap();
    assert_mirrored(&term, row);

    // Commit detail.
    let (c, r) = term.screen().find("first commit").unwrap();
    term.click(c + 2, r).unwrap();
    let screen = term
        .wait_for("the commit detail", STEP, |s| s.contains("Commit details"))
        .unwrap_or_else(|e| panic!("{e}"));
    let (_, row) = screen.find("Commit details").unwrap();
    assert_mirrored(&term, row);

    // A click on the chevron still collapses the pane.
    let (_, _, col) = around(&term.screen(), "\u{203A}", row);
    term.click(col, row).unwrap();
    term.wait_for("the right pane collapsed", STEP, |s| {
        !s.contains("Commit details")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.stop().unwrap();
}
