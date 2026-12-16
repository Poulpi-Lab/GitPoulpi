//! The Refs pane's sections share its whole height and can be put in any
//! order: a drag on the line between two sections takes the room from its
//! neighbours, the section menu's Move up / Move down, a drag of a header
//! (with the line it would land on marked and a ghost of the header under
//! the pointer; let go outside the pane, it moves nothing), `Ctrl+N Shift+Up` / `Shift+Down`
//! and the palette's reset; the order is kept per repository across a
//! restart. Each ref row carries its kind icon.
//!
//! The real TUI in a pty, real `git`.

mod common;

use common::git_ok;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(20);
const COLS: u16 = 120;
const ROWS: u16 = 34;
const SIDEBAR_RIGHT: u16 = 24;
/// `BRANCH_ROW_ICON` and `TAG_ROW_ICON` in `gitpoulpi_tui::theme`.
const BRANCH_ICON: &str = "\u{2387}";
const TAG_ICON: &str = "\u{25CA}";
/// The glyph that opens a carried section's ghost (`section_drag::ghost_label`).
const GHOST: &str = "\u{21C5}";

fn fixture() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "initial")
        .unwrap()
        .commit_file("b.txt", "two\n", "second")
        .unwrap()
        .build();
    let root = repo.root().to_path_buf();
    for name in ["alpha", "bravo", "charlie"] {
        git_ok(&root, &["branch", name]);
    }
    for name in ["v1.0", "v2.0"] {
        git_ok(&root, &["tag", name]);
    }
    repo
}

fn launch(repo: &Path, session: &str, config: &Path) -> Terminal {
    common::launch(repo)
        .session(session)
        .config_dir(config)
        .no_exit_pause()
        .size(COLS, ROWS)
        .ready_when("the log and the sidebar sections", |s| {
            s.contains("second")
                && header_row(s, "LOCAL (").is_some()
                && header_row(s, "TAGS (").is_some()
        })
        .spawn()
}

fn exit(mut term: Terminal) {
    term.send_keys("q").unwrap();
    for _ in 0..100 {
        if term.exited() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = term.stop();
}

fn header_row(screen: &Screen, header: &str) -> Option<u16> {
    screen
        .find_all(header)
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT)
        .map(|(_, row)| row)
}

fn header(screen: &Screen, title: &str) -> (u16, u16) {
    screen
        .find_all(title)
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT)
        .unwrap_or_else(|| panic!("no {title:?} header\n{}", screen.text()))
}

/// The sections top to bottom, as their header rows say.
fn order(screen: &Screen) -> Vec<&'static str> {
    let mut found: Vec<(u16, &'static str)> = ["LOCAL (", "REMOTE (", "TAGS ("]
        .into_iter()
        .filter_map(|t| header_row(screen, t).map(|row| (row, t)))
        .collect();
    found.sort();
    found.into_iter().map(|(_, t)| t).collect()
}

fn wait_order(term: &Terminal, want: &[&str]) -> Screen {
    term.wait_for(&format!("the sections in the order {want:?}"), STEP, |s| {
        order(s) == want
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

fn settle(term: &Terminal) -> Screen {
    term.wait_for_stable(Duration::from_millis(400), STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

/// The ghost of a carried header: the move glyph then `title` on one row,
/// right of column `from`. `(col, row)` of the glyph.
fn ghost(screen: &Screen, title: &str, from: u16) -> Option<(u16, u16)> {
    screen.find_all(GHOST).into_iter().find(|(col, row)| {
        *col > from
            && screen
                .line(*row)
                .split(GHOST)
                .nth(1)
                .is_some_and(|rest| rest.contains(title))
    })
}

/// The `n`th character of a screen row (cells hold one character each in
/// the sidebar's borders).
fn char_at(screen: &Screen, col: u16, row: u16) -> Option<String> {
    screen.cell(col, row).map(|c| c.text.clone())
}

/// The row of the Refs pane's own bottom border (its `╰` in column 1).
fn pane_bottom(screen: &Screen) -> u16 {
    (2..screen.rows())
        .find(|r| char_at(screen, 1, *r).as_deref() == Some("\u{2570}"))
        .unwrap_or_else(|| panic!("no Refs pane bottom\n{}", screen.text()))
}

/// Whether the last section closes right on the pane's bottom: its own
/// bottom border (`╰` in column 2) on the row above, or its folded header
/// there.
fn last_section_closes_the_pane(screen: &Screen) -> bool {
    let bottom = pane_bottom(screen);
    let above = char_at(screen, 2, bottom - 1);
    above.as_deref() == Some("\u{2570}") || above.as_deref() == Some("\u{256d}")
}

fn menu_row(s: &Screen, label: &str) -> Option<(u16, u16)> {
    s.find_all(label)
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT + 40)
}

fn open_section_menu(term: &mut Terminal, title: &str) {
    let (col, row) = header(&term.screen(), title);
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

fn palette(term: &mut Terminal, query: &str, entry: &str) {
    term.send_keys("C-p").unwrap();
    term.send_text(query).unwrap();
    term.wait_for("the palette entry", STEP, |s| s.contains(entry))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Enter").unwrap();
}

fn saved_state(repo: &FixtureRepo) -> String {
    std::fs::read_to_string(repo.state_dir().join("repo-state.toml")).unwrap_or_default()
}

fn wait_saved(repo: &FixtureRepo, what: &str, ok: impl Fn(&str) -> bool) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let state = saved_state(repo);
        if ok(&state) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for {what}\n{state}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A sidebar row holding `name` also holds `icon` right before it.
fn row_has_icon(screen: &Screen, name: &str, icon: &str) -> bool {
    screen
        .find_all(name)
        .into_iter()
        .filter(|(col, _)| *col < SIDEBAR_RIGHT)
        .any(|(_, row)| screen.line(row).contains(&format!("{icon} {name}")))
}

#[test]
fn the_sections_fill_the_pane_and_a_line_drag_takes_from_the_neighbours() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "order-fill", config.path());

    // Nothing blank under the last section.
    let screen = settle(&term);
    assert!(last_section_closes_the_pane(&screen), "{}", screen.text());
    // The kind icons, before the names: branches and tags alike.
    for name in ["alpha", "bravo", "main"] {
        assert!(
            row_has_icon(&screen, name, BRANCH_ICON),
            "{name}\n{}",
            screen.text()
        );
    }
    for name in ["v1.0", "v2.0"] {
        assert!(
            row_has_icon(&screen, name, TAG_ICON),
            "{name}\n{}",
            screen.text()
        );
    }

    // A folded REMOTE is its header alone; the others take its room.
    let (col, row) = header(&screen, "REMOTE (");
    term.click(col + 1, row).unwrap();
    term.wait_for("REMOTE folded", STEP, |s| !s.contains("(none)"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let screen = settle(&term);
    assert!(last_section_closes_the_pane(&screen), "{}", screen.text());
    let remote = header_row(&screen, "REMOTE (").unwrap();
    let tags = header_row(&screen, "TAGS (").unwrap();
    assert_eq!(
        tags,
        remote + 1,
        "a folded section is one row\n{}",
        screen.text()
    );

    // The line under LOCAL, dragged down three rows: LOCAL grows, TAGS (the
    // next open section) gives the rows, the pane stays full.
    let border = remote - 1;
    term.drag((6, border), (6, border + 3)).unwrap();
    let screen = term
        .wait_for("REMOTE three rows lower", STEP, |s| {
            header_row(s, "REMOTE (") == Some(remote + 3)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(header_row(&screen, "TAGS ("), Some(tags + 3));
    let screen = settle(&term);
    assert!(last_section_closes_the_pane(&screen), "{}", screen.text());

    // The keyboard twin: Ctrl+N - on LOCAL gives a row back to TAGS.
    let local = header_row(&screen, "LOCAL (").unwrap();
    term.click(8, local + 1).unwrap();
    term.send_keys("C-n").unwrap();
    term.wait_for("the Ctrl+N hint", STEP, |s| s.contains("Esc to cancel"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("-").unwrap();
    term.wait_for("TAGS one row higher", STEP, |s| {
        header_row(s, "TAGS (") == Some(tags + 2)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let screen = settle(&term);
    assert!(last_section_closes_the_pane(&screen), "{}", screen.text());
    exit(term);
}

#[test]
fn the_section_menu_moves_a_section_and_the_ends_stay_put() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "order-menu", config.path());
    wait_order(&term, &["LOCAL (", "REMOTE (", "TAGS ("]);

    // The first section: Move up grayed, Move down not.
    open_section_menu(&mut term, "LOCAL (");
    let screen = term
        .wait_for("the move rows", STEP, |s| {
            menu_row(s, "Move up").is_some() && menu_row(s, "Move down").is_some()
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let fg = |label: &str| {
        let (col, row) = menu_row(&screen, label).unwrap();
        screen.cell(col, row).unwrap().fg
    };
    assert_ne!(fg("Move up"), fg("Move down"), "{}", screen.text());
    // Nothing moved yet: the reset is grayed the same way.
    assert_eq!(
        fg("Reset section order"),
        fg("Move up"),
        "{}",
        screen.text()
    );
    choose(&mut term, "Move down");
    wait_order(&term, &["REMOTE (", "LOCAL (", "TAGS ("]);

    // At the top, Move up is grayed: choosing it changes nothing.
    open_section_menu(&mut term, "REMOTE (");
    choose(&mut term, "Move up");
    settle(&term);
    term.send_keys("Esc").unwrap();
    let screen = settle(&term);
    assert_eq!(order(&screen), ["REMOTE (", "LOCAL (", "TAGS ("]);

    // At the bottom, Move down likewise.
    open_section_menu(&mut term, "TAGS (");
    choose(&mut term, "Move down");
    settle(&term);
    term.send_keys("Esc").unwrap();
    let screen = settle(&term);
    assert_eq!(order(&screen), ["REMOTE (", "LOCAL (", "TAGS ("]);

    open_section_menu(&mut term, "TAGS (");
    choose(&mut term, "Move up");
    wait_order(&term, &["REMOTE (", "TAGS (", "LOCAL ("]);
    exit(term);
}

#[test]
fn a_dragged_header_lands_on_the_marked_line_and_the_order_survives_a_restart() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "order-drag", config.path());
    let screen = wait_order(&term, &["LOCAL (", "REMOTE (", "TAGS ("]);

    // Carry TAGS above LOCAL: while it moves, LOCAL's top line is the mark.
    let (col, tags) = header(&screen, "TAGS (");
    let local = header_row(&screen, "LOCAL (").unwrap();
    term.press(col + 1, tags).unwrap();
    term.drag_to(col + 1, tags - 2).unwrap();
    term.drag_to(col + 1, local).unwrap();
    let screen = term
        .wait_for("the drop line on LOCAL's header and the ghost", STEP, |s| {
            char_at(s, 2, local).as_deref() == Some("\u{250f}") && ghost(s, "TAGS", col).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // The ghost is next to the pointer, never on the drop line's row, and
    // drawn on the accent (a fill the plain sidebar rows do not have).
    let (gx, gy) = ghost(&screen, "TAGS", col).unwrap();
    assert!(gy.abs_diff(local) <= 2 && gy != local, "{}", screen.text());
    assert!(gx <= col + 4, "{}", screen.text());
    let fill = screen.cell(gx, gy).unwrap().bg;
    assert_ne!(fill, screen.cell(col + 1, local + 1).unwrap().bg);
    // It follows the pointer down a row.
    term.drag_to(col + 1, local + 1).unwrap();
    term.wait_for("the ghost a row lower", STEP, |s| {
        ghost(s, "TAGS", col).is_some_and(|(_, y)| y != gy)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.drag_to(col + 1, local).unwrap();
    term.release(col + 1, local).unwrap();
    wait_order(&term, &["TAGS (", "LOCAL (", "REMOTE ("]);
    // The mark and the ghost go with the drag.
    let screen = settle(&term);
    assert!(!screen.text().contains('\u{250f}'), "{}", screen.text());
    assert!(!screen.text().contains(GHOST), "{}", screen.text());
    wait_saved(&repo, "the order on disk", |s| {
        s.contains("sidebar_sections_order")
    });
    exit(term);

    // Same repository, a new process: the order is back.
    let mut term = launch(repo.root(), "order-drag", config.path());
    wait_order(&term, &["TAGS (", "LOCAL (", "REMOTE ("]);

    // The keyboard twin: Ctrl+N Shift+Down on the focused LOCAL.
    let screen = settle(&term);
    let local = header_row(&screen, "LOCAL (").unwrap();
    term.click(8, local + 1).unwrap();
    term.send_keys("C-n").unwrap();
    term.wait_for("the Ctrl+N hint", STEP, |s| s.contains("Esc to cancel"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("S-Down").unwrap();
    wait_order(&term, &["TAGS (", "REMOTE (", "LOCAL ("]);
    term.send_keys("C-n").unwrap();
    term.wait_for("the Ctrl+N hint", STEP, |s| s.contains("Esc to cancel"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("S-Up").unwrap();
    wait_order(&term, &["TAGS (", "LOCAL (", "REMOTE ("]);

    // The palette puts the default order back, and nothing stays stored.
    palette(
        &mut term,
        "Reset Section Order",
        "Refs: Reset Section Order",
    );
    wait_order(&term, &["LOCAL (", "REMOTE (", "TAGS ("]);
    wait_saved(&repo, "the default order forgotten", |s| {
        !s.contains("sidebar_sections_order")
    });
    exit(term);
}

#[test]
fn esc_drops_a_carried_header_where_it_was() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "order-esc", config.path());
    let screen = wait_order(&term, &["LOCAL (", "REMOTE (", "TAGS ("]);
    let (col, tags) = header(&screen, "TAGS (");
    let local = header_row(&screen, "LOCAL (").unwrap();
    term.press(col + 1, tags).unwrap();
    term.drag_to(col + 1, tags - 2).unwrap();
    term.drag_to(col + 1, local).unwrap();
    term.wait_for("the drop line and the ghost", STEP, |s| {
        char_at(s, 2, local).as_deref() == Some("\u{250f}") && ghost(s, "TAGS", col).is_some()
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Esc").unwrap();
    term.wait_for("the mark and the ghost gone", STEP, |s| {
        !s.text().contains('\u{250f}') && !s.text().contains(GHOST)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.release(col + 1, local).unwrap();
    let screen = settle(&term);
    assert_eq!(order(&screen), ["LOCAL (", "REMOTE (", "TAGS ("]);
    // The release after Esc did not fold TAGS either.
    assert!(screen.text().contains("v1.0"), "{}", screen.text());
    exit(term);
}

#[test]
fn a_header_let_go_outside_the_pane_moves_nothing() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "order-outside", config.path());
    let screen = wait_order(&term, &["LOCAL (", "REMOTE (", "TAGS ("]);
    let (col, tags) = header(&screen, "TAGS (");
    let local = header_row(&screen, "LOCAL (").unwrap();
    term.press(col + 1, tags).unwrap();
    term.drag_to(col + 1, tags - 2).unwrap();
    term.drag_to(col + 1, local).unwrap();
    term.wait_for("the drop line", STEP, |s| {
        char_at(s, 2, local).as_deref() == Some("\u{250f}")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Over the Log: the ghost follows, the drop line goes.
    let out = SIDEBAR_RIGHT + 20;
    term.drag_to(out, local).unwrap();
    term.wait_for("the ghost over the Log and no line", STEP, |s| {
        ghost(s, "TAGS", out).is_some() && !s.text().contains('\u{250f}')
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.release(out, local).unwrap();
    term.wait_for("the ghost gone", STEP, |s| !s.text().contains(GHOST))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let screen = settle(&term);
    assert_eq!(order(&screen), ["LOCAL (", "REMOTE (", "TAGS ("]);
    assert!(screen.text().contains("v1.0"), "{}", screen.text());
    exit(term);
}
