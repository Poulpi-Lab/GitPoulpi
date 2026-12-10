//! A Log row left out by the author filter or by the search dims EVERY text
//! column (Message, the Author badge and name, Date, SHA) in one dimmed color,
//! not bold, while its graph and its ref pill keep exactly the cells they had
//! before the filter; the lit rows keep their colors. The emulator has no DIM
//! attribute, so this asserts colors, which is also what Windows Terminal
//! shows (it ignores `DIM`). Temp config dir and fixture repo only.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Color, Screen, Terminal};

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
const FUNNEL: &str = "\u{25BD}";
const FUNNEL_ON: &str = "\u{25BC}";

/// Newest first on screen: delta (Bob, HEAD), gamma (Alice), beta (Bob, tag
/// `v1`), alpha (Alice).
fn fixture() -> FixtureRepo {
    let mut b = FixtureRepoBuilder::new().unwrap();
    for (who, email, message) in [
        ("Alice Example", "alice@example.com", "alpha init"),
        ("Bob Example", "bob@example.com", "beta fix"),
        ("Alice Example", "alice@example.com", "gamma add"),
        ("Bob Example", "bob@example.com", "delta more"),
    ] {
        b = b
            .config("user.name", who)
            .unwrap()
            .config("user.email", email)
            .unwrap()
            .commit(message)
            .unwrap();
        if message == "beta fix" {
            b = b.annotated_tag("v1").unwrap();
        }
    }
    b.build()
}

fn launch(repo: &FixtureRepo, config: &std::path::Path, session: &str) -> Terminal {
    std::fs::write(config.join("config.toml"), "[ui]\navatars = \"author\"\n").unwrap();
    let term = common::launch(repo.root())
        .session(session)
        .config_dir(config)
        .size(200, 40)
        .spawn();
    term.wait_for("the fixture loaded", STARTUP, |s| {
        s.contains("delta more") && s.contains("v1") && s.contains("SHA")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term
}

/// The screen row of the commit whose message is `message`.
fn row_of(s: &Screen, message: &str) -> u16 {
    s.find(message)
        .unwrap_or_else(|| panic!("{message} on screen:\n{}", s.text()))
        .1
}

/// The text columns' span on a row: from the Message cell to the end of the
/// short SHA (seven digits from the SHA header's column).
fn text_span(s: &Screen) -> (u16, u16) {
    let (message_x, _) = s.find("alpha init").expect("a message");
    let (sha_x, _) = s.find("SHA").expect("the SHA header");
    (message_x, sha_x + 7)
}

/// The drawn (non-blank) cells of `row` in `from..to`.
fn drawn(s: &Screen, row: u16, from: u16, to: u16) -> Vec<(u16, xtask::pty::Cell)> {
    (from..to)
        .filter_map(|x| s.cell(x, row).map(|c| (x, c.clone())))
        .filter(|(_, c)| !c.text.trim().is_empty())
        .collect()
}

/// The checks shared by both filters. `before` is the unfiltered Log,
/// `after` the filtered one; `out` is a left-out row (the tagged beta), `lit`
/// a row that stays lit.
fn assert_dimmed_columns(before: &Screen, after: &Screen, out: &str, lit: &str) {
    let (from, to) = text_span(after);
    let out_row = row_of(after, out);
    // The find bar may push the table down: the same commit before.
    let before_row = row_of(before, out);
    let lit_row = row_of(after, lit);
    let out_cells = drawn(after, out_row, from, to);
    // Message, the badge, the author's name, the date and the SHA: several
    // runs of text, so well over the message's own length.
    assert!(
        out_cells.len() > out.len() + 20,
        "the text columns are drawn: {}",
        after.line(out_row)
    );
    let dim: Color = out_cells[0].1.fg;
    for (x, cell) in &out_cells {
        assert_eq!(
            cell.fg,
            dim,
            "x={x} {:?} is in the one dimmed color:\n{}",
            cell.text,
            after.line(out_row)
        );
        assert!(!cell.bold, "x={x} {:?} is not bold", cell.text);
        let was = before.cell(*x, before_row).expect("the same cell before");
        assert_ne!(
            was.fg, dim,
            "x={x} {:?} was not dimmed before the filter",
            cell.text
        );
    }
    // The lit row: no text cell takes the dimmed color.
    for (x, cell) in drawn(after, lit_row, from, to) {
        assert_ne!(cell.fg, dim, "lit x={x} {:?} keeps its color", cell.text);
    }
    // The pill and the graph (everything left of the Message) are unchanged.
    for x in 0..from {
        let (b, a) = (
            before.cell(x, before_row).unwrap(),
            after.cell(x, out_row).unwrap(),
        );
        assert_eq!(
            (&b.text, b.fg, b.bg, b.bold),
            (&a.text, a.fg, a.bg, a.bold),
            "x={x}: the graph and the pill are left as they are"
        );
    }
    assert!(
        after.line(out_row).contains("v1"),
        "the pill is on the row: {}",
        after.line(out_row)
    );
}

#[test]
fn the_author_filter_dims_every_text_column_of_the_other_rows() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(&repo, config.path(), "dim-columns-author");
    let before = term.screen();
    let (c, r) = before
        .find(&format!("Author {FUNNEL}"))
        .map(|(c, r)| (c + 7, r))
        .unwrap_or_else(|| panic!("the funnel:\n{}", before.text()));
    common::retry_until(
        &mut term,
        "the author popup",
        6,
        Duration::from_secs(4),
        |t| t.click(c, r).unwrap(),
        |s| s.contains("Clear filter"),
    );
    // Alice is the first author row: pick her with the keyboard and close.
    term.send_keys("Enter").unwrap();
    term.wait_for("Alice ticked", STEP, |s| {
        s.find("Clear filter")
            .is_some_and(|(_, r)| s.line(r + 1).contains('\u{2713}'))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Escape").unwrap();
    let after = term
        .wait_for("the popup closed, the filter on", STEP, |s| {
            !s.contains("Clear filter") && s.contains(&format!("Author {FUNNEL_ON}"))
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_dimmed_columns(&before, &after, "beta fix", "gamma add");
}

#[test]
fn the_search_dims_every_text_column_of_the_other_rows() {
    let repo = fixture();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(&repo, config.path(), "dim-columns-search");
    let before = term.screen();
    term.send_text("f").unwrap();
    term.send_text("gamma").unwrap();
    let after = term
        .wait_for("one hit", STEP, |s| s.contains("1 of 1"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_dimmed_columns(&before, &after, "beta fix", "gamma add");
}
