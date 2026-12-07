//! The tab bar always ends with its `...` button (the tab picker) at the far
//! right, even when every tab fits; a click on it opens the tab picker.

mod common;

use std::time::Duration;

use gitpoulpi_session::GlobalSession;
use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);
const SESSION: &str = "pty-tab-bar-more";
const WIDTH: u16 = 160;

#[test]
fn the_ellipsis_ends_the_tab_bar_even_when_every_tab_fits() {
    let mut keep = Vec::new();
    let mut roots = Vec::new();
    for (name, subject) in [
        ("orbit", "orbit-only-commit"),
        ("comet", "comet-only-commit"),
    ] {
        let fx = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("f.txt", "x\n", subject)
            .unwrap()
            .build();
        let root = fx.root().parent().unwrap().join(name);
        std::fs::rename(fx.root(), &root).unwrap();
        keep.push(fx);
        roots.push(root);
    }
    let config = tempfile::tempdir().unwrap();
    let file = config
        .path()
        .join("sessions")
        .join(format!("{SESSION}.toml"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut s = GlobalSession::default();
    for r in &roots {
        s.open(r);
    }
    s.activate(0);
    s.save(&file).unwrap();

    let mut term: Terminal = common::launch(&roots[0])
        .session(SESSION)
        .config_dir(config.path())
        .size(WIDTH, 30)
        .no_exit_pause()
        .ready("orbit-only-commit")
        .mouse_capture()
        .spawn();
    // Both tabs fit: no scroll arrow, and still the `...` in the bar's last
    // cells (the button is " ... ", the glyph one cell before the bar's end,
    // which is the window frame's right border).
    let bar = term.text().lines().nth(1).unwrap_or("").to_string();
    assert!(bar.contains("orbit") && bar.contains("comet"), "{bar}");
    assert!(!bar.contains('\u{203A}'), "every tab fits: no arrow\n{bar}");
    let at = term
        .screen()
        .find_all("\u{2026}")
        .into_iter()
        .find(|(_, r)| *r == 1)
        .unwrap_or_else(|| panic!("no ... on the tab bar\n{}", term.text()));
    assert_eq!(at.0, WIDTH - 3, "at the far right\n{}", term.text());
    term.click(at.0, at.1).unwrap();
    term.wait_for("the tab picker", STEP, |s| {
        s.contains("Alt+Up/Down to reorder")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}
