//! Shift+H toggles the diff's Hunks only / Whole file under the kitty
//! keyboard protocol, in both spellings a kitty-protocol terminal can send
//! it: the plain text `H` (a real key press with the disambiguate flag) and
//! `CSI 104 ; 2 u` (a key event carrying no text, which kitty encodes as a
//! code point plus the Shift modifier).

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Terminal;

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
const LOG_HEADER: &str = "SHA";

/// A 40-line file, then a commit changing only its line 20.
fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    let before: String = (1..=40).map(|n| format!("row {n:02}\n")).collect();
    let after = before.replace("row 20\n", "row 20 changed\n");
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("big.txt", &before, "forty rows")
        .unwrap()
        .commit_file("big.txt", &after, "change row 20")
        .unwrap()
        .build()
}

fn toggles_with(session: &str, shift_h: &str) {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term: Terminal = common::launch(repo.root())
        .session(session)
        .config_dir(config.path())
        .size(160, 50)
        .no_exit_pause()
        .kitty_answers()
        .spawn();
    term.wait_for(
        "the commit detail of HEAD and the Refs pane",
        STARTUP,
        |s| s.contains("View all files") && s.contains(LOG_HEADER) && s.contains("LOCAL"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    term.wait_for_mouse_capture(STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    let (c, r) = term
        .wait_for_text("big.txt", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(c, r).unwrap();
    term.wait_for("only the hunk: row 17..23, not row 05", STEP, |s| {
        s.contains("\u{2715}")
            && s.contains("row 17")
            && s.contains("row 23")
            && !s.contains("row 05")
            && !s.contains(LOG_HEADER)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    term.send_text(shift_h).unwrap();
    term.wait_for("the whole file, the change in place", STEP, |s| {
        s.contains("row 01") && s.contains("row 05") && s.contains("row 20 changed")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    term.send_text(shift_h).unwrap();
    term.wait_for("only the hunk again", STEP, |s| {
        !s.contains("row 05") && s.contains("row 20 changed")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

#[test]
fn shift_h_as_text_toggles_hunks_only_under_the_kitty_protocol() {
    toggles_with("pty-diff-hunks-kitty-text", "H");
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the console reports keys as records: ConPTY never hands a CSI u sequence to the app"
)]
fn shift_h_as_csi_u_toggles_hunks_only_under_the_kitty_protocol() {
    toggles_with("pty-diff-hunks-kitty-csi", "\x1b[104;2u");
}
