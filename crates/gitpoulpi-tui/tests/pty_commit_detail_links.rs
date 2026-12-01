//! The commit-detail pane's two clickable ids: `parent: <id>` selects that
//! parent in the Log (tooltip "Jump to commit in graph") and `commit: <id>`
//! copies the id (tooltip "Copy"). The keyboard twins are the palette's
//! `Commit: Go to Parent` and `Commit: Copy Short SHA`.
//!
//! The real TUI in a pty; the copied text is read back through the test
//! clipboard hook (`GITPOULPI_CLIPBOARD_DUMP`).

mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);

fn fixture() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit("first link work")
        .unwrap()
        .commit("second link work")
        .unwrap()
        .commit("third link work")
        .unwrap()
        .build()
}

fn short(repo: &FixtureRepo, rev: &str) -> String {
    repo.git(&["rev-parse", rev]).trim()[..7].to_string()
}

/// The detail pane's id line: `commit: <sha>`.
fn shown_commit(screen: &Screen, sha: &str) -> bool {
    screen
        .find_all(&format!("commit: {sha}"))
        .into_iter()
        .any(|(col, _)| col > 100)
}

fn launch(repo: &FixtureRepo, session: &str, dump: &std::path::Path) -> Terminal {
    let (mut term, config) = common::launch(repo.root())
        .session(session)
        .size(200, 50)
        .env("GITPOULPI_CLIPBOARD_DUMP", dump)
        .ready("third link work")
        .mouse_capture()
        .start();
    std::mem::forget(config);
    let (col, row) = term.wait_for_text("third link work", STEP).unwrap();
    term.click(col + 1, row).unwrap();
    term
}

#[test]
fn clicking_the_parent_selects_it_in_the_log() {
    let repo = fixture();
    let (head, parent) = (short(&repo, "HEAD"), short(&repo, "HEAD~1"));
    let dump = tempfile::tempdir().unwrap();
    let mut term = launch(&repo, "pty-detail-parent", &dump.path().join("clip.txt"));
    let screen = term
        .wait_for("the head commit and its parent link", STEP, |s| {
            shown_commit(s, &head) && s.contains(&format!("parent: {parent}"))
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = screen.find(&format!("parent: {parent}")).unwrap();
    term.click(col + 2, row).unwrap();
    term.wait_for("the parent selected", STEP, |s| shown_commit(s, &parent))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let _ = term.stop();
}

#[test]
fn hovering_the_ids_shows_their_tooltips() {
    let repo = fixture();
    let (head, parent) = (short(&repo, "HEAD"), short(&repo, "HEAD~1"));
    let dump = tempfile::tempdir().unwrap();
    let mut term = launch(&repo, "pty-detail-tips", &dump.path().join("clip.txt"));
    let screen = term
        .wait_for("the id lines", STEP, |s| {
            shown_commit(s, &head) && s.contains(&format!("parent: {parent}"))
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = screen.find(&format!("parent: {parent}")).unwrap();
    term.move_to(col + 1, row).unwrap();
    term.move_to(col + 2, row).unwrap();
    term.wait_for("the jump tooltip", STEP, |s| {
        s.contains("Jump to commit in graph")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (ccol, crow) = screen
        .find_all(&format!("commit: {head}"))
        .into_iter()
        .find(|(c, _)| *c > 100)
        .unwrap();
    term.move_to(ccol + 1, crow).unwrap();
    term.move_to(ccol + 2, crow).unwrap();
    let before = screen.text().matches("Copy").count();
    term.wait_for("the copy tooltip", STEP, |s| {
        s.text().matches("Copy").count() > before
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let _ = term.stop();
}

#[test]
fn clicking_the_commit_id_copies_it() {
    let repo = fixture();
    let head = short(&repo, "HEAD");
    let dump = tempfile::tempdir().unwrap();
    let dump_file = dump.path().join("clip.txt");
    let mut term = launch(&repo, "pty-detail-copy", &dump_file);
    let screen = term
        .wait_for("the id line", STEP, |s| shown_commit(s, &head))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = screen
        .find_all(&format!("commit: {head}"))
        .into_iter()
        .find(|(c, _)| *c > 100)
        .unwrap();
    term.click(col + 2, row).unwrap();
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let copied = std::fs::read_to_string(&dump_file).unwrap_or_default();
        if copied.trim() == head {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the clipboard holds {copied:?}, wanted {head}\n{}",
            term.text()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = term.stop();
}

#[test]
fn the_palette_goes_to_the_parent() {
    let repo = fixture();
    let (head, parent) = (short(&repo, "HEAD"), short(&repo, "HEAD~1"));
    let dump = tempfile::tempdir().unwrap();
    let mut term = launch(&repo, "pty-detail-palette", &dump.path().join("clip.txt"));
    term.wait_for("the head commit", STEP, |s| shown_commit(s, &head))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("C-p").unwrap();
    term.wait_for_text("Command Palette", STEP).unwrap();
    term.send_text("Commit: Go to Parent").unwrap();
    term.wait_for("the entry", STEP, |s| s.contains("Commit: Go to Parent"))
        .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    term.wait_for("the parent selected", STEP, |s| shown_commit(s, &parent))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let _ = term.stop();
}
