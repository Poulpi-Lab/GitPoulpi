//! "Show ref changes at once" (`general.optimistic_display`) in the desktop window, as the terminal UI's
//! `pty_optimistic_refs`: a branch deleted the way the pill menu deletes it leaves the Log (its pill is no
//! longer drawn) while the daemon still works (held back by `GITPOULPI_TEST_REF_OP_DELAY_MS`) and the
//! repository still has the branch; a delete the daemon refuses is taken back with a status message; with
//! the setting off (the default) the pill stays until the daemon answered.
//!
//! The environment and the setting are process-wide: each test holds the exclusive window lock.
//!
//! Falsified: with `check_pending_refs` not rebuilding the panels on a generation change, the first test
//! fails at "the pill left at once"; with `say_rolled_back_refs` not setting the notice, the second fails
//! at "the message".

use crate::commit_ops_common::wait_until;
use crate::log_audit_common::*;

use std::time::{Duration, Instant};

use gitpoulpi_link::Action;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

/// How long the daemon holds the delete back.
const HOLD_MS: u64 = 3000;

/// Puts the process back as it was, whatever the test did.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        std::env::remove_var("GITPOULPI_TEST_REF_OP_DELAY_MS");
        std::env::remove_var("GITPOULPI_TEST_REF_OP_FAIL");
        gitpoulpi_link::optimistic_refs::set_enabled(false);
    }
}

fn fixture() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit("older target commit")
        .unwrap()
        .commit("newer head commit")
        .unwrap()
        .build();
    repo.git(&["branch", "to-delete", "HEAD~1"]);
    repo
}

fn open_with(cx: &mut TestAppContext, optimistic: bool, fail: bool) -> (Win, Restore) {
    gitpoulpi_desktop::process_lock::exclusive();
    let restore = Restore;
    std::env::set_var("GITPOULPI_TEST_REF_OP_DELAY_MS", HOLD_MS.to_string());
    if fail {
        std::env::set_var("GITPOULPI_TEST_REF_OP_FAIL", "1");
    }
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    if optimistic {
        std::fs::write(
            path.join("config.toml"),
            "[general]\noptimistic_display = true\n",
        )
        .unwrap();
    }
    let mut win = open_drawn_in(cx, fixture(), 3, path);
    redraw(cx, &mut win);
    assert!(
        on_screen(&mut win, "log-pill-1"),
        "the to-delete pill is drawn"
    );
    (win, restore)
}

fn has_branch(repo: &FixtureRepo, name: &str) -> bool {
    repo.git(&["branch", "--list", name]).contains(name)
}

/// Deletes `to-delete` the way the pill menu's confirmed Delete does (`run_plan_action`).
fn delete(cx: &mut TestAppContext, win: &mut Win) -> Instant {
    let sent = Instant::now();
    win.ws.read_with(cx, |ws, _| {
        ws.backend()
            .run_plan_action(Action::BranchDelete("to-delete".into()))
    });
    sent
}

fn pill_drawn(cx: &mut TestAppContext, win: &mut Win) -> bool {
    redraw(cx, win);
    on_screen(win, "log-pill-1")
}

#[gpui_kit::test]
fn a_deleted_branch_leaves_the_log_before_the_daemon_answers(cx: &mut TestAppContext) {
    let (mut win, _restore) = open_with(cx, true, false);
    let sent = delete(cx, &mut win);
    assert!(!pill_drawn(cx, &mut win), "the pill left at once");
    assert!(
        sent.elapsed() < Duration::from_millis(HOLD_MS) && has_branch(&win.repo, "to-delete"),
        "the pill went before the daemon deleted the branch"
    );
    // The Refs sidebar shows it pending too.
    assert!(gitpoulpi_desktop::pending_refs::is_pending_full(
        gitpoulpi_app::refs_tree::RefRowKind::Local,
        "to-delete"
    ));
    // The real delete lands; the pill stays away and nothing is pending any more.
    let repo = win.repo.root().to_path_buf();
    wait_until(cx, "the branch deleted", |_| {
        !String::from_utf8_lossy(
            &std::process::Command::new("git")
                .args(["branch", "--list", "to-delete"])
                .current_dir(&repo)
                .output()
                .unwrap()
                .stdout,
        )
        .contains("to-delete")
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    while gitpoulpi_desktop::pending_refs::is_pending_full(
        gitpoulpi_app::refs_tree::RefRowKind::Local,
        "to-delete",
    ) {
        assert!(Instant::now() < deadline, "confirmed by the real refs");
        std::thread::sleep(Duration::from_millis(50));
        redraw(cx, &mut win);
    }
    assert!(!pill_drawn(cx, &mut win));
}

#[gpui_kit::test]
fn a_refused_delete_is_taken_back_with_a_message(cx: &mut TestAppContext) {
    let (mut win, _restore) = open_with(cx, true, true);
    delete(cx, &mut win);
    assert!(!pill_drawn(cx, &mut win), "the pill left at once");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let notice = win.ws.read_with(cx, |ws, cx| ws.notice(cx).map(|n| n.text));
        let back = pill_drawn(cx, &mut win);
        if back
            && notice
                .as_deref()
                .is_some_and(|t| t.contains("was taken back"))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the pill back and the message: {back} {notice:?}"
        );
    }
    assert!(has_branch(&win.repo, "to-delete"));
}

#[gpui_kit::test]
fn with_the_setting_off_the_pill_waits_for_the_daemon(cx: &mut TestAppContext) {
    let (mut win, _restore) = open_with(cx, false, false);
    delete(cx, &mut win);
    std::thread::sleep(Duration::from_millis(HOLD_MS / 3));
    assert!(
        has_branch(&win.repo, "to-delete") && pill_drawn(cx, &mut win),
        "the pill must stay while the daemon has not deleted the branch"
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while pill_drawn(cx, &mut win) {
        assert!(Instant::now() < deadline, "the pill gone after the answer");
        std::thread::sleep(Duration::from_millis(50));
    }
}
