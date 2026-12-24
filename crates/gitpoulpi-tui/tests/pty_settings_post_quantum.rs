//! Settings > Synchronization > Secure connections: the "Post-quantum key
//! exchange" checkbox (`general.post_quantum_tls`). On by default, a click
//! reaches `config.toml` in both directions, and the row says when to turn it
//! off. Real binary, temp config dir, driven by `xtask::pty`.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;

const STEP: Duration = Duration::from_secs(30);

fn stored(config: &tempfile::TempDir) -> String {
    std::fs::read_to_string(config.path().join("config.toml")).unwrap_or_default()
}

fn wait_stored(config: &tempfile::TempDir, wanted: &str) {
    let deadline = std::time::Instant::now() + STEP;
    while !stored(config).contains(wanted) {
        assert!(
            std::time::Instant::now() < deadline,
            "{wanted:?} never reached config.toml: {}",
            stored(config)
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn the_post_quantum_row_is_on_by_default_and_a_click_reaches_the_config_both_ways() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "initial commit")
        .unwrap()
        .build();
    let (mut term, config) = common::launch(repo.root())
        .session("pty-settings-post-quantum")
        .size(200, 70)
        .ready_when("the fixture loaded", |s| s.contains("initial commit"))
        .start();
    let (gear_col, gear_row) = term
        .wait_for_text("\u{2699}", STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    term.click(gear_col, gear_row).expect("click the gear");
    term.wait_for("Settings open", STEP, |s| {
        s.contains("Repo-specific settings")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    common::settings_page(&mut term, "Synchronization");
    common::scroll_settings_to(&mut term, "Secure connections", STEP);
    let (_, row) = common::scroll_settings_to(&mut term, "Post-quantum key exchange", STEP);
    let screen = term.screen();
    let line = screen.line(row);
    assert!(!line.contains("coming"), "{line}");
    let box_at = line.find("[x]").unwrap_or_else(|| {
        panic!("a checked box by default: {line}");
    });
    // Nothing was written: the default is the compiled-in one.
    assert!(!stored(&config).contains("post_quantum_tls"));
    let col = line[..box_at].chars().count() as u16;

    term.click(col + 1, row).expect("click the checkbox");
    wait_stored(&config, "post_quantum_tls = false");
    term.wait_for("the box unchecked", STEP, |s| {
        s.find("Post-quantum key exchange")
            .is_some_and(|(_, r)| s.line(r).contains("[ ]"))
    })
    .unwrap_or_else(|e| panic!("{e}"));

    term.click(col + 1, row).expect("click the checkbox again");
    wait_stored(&config, "post_quantum_tls = true");
}
