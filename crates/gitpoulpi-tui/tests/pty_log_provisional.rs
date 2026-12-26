//! The provisional first page of the Log, end to end through the real binary.
//!
//! A repository with no commit-graph file whose exact first page is slow shows a quick page first (a walk
//! by commit date) and swaps it for the exact one when that lands. The exact walk is held back by the
//! daemon's test seam (`GITPOULPI_TEST_HOLD_EXACT_LOG=<file>`: it waits for the file to exist), so the
//! provisional page is on screen for as long as the test wants, with no sleep and no race.
//!
//! Fixture: `main` holds 560 commits (`commit-0001` .. `commit-0560`, dates rising) and `side` holds 40
//! commits (`side-01` .. `side-40`) forked from `commit-0520` whose dates are far older than anything on
//! `main`. With 500 commits asked for, the date walk gives `commit-0560` .. `commit-0061` and none of the
//! side commits; the exact order gives `commit-0560` .. `commit-0521`, then the whole side branch (the
//! only commits left once `commit-0520` waits for its child `side-01`), then `commit-0520` ..
//! `commit-0101`. The pages differ from row 40 on, which is what the swap has to carry the window across.

mod common;

use common::git_ok;

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp repo");
    git_ok(dir.path(), &["init", "-q", "-b", "main"]);
    let mut stream = String::new();
    let mut commit = |branch: &str, mark: usize, from: Option<usize>, msg: &str, when: usize| {
        stream.push_str(&format!(
            "commit refs/heads/{branch}\nmark :{mark}\ncommitter T <t@example.com> {when} +0000\ndata {}\n{msg}\n",
            msg.len()
        ));
        if let Some(from) = from {
            stream.push_str(&format!("from :{from}\n"));
        }
        stream.push_str(&format!(
            "M 100644 inline f.txt\ndata {}\n{msg}\n\n",
            msg.len()
        ));
    };
    for n in 1..=560 {
        commit(
            "main",
            n,
            (n > 1).then(|| n - 1),
            &format!("commit-{n:04}"),
            1_600_000_000 + n * 60,
        );
    }
    for i in 1..=40 {
        commit(
            "side",
            1000 + i,
            Some(if i == 1 { 520 } else { 1000 + i - 1 }),
            &format!("side-{i:02}"),
            1_000_000_000 + i,
        );
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn fast-import");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    git_ok(dir.path(), &["reset", "-q", "--hard", "main"]);
    dir
}

struct Held {
    term: Terminal,
    config: tempfile::TempDir,
    release: std::path::PathBuf,
    session: &'static str,
    _repo: tempfile::TempDir,
    _hold: tempfile::TempDir,
}

/// The window open on the fixture with the exact walk held back, showing the provisional page.
fn open(session: &'static str) -> Held {
    let repo = repo();
    let hold = tempfile::tempdir().unwrap();
    let release = hold.path().join("release");
    let config = tempfile::tempdir().unwrap();
    std::fs::write(
        config.path().join("config.toml"),
        "[general]\ninitial_commits_in_graph = 500\nlazy_load_commits_in_graph = true\n\
         commits_per_lazy_page = 500\nmax_commits_in_graph = 1000\n",
    )
    .unwrap();
    let term = common::launch(repo.path())
        .session(session)
        .config_dir(config.path())
        .size(200, 50)
        .env("GITPOULPI_TEST_HOLD_EXACT_LOG", &release)
        .env("GITPOULPI_LOG_PROVISIONAL_AFTER_MS", "50")
        .env("GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE", "false")
        .ready("commit-0560")
        .spawn();
    common::wait_for_viewer(config.path(), session);
    Held {
        term,
        config,
        release,
        session,
        _repo: repo,
        _hold: hold,
    }
}

impl Held {
    fn log(&self) -> serde_json::Value {
        common::ui_state(self.config.path(), self.session)
            .log
            .expect("a Log state")
    }

    fn selected_commit(&self) -> Option<String> {
        self.log()["selected_commit"].as_str().map(str::to_string)
    }

    fn selected_row(&self) -> Option<u64> {
        self.log()["selected_row"].as_u64()
    }

    /// Lets the exact walk go on.
    fn release(&self) {
        std::fs::write(&self.release, b"").unwrap();
    }
}

/// The message on the Log's first row (`commit-0470`, `side-05`): the first line with a graph node on it.
fn top_message(screen: &Screen) -> Option<String> {
    let text = screen.text();
    let line = text.lines().find(|l| l.contains('\u{25cb}'))?;
    line.split_whitespace()
        .find(|w| w.starts_with("commit-") || w.starts_with("side-"))
        .map(str::to_string)
}

/// The provisional page is shown first. Moving down into the rows the two pages disagree about, the
/// swap keeps the selected commit selected and the top commit on top, and the rows after it are the
/// exact ones.
#[test]
fn the_swap_keeps_the_selection_and_the_scroll_and_brings_the_exact_rows() {
    let mut held = open("pty-log-provisional-swap");
    // The date walk: no side commit yet (the exact order has the first of them on row 40).
    assert!(
        !held.term.screen().contains("side-40"),
        "the first page is the provisional one"
    );
    // Row 90 of the provisional page is commit-0470, with the view scrolled well past row 40.
    held.term.send_keys(&"Down ".repeat(90)).unwrap();
    held.term
        .wait_for("row 90 selected", STEP, |_| held.selected_row() == Some(90))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        held.selected_commit().as_deref(),
        Some(commit_id(&held, 470).as_str())
    );
    let before = held
        .term
        .wait_for_stable(Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    let top = top_message(&before).expect("a commit on the first row");
    assert!(
        top.starts_with("commit-04") || top.starts_with("commit-05"),
        "the view moved with the selection (top {top})"
    );

    held.release();
    // The exact page lands: commit-0470 is on row 130 of it (40 + 40 + the 50 below commit-0520).
    held.term
        .wait_for("the exact page", STEP, |_| held.selected_row() == Some(130))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        held.selected_commit().as_deref(),
        Some(commit_id(&held, 470).as_str())
    );
    let after = held
        .term
        .wait_for_stable(Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        top_message(&after),
        Some(top),
        "the view stayed on the same commit, not on the same row"
    );

    // The rows right after the swap are the exact ones: row 75 is the fifth commit of the side branch.
    held.term.send_keys(&"Up ".repeat(55)).unwrap();
    held.term
        .wait_for("row 75 selected", STEP, |s| {
            held.selected_row() == Some(75) && s.contains("side-05")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    held.term.stop().unwrap();
}

/// While the provisional page is held no later page is asked for: reaching its end does nothing. Once the
/// exact page has replaced it, the same position loads the next page.
#[test]
fn no_page_is_asked_for_until_the_exact_page_has_replaced_the_provisional_one() {
    let mut held = open("pty-log-provisional-paging");
    held.term.send_keys("End").unwrap();
    held.term
        .wait_for("the last row of the provisional page", STEP, |s| {
            held.selected_row() == Some(499) && s.contains("commit-0061")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    // A page appended to the provisional one would put a row under the selection: the next `Down` would
    // go to row 500. It stays on the last row of the page held. (The daemon answers a page request at
    // once, so a page asked for is on screen well within the wait.)
    held.term
        .wait_for_stable(Duration::from_millis(500), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    held.term.send_keys("Down").unwrap();
    held.term
        .wait_for_stable(Duration::from_millis(500), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        held.selected_row(),
        Some(499),
        "a page was appended to the provisional one"
    );

    held.release();
    // The exact page ends at commit-0101; the loader is at its end and asks for the next page, whose
    // commits (commit-0100 and below) are on screen once it is appended.
    held.term
        .wait_for("the next page after the swap", STEP, |s| {
            s.contains("commit-0090")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    held.term.stop().unwrap();
}

/// The commit id of `commit-NNNN` as git has it (the window reports ids, the screen shows messages).
fn commit_id(held: &Held, n: usize) -> String {
    let out = Command::new("git")
        .args(["log", "--all", "--format=%H", "--grep"])
        .arg(format!("^commit-{n:04}$"))
        .current_dir(held._repo.path())
        .output()
        .expect("git log");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Scrolling with the wheel leaves the selection on the first row, which both pages agree on: the swap
/// has nothing to follow but the commit on top of the view, which must stay there.
#[test]
fn a_scrolled_view_stays_on_its_top_commit_across_the_swap() {
    let mut held = open("pty-log-provisional-wheel");
    let (col, row) = held
        .term
        .wait_for_text("commit-0555", STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    for _ in 0..20 {
        held.term.scroll(true, col, row).unwrap();
    }
    let before = held
        .term
        .wait_for_stable(Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    let top = top_message(&before).expect("a commit on the first row");
    assert!(
        top.starts_with("commit-05"),
        "the wheel scrolled (top {top})"
    );
    assert_eq!(
        held.selected_row(),
        Some(0),
        "the wheel does not move the selection"
    );

    held.release();
    // The exact walk of this fixture takes milliseconds; the view is watched for long enough to see a
    // swap that moves it (the rows under the same offset are the side branch then).
    let until = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < until {
        let now = held.term.screen();
        assert_eq!(
            top_message(&now),
            Some(top.clone()),
            "the top commit moved with the swap"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    held.term.stop().unwrap();
}
