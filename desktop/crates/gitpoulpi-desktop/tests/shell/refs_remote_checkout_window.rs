//! A double click (Enter, the palette's "Refs: Checkout selected ref") on a remote-tracking branch whose local
//! branch exists lands on the clicked commit, like the terminal UI (1.4.0): only behind is a checkout plus a
//! fast-forward in ONE journal entry, already on it is a fast-forward only, diverged is a checkout then a
//! Merge / Rebase / Cancel menu, up to date or ahead is the plain checkout. Real double clicks, the state of
//! the repository and the status line asserted.

use crate::gesture_common::{double_click_at, refs_row_centre};
use crate::refs_ops_common;

use gitpoulpi_core::domain::Direction;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_i18n::msg::git_actions as g;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use refs_ops_common::*;

/// The fixture with `topic` tracking `origin/topic` (the local branch a double click lands on).
fn tracked() -> FixtureRepo {
    let repo = repo();
    repo.git(&["branch", "--set-upstream-to=origin/topic", "topic"]);
    repo
}

fn remote(name: &str) -> RefTarget {
    RefTarget::Remote(name.into())
}

fn sha(repo: &FixtureRepo, rev: &str) -> String {
    repo.git(&["rev-parse", rev]).trim().to_string()
}

fn entries(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| {
        ws.backend().with_link(|l| l.journal_state().undo_count)
    })
}

/// `topic` is one commit behind `origin/topic` (the work happened on the remote side), `main` checked out.
fn behind() -> FixtureRepo {
    let repo = tracked();
    repo.git(&["checkout", "-q", "topic"]);
    std::fs::write(repo.root().join("t2.txt"), "t2\n").unwrap();
    repo.git(&["add", "t2.txt"]);
    repo.git(&["commit", "-q", "-m", "remote work"]);
    repo.git(&["push", "-q", "origin", "topic"]);
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    repo.git(&["checkout", "-q", "main"]);
    repo
}

/// `topic` and `origin/topic` each have a commit the other lacks, `main` checked out.
fn diverged() -> FixtureRepo {
    let repo = behind();
    repo.git(&["checkout", "-q", "topic"]);
    std::fs::write(repo.root().join("t3.txt"), "t3\n").unwrap();
    repo.git(&["add", "t3.txt"]);
    repo.git(&["commit", "-q", "-m", "local work"]);
    repo.git(&["checkout", "-q", "main"]);
    repo
}

/// A real double click (two presses and releases, `click_count` 1 then 2) on the row of `t` in the Refs
/// sidebar, on its label.
fn double_click(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    t: RefTarget,
) {
    let RefTarget::Remote(full) = &t else {
        panic!("a remote branch row")
    };
    let label = full.split_once('/').map_or(full.as_str(), |(_, b)| b);
    let at = refs_row_centre(
        cx,
        window,
        ws,
        gitpoulpi_desktop::panels::refs::SectionKind::Remote,
        label,
    );
    double_click_at(cx, window, at);
}

#[gpui_kit::test]
fn a_double_click_on_a_remote_branch_it_is_behind_checks_out_and_fast_forwards_in_one_undo(
    cx: &mut TestAppContext,
) {
    let repo = behind();
    let old_tip = sha(&repo, "topic");
    let new_tip = sha(&repo, "origin/topic");
    assert_ne!(old_tip, new_tip);
    let (window, ws) = open(cx, &repo);
    let before = entries(cx, &ws);
    double_click(cx, window, &ws, remote("origin/topic"));
    // The status line says what is being done, then what was.
    wait_until(cx, "the checkout and the move", |_| {
        head(&repo) == "topic" && sha(&repo, "topic") == new_tip
    });
    wait_until(cx, "the journal", |cx| entries(cx, &ws) > before);
    for _ in 0..10 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(entries(cx, &ws), before + 1, "one journal entry");
    let done = gitpoulpi_i18n::msg::link::checked_out_fast_forwarded(1, "topic", "origin/topic");
    wait_until(cx, "the status line", |cx| said(cx, |t| t == done));
    // One Undo goes back to the old HEAD and the old tip.
    undo(cx, window, &ws);
    wait_until(cx, "the undo", |_| {
        head(&repo) == "main" && sha(&repo, "topic") == old_tip
    });
    // The window learns the journal's new state a moment after the repository changed.
    wait_until(cx, "the journal back where it was, with a redo", |cx| {
        entries(cx, &ws) == before
            && ws.read_with(cx, |ws, _| ws.backend().can_undo_redo(Direction::Redo))
    });
}

#[gpui_kit::test]
fn on_the_local_branch_already_it_is_only_fast_forwarded(cx: &mut TestAppContext) {
    let repo = behind();
    repo.git(&["checkout", "-q", "topic"]);
    let new_tip = sha(&repo, "origin/topic");
    let (window, ws) = open_waiting(cx, &repo, "topic");
    let before = entries(cx, &ws);
    double_click(cx, window, &ws, remote("origin/topic"));
    wait_until(cx, "the move", |_| sha(&repo, "topic") == new_tip);
    assert_eq!(head(&repo), "topic");
    wait_until(cx, "the journal", |cx| entries(cx, &ws) > before);
    assert_eq!(entries(cx, &ws), before + 1);
    wait_until(cx, "the status line", |cx| {
        said(cx, |t| {
            t.starts_with("fast-forwarded topic to origin/topic")
        })
    });
}

#[gpui_kit::test]
fn a_diverged_branch_is_checked_out_then_a_menu_asks_merge_rebase_or_cancel(
    cx: &mut TestAppContext,
) {
    let repo = diverged();
    let (local_tip, remote_tip) = (sha(&repo, "topic"), sha(&repo, "origin/topic"));
    let (window, ws) = open(cx, &repo);
    double_click(cx, window, &ws, remote("origin/topic"));
    wait_until(cx, "the checkout", |_| head(&repo) == "topic");
    // The notice and the menu come from separate updates, in either order, and a refresh can end the
    // notice a few seconds later (as in the terminal UI): what the status line said is read.
    let message = g::diverged_checkout_message("topic", "origin/topic");
    wait_until(cx, "the question and its notice", |cx| {
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some()) && said(cx, |t| t == message)
    });
    // Nothing is reset silently.
    assert_eq!(sha(&repo, "topic"), local_tip);
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let title = menu.read_with(cx, |m, _| m.title().map(str::to_string));
    assert_eq!(
        title.as_deref(),
        Some(g::diverged_checkout_title("topic", "origin/topic").as_str())
    );
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(
        labels,
        vec![
            format!(
                "\u{21E9}  {}",
                g::diverged_checkout_merge("origin/topic", "topic")
            ),
            format!(
                "\u{21E9}  {}",
                g::diverged_checkout_rebase("topic", "origin/topic")
            ),
            String::new(),
            gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        ]
    );
    // Cancel closes it and changes nothing.
    let m = menu.clone();
    cx.update_window(window, |_, _, cx| m.update(cx, |m, cx| m.activate(3, cx)))
        .unwrap();
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    assert_eq!(sha(&repo, "topic"), local_tip);
    // Asked again, Merge merges the remote branch into the checked-out one.
    let before = entries(cx, &ws);
    double_click(cx, window, &ws, remote("origin/topic"));
    wait_until(cx, "the question", |cx| {
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some())
    });
    let m = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    cx.update_window(window, |_, _, cx| m.update(cx, |m, cx| m.activate(0, cx)))
        .unwrap();
    wait_until(cx, "the merge", |_| {
        is_ancestor(&repo, &remote_tip, "topic")
    });
    wait_until(cx, "the journal", |cx| entries(cx, &ws) > before);
}

#[gpui_kit::test]
fn up_to_date_is_the_plain_checkout_and_the_keyboard_routes_do_the_same(cx: &mut TestAppContext) {
    let repo = tracked();
    let (window, ws) = open(cx, &repo);
    // Up to date: the plain checkout of the local branch, with the plain status line.
    double_click(cx, window, &ws, remote("origin/topic"));
    // Said as it starts (the next message or a refresh a few seconds later ends the line, as in the
    // terminal UI): what the status line said is read.
    let starts = g::checking_out_tracks("topic", "origin/topic");
    wait_until(cx, "the plain checkout said", |cx| {
        said(cx, |t| t == starts)
    });
    wait_until(cx, "the checkout", |_| head(&repo) == "topic");
    // Already on it, nothing to move: it says so (once the sidebar knows it).
    wait_until(cx, "the sidebar on topic", |cx| {
        shown_head(cx, &ws).as_deref() == Some("topic")
    });
    select(cx, &ws, remote("origin/topic"));
    let before = cx.update(|cx| gitpoulpi_desktop::commands::status::serial(cx));
    run(cx, window, "palette.checkout_selected_ref");
    let already = g::already_on("topic", "origin/topic");
    wait_until(cx, "already on it said", |cx| {
        cx.update(|cx| gitpoulpi_desktop::commands::status::said_since(cx, before))
            .iter()
            .any(|n| n.text == already)
    });
    let _ = window;
}

#[gpui_kit::test]
fn the_palette_row_on_a_remote_branch_it_is_behind_fast_forwards_too(cx: &mut TestAppContext) {
    let repo = behind();
    let new_tip = sha(&repo, "origin/topic");
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, remote("origin/topic"));
    run(cx, window, "palette.checkout_selected_ref");
    wait_until(cx, "the checkout and the move", |_| {
        head(&repo) == "topic" && sha(&repo, "topic") == new_tip
    });
}

#[gpui_kit::test]
fn a_local_branch_ahead_of_its_remote_one_is_the_plain_checkout(cx: &mut TestAppContext) {
    let repo = tracked();
    repo.git(&["checkout", "-q", "topic"]);
    std::fs::write(repo.root().join("t4.txt"), "t4\n").unwrap();
    repo.git(&["add", "t4.txt"]);
    repo.git(&["commit", "-q", "-m", "ahead"]);
    repo.git(&["checkout", "-q", "main"]);
    let tip = sha(&repo, "topic");
    let (window, ws) = open(cx, &repo);
    double_click(cx, window, &ws, remote("origin/topic"));
    // Said as it starts (the next message or a refresh a few seconds later ends the line, as in the
    // terminal UI): what the status line said is read.
    let starts = g::checking_out_tracks("topic", "origin/topic");
    wait_until(cx, "the plain checkout said", |cx| {
        said(cx, |t| t == starts)
    });
    wait_until(cx, "the checkout", |_| head(&repo) == "topic");
    assert_eq!(sha(&repo, "topic"), tip, "nothing moved");
}
