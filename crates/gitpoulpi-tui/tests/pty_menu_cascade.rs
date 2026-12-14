//! Context-menu submenus behave like a desktop's: the real binary, real
//! motion reports (`\x1b[<35;c;rM`, the any-event tracking the app has always
//! turned on), the Status pane's file menu and its `Ignore >` submenu.
//!
//! - resting on a submenu row opens the submenu beside it, the parent drawn;
//! - resting on another row closes it after the delay;
//! - a move inside the triangle toward the submenu, across a sibling
//!   submenu row, keeps it;
//! - the keys and the click still open and close it at once.
//!
//! Nothing located by a hard-coded coordinate; temp config and fixture repo.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(20);

/// Unique to the `Ignore >` submenu (the `Treat as binary >` one below it
/// starts with "This file").
const IGNORE_CHILD: &str = "Ignore 'a.txt'";
const IGNORE_ROW: &str = "Ignore \u{203A}";
const SIBLING_ROW: &str = "Treat as binary \u{203A}";
const SIBLING_CHILD: &str = "This file ('a.txt')";

fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .commit_file("b.txt", "two\n", "add b")
        .unwrap()
        .write_worktree("a.txt", b"one changed\n")
        .unwrap()
        .build()
}

fn launch(repo: &std::path::Path, session: &str) -> (Terminal, common::ConfigDir) {
    common::launch(repo)
        .session(session)
        .size(200, 50)
        .no_exit_pause()
        .ready_when("the fixture's log", |s| s.contains("add b"))
        .start()
}

/// Selects the WIP row and right-clicks `a.txt` in the Unstaged list; returns
/// the menu as drawn once git's binary check has settled its rows (the
/// `Treat as binary or text (checking...)` row is wider and goes).
fn open_file_menu(term: &mut Terminal) -> Screen {
    let (col, row) = term
        .wait_for_text("\u{25CC}", STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    term.click(col, row).unwrap();
    let needle = "\u{270E} a.txt";
    term.wait_for_text(needle, STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    common::right_click_text_until(term, needle, "the file menu", |s| {
        s.contains("Stash file") && s.contains(IGNORE_ROW)
    });
    term.wait_for("the settled file menu", STEP, |s| {
        s.contains(IGNORE_ROW) && s.contains(SIBLING_ROW)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

/// The menu as found on screen: the `Ignore >` row and the columns of the
/// menu's left and right borders on it.
struct Parent {
    row: u16,
    left: u16,
    right: u16,
}

fn parent(screen: &Screen) -> Parent {
    let (col, row) = screen.find(IGNORE_ROW).expect("the Ignore row");
    let right = (col..screen.cols())
        .find(|&c| {
            screen
                .cell(c, row)
                .is_some_and(|x| x.display() == "\u{2502}")
        })
        .expect("the menu's right border");
    Parent {
        row,
        left: col - 1,
        right,
    }
}

/// Which side the submenu opened on (it opens right of the parent, or left
/// with no room there): the parent's border it faces, and the direction
/// toward it.
fn near_edge(screen: &Screen, p: &Parent) -> (i32, i32) {
    let (child_col, _) = screen.find(IGNORE_CHILD).expect("the submenu");
    if child_col > p.right {
        (i32::from(p.right), 1)
    } else {
        (i32::from(p.left), -1)
    }
}

fn col(c: i32) -> u16 {
    u16::try_from(c).expect("on screen")
}

/// Moves onto the `Ignore >` row, a few cells inside the menu, and waits for
/// its submenu.
fn hover_open(term: &mut Terminal) -> Parent {
    let screen = open_file_menu(term);
    let p = parent(&screen);
    term.move_to(p.left + 4, p.row).unwrap();
    term.wait_for(
        "the Ignore submenu, opened by the resting pointer",
        STEP,
        |s| s.contains(IGNORE_CHILD) && s.contains("Stash file"),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    p
}

#[test]
fn hovering_a_submenu_row_opens_the_submenu_beside_it_and_the_parent_stays() {
    let repo = fixture();
    let (mut term, _config) = launch(repo.root(), "pty-cascade-open");
    let p = hover_open(&mut term);
    let screen = term.screen();
    let (child_col, child_row) = screen.find(IGNORE_CHILD).unwrap();
    assert_eq!(
        child_row,
        p.row,
        "the submenu's first row is level with its parent row\n{}",
        screen.text()
    );
    let child_end = child_col + IGNORE_CHILD.len() as u16;
    assert!(
        child_col > p.right || child_end < p.left,
        "the submenu is beside the parent's frame, not over it\n{}",
        screen.text()
    );
    let line = screen.line(p.row);
    assert!(
        line.contains(IGNORE_ROW) && line.contains(IGNORE_CHILD),
        "{line:?}"
    );
    for parent_row in ["Discard changes...", "Stash file", "Copy file path"] {
        assert!(
            screen.contains(parent_row),
            "the parent lost {parent_row:?}"
        );
    }
}

#[test]
fn resting_on_another_row_closes_the_submenu_after_the_delay() {
    let repo = fixture();
    let (mut term, _config) = launch(repo.root(), "pty-cascade-close");
    let p = hover_open(&mut term);
    // Straight up, away from the submenu, onto the row above.
    term.move_to(p.left + 4, p.row - 1).unwrap();
    // Not at once: the pointer has not rested yet.
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        term.screen().contains(IGNORE_CHILD),
        "the submenu closed before the delay\n{}",
        term.text()
    );
    term.wait_for("the submenu closed by the resting pointer", STEP, |s| {
        !s.contains(IGNORE_CHILD) && s.contains("Stash file")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

#[test]
fn a_diagonal_move_toward_the_submenu_keeps_it_across_a_sibling_row() {
    let repo = fixture();
    let (mut term, _config) = launch(repo.root(), "pty-cascade-triangle");
    let p = hover_open(&mut term);
    let screen = term.screen();
    let below = screen.line(p.row + 1);
    assert!(
        below.contains(SIBLING_ROW),
        "the row under Ignore is the sibling submenu: {below:?}"
    );
    let (near, dir) = near_edge(&screen, &p);
    let (row, pace) = (p.row, Duration::from_millis(100));
    // Along the open row to six cells from the border the submenu hangs on.
    term.move_to(col(near - 6 * dir), row).unwrap();
    std::thread::sleep(pace);
    // One cell down and toward the submenu, onto `Treat as binary >`, then
    // along that row toward it: more than the delay passes on the sibling
    // row, but every move aims at the open submenu, so it never takes over.
    let mut at = near - 5 * dir;
    term.move_to(col(at), row + 1).unwrap();
    while (near - at).abs() > 2 {
        std::thread::sleep(pace);
        at += dir;
        term.move_to(col(at), row + 1).unwrap();
    }
    std::thread::sleep(pace);
    // Over the parent's border, into the submenu's second row.
    term.move_to(col(near), row + 1).unwrap();
    std::thread::sleep(pace);
    term.move_to(col(near + 3 * dir), row + 1).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let screen = term.screen();
    assert!(
        screen.contains(IGNORE_CHILD) && !screen.contains(SIBLING_CHILD),
        "the sibling took over while the pointer travelled to the submenu\n{}",
        screen.text()
    );
}

#[test]
fn keys_and_clicks_still_open_and_close_the_submenu_at_once() {
    let repo = fixture();
    let (mut term, _config) = launch(repo.root(), "pty-cascade-keys");
    let screen = open_file_menu(&mut term);
    // The keyboard: Down to `Ignore >` (the cursor starts on the first row,
    // under the frame's top), Right opens it beside the parent, Left closes
    // it.
    let (col, row) = screen.find(IGNORE_ROW).unwrap();
    let top = (0..row)
        .rev()
        .find(|&y| {
            screen
                .cell(col - 1, y)
                .is_some_and(|c| c.display() == "\u{256D}")
        })
        .expect("the menu's top-left corner");
    for _ in 0..row - top - 1 {
        term.send_keys("Down").unwrap();
    }
    term.send_keys("Right").unwrap();
    let screen = term
        .wait_for("Right opened the submenu", STEP, |s| {
            s.contains(IGNORE_CHILD) && s.contains("Stash file")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (_, row) = screen.find(IGNORE_ROW).unwrap();
    assert_eq!(screen.find(IGNORE_CHILD).unwrap().1, row);
    term.send_keys("Left").unwrap();
    term.wait_for("Left closed it, the menu stays", STEP, |s| {
        !s.contains(IGNORE_CHILD) && s.contains("Stash file")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Esc closes a submenu first, then the menu.
    term.send_keys("Right").unwrap();
    term.wait_for("Right again", STEP, |s| s.contains(IGNORE_CHILD))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Esc").unwrap();
    term.wait_for("Esc closed the submenu only", STEP, |s| {
        !s.contains(IGNORE_CHILD) && s.contains("Stash file")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // The mouse: a click opens it at once (no delay to wait out), a click
    // on its row runs it.
    let screen = term.screen();
    let (col, row) = screen.find(IGNORE_ROW).unwrap();
    term.click(col + 1, row).unwrap();
    let screen = term
        .wait_for("the click opened it", Duration::from_secs(5), |s| {
            s.contains(IGNORE_CHILD)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = screen.find("All files with the extension '.txt'").unwrap();
    term.click(col + 1, row).unwrap();
    term.wait_for("the row ran: the rule-file picker", STEP, |s| {
        s.contains("add to which file?")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}
