//! The Refs pane's section menu (right click on a section's header): "Maximize
//! this section" / "Restore sections", and "Hide all" / "Show all" of the
//! LOCAL and TAGS sections, which act on the Log graph's hidden-ref state, the
//! same one the per-ref eye writes.
//!
//! The real TUI in a pty, real `git`.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const COLS: u16 = 200;
const ROWS: u16 = 50;
const SIDEBAR_RIGHT: u16 = 40;
/// `HIDDEN_IN_GRAPH_MARK` in `gitpoulpi_tui`: the gutter mark of a hidden ref.
const HIDDEN: &str = "\u{2298}";

fn fixture() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit("trunk work")
        .unwrap()
        .branch("feature-alpha")
        .unwrap()
        .commit("alpha work")
        .unwrap()
        .checkout("main")
        .unwrap()
        .branch("feature-beta")
        .unwrap()
        .commit("beta work")
        .unwrap()
        .checkout("main")
        .unwrap()
        .tag("release-one")
        .unwrap()
        .build()
}

fn launch(repo: &FixtureRepo, session: &str) -> Terminal {
    let config = tempfile::tempdir().unwrap();
    let term = common::launch(repo.root())
        .session(session)
        .config_dir(config.path())
        .size(COLS, ROWS)
        .ready_when("the Log and the sections", |s| {
            s.contains("alpha work") && s.contains("beta work") && sidebar_has(s, "release-one")
        })
        .spawn();
    // The config directory lives as long as the process; keep it around.
    std::mem::forget(config);
    term
}

fn sidebar_has(screen: &Screen, label: &str) -> bool {
    screen
        .find_all(label)
        .into_iter()
        .any(|(col, _)| col < SIDEBAR_RIGHT)
}

/// The sidebar's header row of the section titled `title` ("LOCAL (").
fn header(screen: &Screen, title: &str) -> Option<(u16, u16)> {
    screen
        .find_all(title)
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT)
}

/// A ref name drawn right of the sidebar: a pill of the Log's graph.
fn pill_in_log(screen: &Screen, name: &str) -> bool {
    screen
        .find_all(name)
        .into_iter()
        .any(|(col, _)| col >= SIDEBAR_RIGHT)
}

/// Whether a sidebar row carries both `label` and the hidden mark.
fn marked(screen: &Screen, label: &str) -> bool {
    let marks: Vec<u16> = screen
        .find_all(HIDDEN)
        .into_iter()
        .filter(|(col, _)| *col < SIDEBAR_RIGHT)
        .map(|(_, row)| row)
        .collect();
    screen
        .find_all(label)
        .into_iter()
        .any(|(col, row)| col < SIDEBAR_RIGHT && marks.contains(&row))
}

fn menu_row(s: &Screen, label: &str) -> Option<(u16, u16)> {
    s.find_all(label)
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT + 30)
}

fn open_section_menu(term: &mut Terminal, title: &str) {
    let (col, row) = header(&term.screen(), title)
        .unwrap_or_else(|| panic!("no {title:?} header\n{}", term.text()));
    term.right_click(col + 1, row).unwrap();
}

fn choose(term: &mut Terminal, label: &str) {
    let screen = term
        .wait_for(&format!("the menu row {label:?}"), STEP, |s| {
            menu_row(s, label).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = menu_row(&screen, label).unwrap();
    term.click(col + 1, row).unwrap();
}

#[test]
fn maximize_a_section_folds_the_others_and_restore_brings_them_back() {
    let repo = fixture();
    let mut term = launch(&repo, "refs-section-max");
    let before = term.screen();
    let tags_before = header(&before, "TAGS (").expect("the TAGS header");
    assert!(sidebar_has(&before, "release-one"));

    open_section_menu(&mut term, "LOCAL (");
    choose(&mut term, "Maximize this section");
    let screen = term
        .wait_for("TAGS folded to its header", STEP, |s| {
            header(s, "TAGS (").is_some() && !sidebar_has(s, "release-one")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // The LOCAL rows are still there and the folded TAGS header sits at the
    // bottom of the pane: LOCAL took every row the others gave up.
    assert!(sidebar_has(&screen, "feature-alpha"));
    let tags_now = header(&screen, "TAGS (").unwrap();
    assert!(
        tags_now.1 > tags_before.1 && tags_now.1 + 8 >= ROWS,
        "TAGS header should drop to the pane's bottom: {tags_before:?} -> {tags_now:?}\n{}",
        screen.text()
    );

    // The same row, now reading "Restore sections".
    open_section_menu(&mut term, "LOCAL (");
    choose(&mut term, "Restore sections");
    term.wait_for("the sections back", STEP, |s| {
        sidebar_has(s, "release-one")
            && header(s, "TAGS (").is_some_and(|(_, r)| r == tags_before.1)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

#[test]
fn the_palette_row_maximizes_the_focused_section_and_escape_restores() {
    let repo = fixture();
    let mut term = launch(&repo, "refs-section-max-key");
    term.send_keys("C-p").unwrap();
    term.wait_for_text("Command Palette", STEP).unwrap();
    term.send_text("Focus Refs > Tags").unwrap();
    term.wait_for("the entry", STEP, |s| {
        s.contains("Navigation: Focus Refs > Tags")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    term.wait_for("the palette closed", STEP, |s| {
        !s.contains("Command Palette")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("C-p").unwrap();
    term.wait_for_text("Command Palette", STEP).unwrap();
    term.send_text("Refs: Maximize Section").unwrap();
    term.wait_for("the entry", STEP, |s| s.contains("Refs: Maximize Section"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    term.wait_for("LOCAL folded, TAGS holding the pane", STEP, |s| {
        header(s, "LOCAL (").is_some()
            && !sidebar_has(s, "feature-alpha")
            && sidebar_has(s, "release-one")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Escape").unwrap();
    term.wait_for("Esc put the sections back", STEP, |s| {
        sidebar_has(s, "feature-alpha") && sidebar_has(s, "release-one")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

#[test]
fn hide_all_local_branches_empties_the_graph_pills_and_show_all_brings_them_back() {
    let repo = fixture();
    let mut term = launch(&repo, "refs-section-hide-all");
    let screen = term.screen();
    assert!(
        pill_in_log(&screen, "feature-alpha") && pill_in_log(&screen, "feature-beta"),
        "the Log starts with the branch pills\n{}",
        screen.text()
    );

    open_section_menu(&mut term, "LOCAL (");
    choose(&mut term, "Hide all local branches");
    term.wait_for("every pill gone, every row marked", STEP, |s| {
        !pill_in_log(s, "feature-alpha")
            && !pill_in_log(s, "feature-beta")
            && marked(s, "feature-alpha")
            && marked(s, "feature-beta")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    // Everything is hidden now: the Hide row is grayed with its reason.
    open_section_menu(&mut term, "LOCAL (");
    term.wait_for("the grayed Hide row", STEP, |s| {
        s.contains("all are already hidden")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    choose(&mut term, "Show all local branches");
    term.wait_for("the pills and the eyes back", STEP, |s| {
        pill_in_log(s, "feature-alpha")
            && pill_in_log(s, "feature-beta")
            && !marked(s, "feature-alpha")
            && !marked(s, "feature-beta")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}

#[test]
fn hide_all_tags_marks_the_tag_rows_and_show_all_clears_them() {
    let repo = fixture();
    let mut term = launch(&repo, "refs-section-hide-tags");
    assert!(!marked(&term.screen(), "release-one"));
    open_section_menu(&mut term, "TAGS (");
    choose(&mut term, "Hide all tags");
    term.wait_for("the tag marked hidden", STEP, |s| marked(s, "release-one"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    open_section_menu(&mut term, "TAGS (");
    choose(&mut term, "Show all tags");
    term.wait_for("the tag shown again", STEP, |s| {
        sidebar_has(s, "release-one") && !marked(s, "release-one")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.stop().unwrap();
}
