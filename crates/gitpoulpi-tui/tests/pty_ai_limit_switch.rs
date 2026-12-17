#![cfg(all(feature = "ai", unix))]
//! The checkbox before each AI limit in Settings > AI > Limits, end to end
//! through a pty: a click on it, and Space, tick and untick it (unticked, the
//! box greys out, the number stays, the config file says
//! `conflict_bytes_enabled = false`), and with the conflict limit off a
//! conflict over its number goes to the model at once, whole, with no "too
//! large" warning. A real conflicted repository and a capturing fake agent
//! standing in for the model (no socket is opened).

mod common;

use std::time::Duration;

use gitpoulpi_testkit::fake_agent::{
    agent_calls, agent_prompt, ai_config_toml, write_capturing_fake_agent,
};
use gitpoulpi_testkit::ConflictFixture;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const LABEL: &str = "Largest conflict to send (bytes)";

/// The conflict row as painted (its checkbox and its number).
fn conflict_row(s: &Screen) -> Option<String> {
    let (_, row) = s.find(LABEL)?;
    Some(s.line(row))
}

fn wait_row(term: &Terminal, what: &str, look: &str) -> Screen {
    term.wait_for(what, STEP, |s| {
        conflict_row(s).is_some_and(|l| l.contains(look))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

fn click_suggest(term: &mut Terminal) {
    let (c, r) = term
        .wait_for_text("\u{2726} Suggest", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(c + 2, r).unwrap();
}

fn output_has(s: &Screen, text: &str) -> bool {
    match (0..s.rows()).find(|r| s.line(*r).contains("Output \u{b7}")) {
        Some(title) => (title + 1..s.rows()).any(|r| s.line(r).contains(text)),
        None => false,
    }
}

fn config_file(dir: &common::ConfigDir) -> String {
    std::fs::read_to_string(dir.path().join("config.toml")).unwrap_or_default()
}

#[test]
fn a_click_and_space_toggle_a_limit_and_off_sends_the_conflict_whole() {
    // About 50 KB of conflict: over the 40000 the conflict limit holds.
    let fixture = ConflictFixture::large_text(25_000, "ours first line");
    let tools = tempfile::tempdir().unwrap();
    let agent = write_capturing_fake_agent(tools.path(), &["```", "resolved by the agent", "```"]);
    let (mut term, config) = common::launch(fixture.root())
        .session("pty-ai-limit-switch")
        .size(200, 50)
        .config(ai_config_toml(&agent))
        .no_exit_pause()
        .ready_when("the conflicted row", |s| s.contains("! notes.txt"))
        .mouse_capture()
        .start();
    let (c, r) = term
        .wait_for_text("! notes.txt", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(c + 2, r).unwrap();
    term.send_keys("Enter").unwrap();
    term.wait_for("the merge editor", STEP, |s| s.contains("Conflict 1 / 1"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    // Over the limit: the warning; "Open setting" lands on the row, ticked.
    click_suggest(&mut term);
    term.wait_for("the too large warning", STEP, |s| {
        s.contains("Conflict too large to send") && s.contains("Open setting (O)")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_text("o").unwrap();
    let screen = wait_row(&term, "the row, ticked", "[x]  40000");

    // The mouse: a click on the checkbox unticks it; the number stays.
    let (_, row) = screen.find(LABEL).unwrap();
    let (col, _) = screen
        .find_all("[x]  40000")
        .into_iter()
        .find(|(_, r)| *r == row)
        .unwrap();
    term.click(col + 1, row).unwrap();
    wait_row(&term, "the row, unticked by a click", "[ ]  40000");
    let file = config_file(&config);
    assert!(file.contains("conflict_bytes_enabled = false"), "{file}");
    // A greyed box: Enter does not open it for typing (no caret block).
    term.send_keys("Enter").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let line = conflict_row(&term.screen()).unwrap();
    assert!(
        line.contains("[ ]  40000") && !line.contains('\u{2588}'),
        "{line}"
    );

    // The keyboard: Space ticks it again, and unticks it.
    term.send_text(" ").unwrap();
    wait_row(&term, "the row, ticked by Space", "[x]  40000");
    let file = config_file(&config);
    assert!(file.contains("conflict_bytes_enabled = true"), "{file}");
    term.send_text(" ").unwrap();
    wait_row(&term, "the row, unticked by Space", "[ ]  40000");
    let file = config_file(&config);
    assert!(file.contains("conflict_bytes_enabled = false"), "{file}");

    // Back to the editor: the same conflict goes out at once, whole.
    term.send_keys("Escape").unwrap();
    term.wait_for("Settings closed", STEP, |s| {
        s.contains("Conflict 1 / 1") && !s.contains(LABEL)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    click_suggest(&mut term);
    term.wait_for("the suggestion, no warning", STEP, |s| {
        output_has(s, "resolved by the agent")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!term.text().contains("Conflict too large to send"));
    assert_eq!(agent_calls(&agent), 1);
    let prompt = agent_prompt(&agent);
    assert!(prompt.contains("ours first line"), "the whole conflict");
    assert!(prompt.contains("filler line"), "{prompt}");
    term.stop().unwrap();
}
