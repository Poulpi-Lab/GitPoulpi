//! The Log's `+N` popup as a drop target and a drop source, end to end
//! through a pty (`xtask::pty`): the real binary, the real daemon, real `git`.
//!
//! A ref carried over a row's `+N` chip opens that commit's popup (a held
//! button sends `Drag`, never `Moved`, so the hover rules do not run); a drop
//! on one of its rows names that ref exactly, with no "which ref?" step; the
//! popup closes once the drag leaves both the chip and the popup. The
//! keyboard twin: with the popup open, `m` marks its selected row and
//! `Shift+M` drops the marked ref on it, and so do the palette's commands.
//!
//! Nothing is located by a hard-coded coordinate.

mod common;

use common::git_trimmed as git;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(20);
const COLS: u16 = 200;
const ROWS: u16 = 50;
/// The Refs pane is 20% of 200 columns.
const SIDEBAR_RIGHT: u16 = 40;
/// Past the Log's columns: the right panel starts there.
const LOG_RIGHT: u16 = 140;
/// A row of the drop menu (the drag banner also names the pair, so the
/// title alone does not prove the menu is up). `test` is behind both.
const FF_MASTER: &str = "Fast-forward test to master";

/// `main`: first .. fourth. `fix_mentions` and `master` on `fourth` too, so
/// that row shows `fix_mentions +2` and its popup lists `main` and `master`
/// on the two rows below it. `test` (checked out, clean) on `first`, three
/// rows down: the popup never covers its pill.
fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "first")
        .unwrap()
        .commit_file("b.txt", "two\n", "second")
        .unwrap()
        .commit_file("c.txt", "three\n", "third")
        .unwrap()
        .commit_file("d.txt", "four\n", "fourth")
        .unwrap()
        .build();
    let root = repo.root().to_path_buf();
    git(&root, &["branch", "fix_mentions"]);
    git(&root, &["branch", "master"]);
    git(&root, &["branch", "test", "HEAD~3"]);
    git(&root, &["checkout", "-q", "test"]);
    repo
}

fn launch(repo: &Path, session: &str, config: &Path) -> Terminal {
    common::launch(repo)
        .session(session)
        .config_dir(config)
        .size(COLS, ROWS)
        .ready_when("the fixture's log and its +2 chip", |s| {
            chip(s).is_some() && s.contains("fix_mentions")
        })
        .spawn()
}

/// The Log row whose message is `commit` (not the sidebar).
fn log_row(screen: &Screen, commit: &str) -> Option<u16> {
    screen
        .find_all(commit)
        .into_iter()
        .find(|(col, _)| *col > SIDEBAR_RIGHT && *col < LOG_RIGHT)
        .map(|(_, row)| row)
}

/// The `+2` chip on the row of `fourth`.
fn chip(screen: &Screen) -> Option<(u16, u16)> {
    let row = log_row(screen, "fourth")?;
    screen
        .find_all("+2")
        .into_iter()
        .find(|(col, r)| *r == row && *col > SIDEBAR_RIGHT && *col < LOG_RIGHT)
}

/// The popup row `label`: in the Log, on one of the two rows under `fourth`.
fn popup_row(screen: &Screen, label: &str) -> Option<(u16, u16)> {
    let top = log_row(screen, "fourth")?;
    screen.find_all(label).into_iter().find(|(col, row)| {
        *col > SIDEBAR_RIGHT && *col < LOG_RIGHT && (top + 1..=top + 2).contains(row)
    })
}

/// The popup is up: its first row (`main`) under the chip's row, and the
/// chip itself gone (the row's pill widens to the popup and drops its `+N`
/// while that commit's popup is open). The drag's ghost label can sit over
/// the second row, so it is not looked at.
fn popup_open(screen: &Screen) -> bool {
    popup_row(screen, "main").is_some() && chip(screen).is_none()
}

/// The popup is closed: the `+2` chip is back on its row.
fn popup_closed(screen: &Screen) -> bool {
    chip(screen).is_some()
}

/// The Log pill `label` on the row of `commit`.
fn pill(screen: &Screen, commit: &str, label: &str) -> Option<(u16, u16)> {
    let row = log_row(screen, commit)?;
    screen
        .find_all(label)
        .into_iter()
        .find(|(col, r)| *r == row && *col > SIDEBAR_RIGHT && *col < LOG_RIGHT)
}

fn sidebar_below(screen: &Screen, needle: &str, from: u16) -> Option<(u16, u16)> {
    screen
        .find_all(needle)
        .into_iter()
        .filter(|(col, row)| *col < SIDEBAR_RIGHT && *row > from)
        .min_by_key(|(_, row)| *row)
}

/// The sidebar cell of the LOCAL branch `label`.
fn local_row(screen: &Screen, label: &str) -> Option<(u16, u16)> {
    let header = sidebar_below(screen, "LOCAL (", 0)?.1;
    sidebar_below(screen, label, header)
}

fn wait<T>(term: &Terminal, what: &str, find: impl Fn(&Screen) -> Option<T>) -> T {
    term.wait_for(what, STEP, |s| find(s).is_some())
        .map(|s| find(&s).unwrap())
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

fn wait_until(term: &Terminal, what: &str, ok: impl Fn(&Screen) -> bool) {
    term.wait_for(what, STEP, ok)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

fn sidebar_marked(line: &str) -> bool {
    line.chars()
        .take(SIDEBAR_RIGHT as usize)
        .any(|c| c == '\u{25C6}')
}

fn mark_on(s: &Screen, label: &str) -> bool {
    local_row(s, label).is_some_and(|(_, row)| sidebar_marked(&s.line(row)))
}

fn marked_rows(s: &Screen) -> usize {
    (0..s.rows())
        .filter(|r| sidebar_marked(&s.line(*r)))
        .count()
}

/// Presses on the sidebar's `test` and carries it onto the `+2` chip: the
/// popup opens.
fn carry_test_onto_the_chip(term: &mut Terminal) {
    let from = wait(term, "test under LOCAL", |s| local_row(s, "test"));
    let at = wait(term, "the +2 chip", chip);
    term.press(from.0 + 1, from.1).unwrap();
    term.drag_to(from.0 + 3, from.1).unwrap();
    term.drag_to(at.0 + 1, at.1).unwrap();
    wait_until(term, "the popup opened by the carried ref", popup_open);
}

#[test]
fn a_ref_carried_over_the_chip_opens_the_popup_and_drops_on_its_row_exactly() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "popup-drop-exact", config.path());

    carry_test_onto_the_chip(&mut term);
    let master = wait(&term, "the master row", |s| popup_row(s, "master"));
    term.drag_to(master.0 + 1, master.1).unwrap();
    wait_until(&term, "the banner naming master", |s| {
        s.contains("master - release to drop")
    });
    term.release(master.0 + 1, master.1).unwrap();
    wait_until(&term, "the drop menu for master", |s| {
        s.contains("test \u{25B8} master") && s.contains(FF_MASTER)
    });
    let screen = term.screen();
    assert!(
        !screen.contains("which ref?"),
        "a popup row is exact: no picker\n{}",
        term.text()
    );
    wait_until(&term, "the drop menu replaces the popup", popup_closed);
}

#[test]
fn the_popup_a_drag_opened_closes_once_the_drag_leaves_chip_and_popup() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "popup-drop-leave", config.path());

    carry_test_onto_the_chip(&mut term);
    // Inside the popup: it stays.
    let main = wait(&term, "the main row", |s| popup_row(s, "main"));
    term.drag_to(main.0 + 1, main.1).unwrap();
    wait_until(&term, "the banner naming main", |s| {
        s.contains("main - release to drop")
    });
    assert!(popup_open(&term.screen()), "{}", term.text());
    // Off both, on the message of a row the popup does not cover.
    let away = wait(&term, "the first row", |s| log_row(s, "first"));
    let message = term
        .screen()
        .find_all("first")
        .into_iter()
        .find(|(c, r)| *r == away && *c > SIDEBAR_RIGHT && *c < LOG_RIGHT)
        .unwrap();
    term.drag_to(message.0 + 2, message.1).unwrap();
    wait_until(&term, "the popup closed", popup_closed);
    term.release(message.0 + 2, message.1).unwrap();
    wait_until(&term, "the drag canceled", |s| {
        s.contains("drag of test canceled")
    });
}

#[test]
fn a_ref_dragged_out_of_a_popup_row_drops_on_another_pill() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "popup-drop-source", config.path());

    // The hover popup.
    let at = wait(&term, "the +2 chip", chip);
    term.move_to(at.0 + 1, at.1).unwrap();
    let master = wait(&term, "the hover popup's master row", |s| {
        popup_row(s, "master")
    });
    term.move_to(master.0 + 1, master.1).unwrap();
    let target = wait(&term, "the test pill on first", |s| {
        pill(s, "first", "test")
    });
    term.press(master.0 + 1, master.1).unwrap();
    term.drag_to(master.0 + 3, master.1).unwrap();
    term.drag_to(target.0 + 1, target.1).unwrap();
    wait_until(&term, "the banner naming test", |s| {
        s.contains("test - release to drop")
    });
    term.release(target.0 + 1, target.1).unwrap();
    wait_until(&term, "the drop menu master onto test", |s| {
        s.contains("master \u{25B8} test") && s.contains(FF_MASTER)
    });
}

/// Selects the commit `commit` in the Log and opens its popup with Right.
fn open_popup_from_keyboard(term: &mut Terminal, commit: &str) {
    let row = wait(term, commit, |s| log_row(s, commit));
    let cell = term
        .screen()
        .find_all(commit)
        .into_iter()
        .find(|(c, r)| *r == row && *c > SIDEBAR_RIGHT && *c < LOG_RIGHT)
        .unwrap();
    term.click(cell.0 + 1, cell.1).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    term.send_keys("Right").unwrap();
    wait_until(term, "the keyboard popup", popup_open);
}

/// Marks the LOCAL branch `label` in the Refs pane.
fn mark_in_refs(term: &mut Terminal, label: &str) {
    let (c, r) = wait(term, "the sidebar row", |s| local_row(s, label));
    term.click(c + 1, r).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    term.send_keys("m").unwrap();
    wait_until(term, "the mark", |s| mark_on(s, label));
}

#[test]
fn keys_m_and_shift_m_mark_and_drop_on_the_popup_row() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "popup-drop-keys", config.path());

    // `m` on the popup marks its selected row (main), not the Log's file mode.
    open_popup_from_keyboard(&mut term, "fourth");
    term.send_keys("m").unwrap();
    wait_until(&term, "main marked from the popup", |s| {
        mark_on(s, "main") && s.contains("main marked: go to a target and press")
    });
    term.send_keys("Esc").unwrap();
    wait_until(&term, "the popup closed", popup_closed);

    // A ref marked in the Refs pane (the mark moves), dropped with Shift+M
    // on the second row.
    mark_in_refs(&mut term, "test");
    assert_eq!(marked_rows(&term.screen()), 1, "{}", term.text());
    open_popup_from_keyboard(&mut term, "fourth");
    term.send_keys("Down").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    term.send_keys("M").unwrap();
    wait_until(&term, "the drop menu on master, the mark spent", |s| {
        s.contains("test \u{25B8} master") && s.contains(FF_MASTER) && marked_rows(s) == 0
    });
    let screen = term.screen();
    assert!(!screen.contains("which ref?"), "{}", term.text());
    wait_until(&term, "the drop menu replaces the popup", popup_closed);
}

#[test]
fn the_palette_drops_on_the_popup_row_while_it_is_open() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "popup-drop-palette", config.path());

    mark_in_refs(&mut term, "test");
    open_popup_from_keyboard(&mut term, "fourth");
    term.send_keys("C-p").unwrap();
    term.send_text("Drop Marked Ref Here").unwrap();
    wait_until(&term, "the palette row", |s| {
        s.contains("Refs: Drop Marked Ref Here...")
    });
    term.send_keys("Enter").unwrap();
    wait_until(&term, "the drop menu on main", |s| {
        s.contains("test \u{25B8} main")
            && s.contains("Fast-forward test to main")
            && marked_rows(s) == 0
    });
}
