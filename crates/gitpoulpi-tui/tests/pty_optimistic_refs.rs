//! "Show ref changes at once" (`general.optimistic_display`): a branch
//! deleted from its pill leaves the Log at once, while the daemon still
//! works (it is held back by `GITPOULPI_TEST_REF_OP_DELAY_MS`), and the
//! repository still has the branch at that moment; a delete the daemon
//! refuses is taken back with a status message; with the setting off (the
//! default) the pill stays until the daemon answered.
//!
//! Falsified: with the window's pending-refs rebuild disabled
//! (`reapply_pending_refs` not called on a generation change), the first
//! test fails at "the pill left at once"; with the rolled-back message not
//! set, the second fails at "the message".

mod common;

use std::time::{Duration, Instant};

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);
/// How long the daemon holds the delete back.
const HOLD_MS: u64 = 4000;

fn fixture() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("older target commit")
        .unwrap()
        .commit("newer head commit")
        .unwrap()
        .build();
    repo.git(&["branch", "to-delete", "HEAD~1"]);
    repo
}

fn launch(repo: &FixtureRepo, session: &str, optimistic: bool, fail: bool) -> Terminal {
    let mut launch = common::launch(repo.root())
        .session(session)
        .size(200, 60)
        .env("GITPOULPI_TEST_REF_OP_DELAY_MS", HOLD_MS.to_string());
    if optimistic {
        launch = launch.config("[general]\noptimistic_display = true\n");
    }
    if fail {
        launch = launch.env("GITPOULPI_TEST_REF_OP_FAIL", "1");
    }
    let (term, config) = launch
        .ready_when("the fixture loaded", |s| {
            s.contains("older target commit") && s.contains("to-delete")
        })
        .start();
    term.hold(config);
    term
}

/// Whether the Log row of the older commit shows the `to-delete` pill (the
/// status line names the branch too while the delete runs, so the whole
/// screen cannot say).
fn pill_on_row(s: &xtask::pty::Screen) -> bool {
    s.find("older target commit")
        .is_some_and(|(_, row)| s.line(row).contains("to-delete"))
}

fn has_branch(repo: &FixtureRepo, name: &str) -> bool {
    repo.git(&["branch", "--list", name]).contains(name)
}

/// Right-click `to-delete`'s pill, Delete, confirm. Returns when the
/// confirmation was sent.
fn delete_from_pill(term: &mut Terminal) {
    let (_, row) = term.wait_for_text("older target commit", STEP).unwrap();
    let screen = term.screen();
    let col = screen
        .find_all("to-delete")
        .into_iter()
        .find(|(_, r)| *r == row)
        .unwrap_or_else(|| panic!("no to-delete pill:\n{}", screen.text()))
        .0;
    term.right_click(col + 1, row).unwrap();
    let menu = term
        .wait_for("the pill menu", STEP, |s| s.contains("Delete to-delete"))
        .unwrap_or_else(|e| panic!("{e}"));
    let (c, r) = menu.find("Delete to-delete").unwrap();
    term.click(c + 1, r).unwrap();
    term.wait_for("the confirm prompt", STEP, |s| {
        s.contains("Delete branch 'to-delete'?")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("y").unwrap();
}

#[test]
fn a_deleted_branch_leaves_the_log_before_the_daemon_answers() {
    let repo = fixture();
    let mut term = launch(&repo, "pty-optimistic-delete", true, false);
    delete_from_pill(&mut term);
    let sent = Instant::now();
    term.wait_for(
        "the pill left at once",
        Duration::from_millis(HOLD_MS / 2),
        |s| s.contains("older target commit") && !pill_on_row(s),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        sent.elapsed() < Duration::from_millis(HOLD_MS) && has_branch(&repo, "to-delete"),
        "the pill went before the daemon deleted the branch"
    );
    // The real delete lands; the pill stays away.
    let deadline = Instant::now() + STEP;
    while has_branch(&repo, "to-delete") {
        assert!(Instant::now() < deadline, "the branch was never deleted");
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(500));
    assert!(!pill_on_row(&term.screen()), "{}", term.text());
}

#[test]
fn a_refused_delete_is_taken_back_with_a_message() {
    let repo = fixture();
    let mut term = launch(&repo, "pty-optimistic-refused", true, true);
    delete_from_pill(&mut term);
    term.wait_for(
        "the pill left at once",
        Duration::from_millis(HOLD_MS / 2),
        |s| s.contains("older target commit") && !pill_on_row(s),
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.wait_for("the pill back and the message", STEP, |s| {
        pill_on_row(s) && s.contains("was taken back")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(has_branch(&repo, "to-delete"));
}

#[test]
fn with_the_setting_off_the_pill_waits_for_the_daemon() {
    let repo = fixture();
    let mut term = launch(&repo, "pty-optimistic-off", false, false);
    delete_from_pill(&mut term);
    std::thread::sleep(Duration::from_millis(HOLD_MS / 2));
    assert!(
        has_branch(&repo, "to-delete") && pill_on_row(&term.screen()),
        "the pill must stay while the daemon has not deleted the branch:\n{}",
        term.text()
    );
    term.wait_for("the pill gone after the answer", STEP, |s| {
        s.contains("older target commit") && !pill_on_row(s)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}
