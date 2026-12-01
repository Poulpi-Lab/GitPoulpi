//! Settings > Integrations > the "Use this account for git over HTTPS on
//! <host>" row of a connected code host, end to end through a pty: a click
//! ticks it and `config.toml` holds `git_https = true` at once, the keyboard
//! turns it off again, and a second profile on the same host is refused with
//! the reason in the status line. Temp config dir only.
//!
//! The rules are `pty_ui.rs`'s: nothing is located by a hard-coded
//! coordinate, nothing sleeps, every wait describes the state it waits for.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;

const STEP: Duration = Duration::from_secs(30);
const ROW_OFF: &str = "[ ] Use this account for git over HTTPS on gitlab.corp.example";
const ROW_ON: &str = "[x] Use this account for git over HTTPS on gitlab.corp.example";

fn profile(id: &str, git_https: bool) -> String {
    format!(
        "[[integrations]]\nid = \"{id}\"\nkind = \"gitlab_self_managed\"\n\
         url = \"https://gitlab.corp.example\"\ntoken_ref = \"integration:{id}\"\n\
         name = \"{id}\"\n{}\n[integrations.user]\nlogin = \"kai\"\nname = \"Kai\"\nid = \"7\"\n\n",
        if git_https { "git_https = true\n" } else { "" }
    )
}

fn config_text(config: &tempfile::TempDir) -> String {
    std::fs::read_to_string(config.path().join("config.toml")).unwrap_or_default()
}

fn wait_config(config: &tempfile::TempDir, what: &str, done: impl Fn(&str) -> bool) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let text = config_text(config);
        if done(&text) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "config.toml never {what}:\n{text}"
        );
        std::thread::yield_now();
    }
}

fn open_card(
    session: &str,
    profiles: &str,
) -> (
    xtask::pty::Terminal,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
) {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("git https fixture")
        .unwrap()
        .build();
    let (mut term, config) = common::launch(repo.root())
        .session(session)
        .config(profiles)
        .size(180, 60)
        .ready_when("the fixture loaded", |s| s.contains("git https fixture"))
        .start();
    term.send_keys("C-p").unwrap();
    term.send_text("Radar Options of a Profile").unwrap();
    term.wait_for("the palette narrowed", STEP, |s| {
        s.contains("Command Palette (1/")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    // The palette lands on the Radar block, below the row: the wheel brings
    // the top of the card (the row among it) back.
    let (col, row) = term
        .wait_for_text("[ ] Requests waiting for my review", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    for _ in 0..12 {
        term.scroll(false, col + 2, row).unwrap();
    }
    term.wait_for("the row in view", STEP, |s| {
        s.contains("Use this account for git over HTTPS")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    (term, config, repo)
}

#[test]
fn a_click_ticks_the_row_and_the_keyboard_turns_it_off() {
    let (mut term, config, _repo) = open_card("pty-settings-git-https", &profile("work", false));
    let (col, row) = term
        .wait_for_text(ROW_OFF, STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        !config_text(&config).contains("git_https"),
        "off by default: nothing is written"
    );

    term.click(col + 4, row).unwrap();
    term.wait_for("the box ticked", STEP, |s| s.contains(ROW_ON))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    wait_config(&config, "held git_https = true", |t| {
        t.contains("git_https = true")
    });

    // The click put the keyboard on the row: Space turns it off again.
    term.send_keys("Space").unwrap();
    term.wait_for("the box cleared", STEP, |s| s.contains(ROW_OFF))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    wait_config(&config, "dropped git_https", |t| !t.contains("git_https"));
}

#[test]
fn a_second_profile_on_the_same_host_is_refused() {
    let both = format!("{}{}", profile("first", true), profile("second", false));
    let (mut term, config, _repo) = open_card("pty-settings-git-https-taken", &both);
    // The palette lands on the first connected profile: it has the box on.
    let (col, row) = term
        .wait_for_text(ROW_ON, STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Select the second profile in the list, then try its row.
    let (pcol, prow) = term
        .wait_for_text("second", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let _ = (col, row);
    term.click(pcol, prow).unwrap();
    let (col, row) = term
        .wait_for_text(ROW_OFF, STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(col + 4, row).unwrap();
    term.wait_for("the refusal", STEP, |s| {
        s.contains("already the git over HTTPS account of this host")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let text = config_text(&config);
    assert_eq!(text.matches("git_https = true").count(), 1, "{text}");
}
