//! One desktop gesture is one undo entry: stage everything, commit, create a branch (and check it out), tag,
//! stash and pop each add exactly one entry to the journal, and one Undo takes exactly that gesture back.
//! (Rebase start and the merge resolution have their own one-entry tests in the log and diff groups.)

use crate::refs_ops_common::*;

use gitpoulpi_core::domain::Direction;
use gpui_kit::{AppContext as _, TestAppContext};

fn entries(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> usize {
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| {
        ws.backend().with_link(|l| l.journal_state().undo_count)
    })
}

/// Runs `gesture`, waits until the journal grew, and checks it grew by exactly one.
fn one_entry(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    what: &str,
    count: usize,
    gesture: impl FnOnce(&mut TestAppContext),
) {
    let before = entries(cx, ws);
    gesture(cx);
    wait_until(cx, what, |cx| entries(cx, ws) > before);
    // Give a second entry the time to show up if the gesture made one.
    for _ in 0..10 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        entries(cx, ws),
        before + count,
        "{what}: {count} undo entries"
    );
}

/// One Undo takes the last gesture back and leaves the entries before it.
fn undo_one(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    what: &str,
) {
    let before = entries(cx, ws);
    undo(cx, window, ws);
    wait_until(cx, what, |cx| entries(cx, ws) < before);
    assert_eq!(entries(cx, ws), before - 1, "{what}: one undo, one entry");
    assert!(ws.read_with(cx, |ws, _| ws.backend().can_undo_redo(Direction::Redo)));
}

#[gpui_kit::test]
fn each_desktop_gesture_adds_one_undo_entry_and_one_undo_takes_it_back(cx: &mut TestAppContext) {
    let repo = repo();
    // Three changes in the work tree before the window opens, so the Log starts on the working changes.
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    std::fs::write(repo.root().join("n1.txt"), "1\n").unwrap();
    std::fs::write(repo.root().join("n2.txt"), "2\n").unwrap();
    let (window, ws) = open(cx, &repo);

    // Stage all: three files, one entry.
    wait_until(cx, "the changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 3
                && ws.right.read(cx).shows_working_changes()
        })
    });
    one_entry(cx, &ws, "stage all", 1, |cx| {
        run(cx, window, "git_prefix.stage_all")
    });
    assert_eq!(
        repo.git(&["diff", "--cached", "--name-only"])
            .lines()
            .count(),
        3
    );

    // Commit: one entry.
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.right
                .update(cx, |r, cx| r.set_message("Three files", "", w, cx))
        })
    })
    .unwrap();
    one_entry(cx, &ws, "commit", 1, |cx| {
        run(cx, window, "composer.commit")
    });
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]).trim(),
        "Three files"
    );
    undo_one(cx, window, &ws, "undo the commit");
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]).trim(), "add a");
    undo_one(cx, window, &ws, "undo the staging");
    assert!(repo
        .git(&["diff", "--cached", "--name-only"])
        .trim()
        .is_empty());

    // A branch created and checked out through the form: one daemon operation (BranchCreate with checkout),
    // so one entry, and one Undo goes back to the previous branch and removes the created one.
    run(cx, window, "git_prefix.new_branch");
    type_into(cx, window, 0, "feature/one");
    one_entry(cx, &ws, "new branch", 1, |cx| submit(cx, window));
    wait_until(cx, "the checkout", |_| head(&repo) == "feature/one");
    undo_one(cx, window, &ws, "undo the creation and the checkout");
    wait_until(cx, "back on main", |_| head(&repo) == "main");
    wait_until(cx, "the branch gone", |_| !has_branch(&repo, "feature/one"));
    // Redo does both again, in one step.
    run(cx, window, "global.redo");
    wait_until(cx, "the branch again", |_| head(&repo) == "feature/one");
    undo_one(cx, window, &ws, "undo the redone creation");
    wait_until(cx, "back on main again", |_| head(&repo) == "main");

    // A tag.
    run(cx, window, "git_prefix.new_tag");
    type_into(cx, window, 0, "v2");
    one_entry(cx, &ws, "new tag", 1, |cx| submit(cx, window));
    wait_until(cx, "the tag", |_| {
        repo.git(&["tag", "-l", "v2"]).trim() == "v2"
    });
    undo_one(cx, window, &ws, "undo the tag");
    wait_until(cx, "the tag gone", |_| {
        repo.git(&["tag", "-l", "v2"]).trim().is_empty()
    });

    // Stash and pop.
    one_entry(cx, &ws, "stash", 1, |cx| {
        run(cx, window, "git_prefix.stash_push")
    });
    wait_until(cx, "stashed", |_| stashes(&repo) == 1);
    one_entry(cx, &ws, "pop", 1, |cx| {
        run(cx, window, "git_prefix.stash_pop")
    });
    wait_until(cx, "popped", |_| stashes(&repo) == 0);
}

#[gpui_kit::test]
fn checking_out_a_pull_request_head_is_one_undo_entry(cx: &mut TestAppContext) {
    let repo = repo();
    // The host's `refs/pull/7/head`, a ref of the remote the checkout fetches as a local branch.
    repo.git(&["push", "-q", "origin", "topic:refs/pull/7/head"]);
    let (window, ws) = open(cx, &repo);
    let before = entries(cx, &ws);
    // The action the desktop submits for a pull request's "Check out" row (`Effect::CheckoutPullRequestHead`).
    ws.read_with(cx, |ws, _| {
        ws.backend()
            .submit(gitpoulpi_link::Action::CheckoutPullRequestHead {
                remote: "origin".into(),
                remote_ref: "refs/pull/7/head".into(),
                branch: "pr-7".into(),
            })
    });
    wait_until(cx, "the checkout", |_| head(&repo) == "pr-7");
    wait_until(cx, "the journal", |cx| entries(cx, &ws) > before);
    for _ in 0..10 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(entries(cx, &ws), before + 1, "one journal entry");
    undo_one(cx, window, &ws, "undo the pull request checkout");
    wait_until(cx, "back on main", |_| head(&repo) == "main");
    wait_until(cx, "the branch gone", |_| !has_branch(&repo, "pr-7"));
}
