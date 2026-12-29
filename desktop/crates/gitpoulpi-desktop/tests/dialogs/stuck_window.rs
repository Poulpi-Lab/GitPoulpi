//! Headless tests of the stuck-state strips on the real main window: a stale `.git/index.lock` (Remove asks
//! first) and an auto-stash the daemon has not put back (Pop, Keep result, Drop asks first, Show), and the
//! Edit WIP message command.

use crate::refs_ops_common;

use std::time::{Duration, SystemTime};

use gitpoulpi_core::domain::{Oid, OperationKind, StashId};
use gitpoulpi_i18n::msg;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState, RepoState};
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::TestAppContext;
use refs_ops_common::*;

/// A stash of a changed `a.txt` and the record that says it was an auto-stash.
fn stashed_with_record(repo: &FixtureRepo, state: PendingAutoStashState) {
    dirty(repo);
    repo.git(&["stash", "push", "-q"]);
    let commit = Oid::from_hex(repo.git(&["rev-parse", "stash@{0}"]).trim()).unwrap();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut file = RepoState::load(&path).unwrap_or_default();
    file.pending_auto_stash = Some(PendingAutoStash {
        paths: Vec::new(),
        stash_id: StashId(0),
        stash_commit: Some(commit),
        reason: OperationKind::Pull,
        created_at: 0,
        state,
        error: None,
        after_operation: false,
    });
    file.save(&path).unwrap();
}

#[gpui_kit::test]
fn a_stale_index_lock_has_a_strip_and_removing_it_asks_first(cx: &mut TestAppContext) {
    let repo = repo();
    let lock = repo.root().join(".git").join("index.lock");
    std::fs::write(&lock, "").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the lock seen", |cx| {
        ws.read_with(cx, |ws, _| ws.index_lock().is_some_and(|l| l.stale))
    });
    run(cx, window, "palette.index_lock_remove");
    assert!(dialog_open(cx, window), "Remove asks first");
    answer(cx, window, 1);
    assert!(lock.exists(), "Cancel keeps the lock");
    run(cx, window, "palette.index_lock_remove");
    answer(cx, window, 0);
    wait_until(cx, "the lock gone", |_| !lock.exists());
    wait_until(cx, "the strip gone", |cx| {
        ws.read_with(cx, |ws, _| ws.index_lock().is_none())
    });
}

#[gpui_kit::test]
fn the_rows_say_so_when_nothing_is_stuck(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.index_lock_remove");
    assert_eq!(notice(cx, &ws), msg::stuck_states::LOCK_NONE.get());
    run(cx, window, "palette.auto_stash_pop");
    assert_eq!(notice(cx, &ws), msg::input::NO_AUTOSTASH.get());
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn a_pending_auto_stash_is_popped_from_its_strip_row(cx: &mut TestAppContext) {
    let repo = repo();
    stashed_with_record(&repo, PendingAutoStashState::Applied);
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the record seen", |cx| {
        ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_some())
    });
    let labels = ws.read_with(cx, |ws, cx| ws.auto_stash_button_labels(cx));
    assert!(
        labels.contains(&msg::autostash::POP_NOW.get().to_string()),
        "{labels:?}"
    );
    run(cx, window, "palette.auto_stash_pop");
    wait_until(cx, "the changes back", |_| {
        std::fs::read_to_string(repo.root().join("a.txt")).is_ok_and(|t| t == "changed\n")
    });
    // git puts the changes back, then drops the stash.
    wait_until(cx, "the stash gone", |_| stashes(&repo) == 0);
    wait_until(cx, "the strip gone", |cx| {
        ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_none())
    });
}

#[gpui_kit::test]
fn dropping_a_pending_auto_stash_asks_first_and_show_selects_it(cx: &mut TestAppContext) {
    let repo = repo();
    stashed_with_record(&repo, PendingAutoStashState::Applied);
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the record seen", |cx| {
        ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_some())
    });
    wait_until(cx, "the stash listed", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.refs
                .read(cx)
                .row_labels(gitpoulpi_desktop::panels::refs::SectionKind::Stashes)
                .is_empty()
        })
    });
    run(cx, window, "palette.auto_stash_show");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_section()),
        Some(gitpoulpi_desktop::panels::refs::SectionKind::Stashes)
    );
    run(cx, window, "palette.auto_stash_drop");
    assert!(dialog_open(cx, window), "Drop asks first");
    answer(cx, window, 1);
    assert_eq!(stashes(&repo), 1, "Cancel keeps the stash");
    run(cx, window, "palette.auto_stash_drop");
    answer(cx, window, 0);
    wait_until(cx, "the stash dropped", |_| stashes(&repo) == 0);
}

#[gpui_kit::test]
fn edit_wip_message_selects_the_wip_row(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    dirty(&repo);
    wait_until(cx, "the change", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 1
        })
    });
    run(cx, window, "palette.edit_wip_message");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()), 0);
}
