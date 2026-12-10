//! WS and Ignore whitespace in the Diff view, end to end through a pty:
//! - `s` (WS) draws the whitespace as glyphs (`·` spaces, `→` tabs, `¬` line
//!   ends), off by default, and saves `ui.diff_whitespace_glyphs`;
//! - Ignore whitespace, from the bar's `⋯` menu or `Shift+S`, hides a
//!   re-indented line and keeps the real change; off by default, saved as
//!   `ui.diff_ignore_whitespace`.
//!
//! Nothing located by a hard-coded coordinate.

mod common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Terminal;

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
const LOG_HEADER: &str = "SHA";

/// One line re-indented (spaces to a tab), one really changed.
fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file(
            "code.txt",
            "start\n    keep_me();\nold_call();\nend\n",
            "first",
        )
        .unwrap()
        .commit_file(
            "code.txt",
            "start\n\tkeep_me();\nnew_call();\nend\n",
            "reindent",
        )
        .unwrap()
        .build()
}

fn launch(repo: &Path, config: &Path, session: &str) -> Terminal {
    let term = common::launch(repo)
        .session(session)
        .config_dir(config)
        .size(160, 50)
        .no_exit_pause()
        .spawn();
    term.wait_for("the commit detail of HEAD", STARTUP, |s| {
        s.contains("View all files") && s.contains(LOG_HEADER)
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.wait_for_mouse_capture(STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    term
}

fn open_the_diff(term: &mut Terminal) {
    let (c, r) = term
        .wait_for_text("code.txt", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(c, r).unwrap();
    term.wait_for("the diff in the center", STEP, |s| {
        s.contains("new_call();") && s.contains("old_call();") && !s.contains(LOG_HEADER)
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

/// What the TUI saved, wherever the key lives (`tui.toml` holds the
/// per-interface keys, `config.toml` the shared ones).
fn saved(config: &Path) -> String {
    ["config.toml", "tui.toml"]
        .iter()
        .filter_map(|f| std::fs::read_to_string(config.join(f)).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

fn wait_saved(config: &Path, line: &str) {
    let deadline = std::time::Instant::now() + STEP;
    while !saved(config).contains(line) && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        saved(config).contains(line),
        "{line:?} not in\n{}",
        saved(config)
    );
}

#[test]
fn ws_draws_whitespace_glyphs_and_is_off_by_default() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), config.path(), "pty-diff-ws-glyphs");
    open_the_diff(&mut term);
    let screen = term.screen();
    assert!(
        !screen.contains("\u{00AC}") && !screen.contains("\u{2192}   keep_me"),
        "no glyph by default:\n{}",
        screen.text()
    );

    term.send_keys("s").unwrap();
    term.wait_for("the whitespace drawn as glyphs", STEP, |s| {
        s.contains("old_call();\u{00AC}")
            && s.contains("new_call();\u{00AC}")
            && s.contains("\u{2192}")
            && s.contains("\u{00B7}\u{00B7}\u{00B7}\u{00B7}keep_me();\u{00AC}")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    wait_saved(config.path(), "diff_whitespace_glyphs = true");

    term.send_keys("s").unwrap();
    term.wait_for("the glyphs gone again", STEP, |s| {
        s.contains("new_call();") && !s.contains("\u{00AC}")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    wait_saved(config.path(), "diff_whitespace_glyphs = false");
}

#[test]
fn ignore_whitespace_from_the_menu_and_shift_s_hides_the_reindent() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), config.path(), "pty-diff-ignore-ws");
    open_the_diff(&mut term);
    // Off by default: the re-indented line shows removed and added.
    let screen = term.screen();
    assert_eq!(
        screen.find_all("keep_me();").len(),
        2,
        "both sides of the re-indent:\n{}",
        screen.text()
    );

    // The bar's `⋯` (on the bar's row, right of the WS button) opens the
    // menu holding Ignore whitespace.
    let screen = term
        .wait_for("the diff bar", STEP, |s| s.contains("\u{00B6} WS"))
        .unwrap_or_else(|e| panic!("{e}"));
    let bar_row = screen.find("\u{00B6} WS").unwrap().1;
    let (col, row) = screen
        .find_all("\u{22EF}")
        .into_iter()
        .find(|(_, r)| *r == bar_row)
        .unwrap_or_else(|| panic!("no \u{22EF} on the diff bar:\n{}", screen.text()));
    term.click(col, row).unwrap();
    let (col, row) = term
        .wait_for_settled_text("Ignore whitespace", Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(col + 1, row).unwrap();
    term.wait_for("the re-indent hidden, the real change kept", STEP, |s| {
        s.find_all("keep_me();").len() == 1
            && s.contains("new_call();")
            && s.contains("old_call();")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    wait_saved(config.path(), "diff_ignore_whitespace = true");

    // Shift+S turns it back off.
    term.send_keys("S").unwrap();
    term.wait_for("both sides of the re-indent again", STEP, |s| {
        s.find_all("keep_me();").len() == 2
    })
    .unwrap_or_else(|e| panic!("{e}"));
    wait_saved(config.path(), "diff_ignore_whitespace = false");
}
