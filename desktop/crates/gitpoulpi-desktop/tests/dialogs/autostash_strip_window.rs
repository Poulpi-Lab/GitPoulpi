//! The pending auto-stash strip follows what is true now (the terminal UI's `pty_autostash_banner_states`),
//! driven by real clicks on the strip: a conflicted put-back whose files were then discarded says the stash
//! is the only copy and offers Apply again and Keep as stash (never "keep the result", which drops it);
//! Keep as stash asks first only while the working tree holds the partial apply; a narrow strip folds its
//! buttons into a `...` whose menu runs the same commands.

use crate::gesture_common;
use crate::refs_ops_common;

use gesture_common::*;
use gitpoulpi_app::autostash_banner::Situation;
use gitpoulpi_core::domain::{Oid, OperationKind, StashId};
use gitpoulpi_i18n::msg;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState, RepoState};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext};
use refs_ops_common::*;

/// `a.txt` edited on line 1 by the last commit and by a stashed change made before it; the stash put back
/// with a conflict (as the daemon's conflicted pop leaves it) and the record that says so. With `discard`,
/// the put-back changes are then thrown away (unstage everything, discard the file).
fn conflicted_put_back(discard: bool) -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "1\n2\n3\n4\n5\n", "base commit")
        .unwrap()
        .commit_file("a.txt", "1 upstream\n2\n3\n4\n5\n", "upstream edit")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .build();
    let upstream = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    std::fs::write(repo.root().join("a.txt"), "1 local\n2\n3\n4\n5\n").unwrap();
    repo.git(&["stash", "push", "-q"]);
    repo.git(&["reset", "-q", "--hard", &upstream]);
    assert!(
        repo.try_git(&["stash", "apply"]).is_none(),
        "the put-back conflicts"
    );
    let commit = Oid::from_hex(repo.git(&["rev-parse", "stash@{0}"]).trim()).unwrap();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut file = RepoState::load(&path).unwrap_or_default();
    file.pending_auto_stash = Some(PendingAutoStash {
        paths: vec!["a.txt".into()],
        stash_id: StashId(0),
        stash_commit: Some(commit),
        reason: OperationKind::Pull,
        created_at: 0,
        state: PendingAutoStashState::Conflicted,
        error: None,
        after_operation: false,
    });
    file.save(&path).unwrap();
    if discard {
        repo.git(&["reset", "-q"]);
        repo.git(&["checkout", "--", "a.txt"]);
    }
    repo
}

fn situation(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> Option<Situation> {
    ws.read_with(cx, |ws, cx| {
        ws.pending_auto_stash()
            .map(|p| ws.auto_stash_situation(p, cx))
    })
}

fn labels(cx: &mut TestAppContext, ws: &Entity<gitpoulpi_desktop::app::Workspace>) -> Vec<String> {
    ws.read_with(cx, |ws, cx| ws.auto_stash_button_labels(cx))
}

fn clean(repo: &FixtureRepo) -> bool {
    repo.git(&["status", "--porcelain"]).trim().is_empty()
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let p = centre(cx, window, sel);
    click_at(cx, window, p, Modifiers::default());
}

fn wide(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
    v.run_until_parked();
    settle(cx, window);
}

/// The stuck state: after a conflicted put-back the changes were thrown away. The strip says they are only
/// in the stash, offers to apply it again or keep it as a stash, and the Keep as stash button clears the
/// strip without asking, the stash still listed and the working tree untouched.
#[gpui_kit::test]
fn a_discarded_put_back_says_the_stash_is_the_only_copy_and_keep_as_stash_clears_it(
    cx: &mut TestAppContext,
) {
    let repo = conflicted_put_back(true);
    let (window, ws) = open_waiting(cx, &repo, "main");
    wait_until(cx, "the discarded situation", |cx| {
        situation(cx, &ws) == Some(Situation::Discarded)
    });
    let shown = labels(cx, &ws);
    assert!(
        shown.contains(&msg::autostash::POP_AGAIN.get().to_string()),
        "{shown:?}"
    );
    assert!(
        shown.contains(&msg::autostash::KEEP.get().to_string()),
        "{shown:?}"
    );
    assert!(
        !shown.contains(&msg::autostash::FINISH.get().to_string()),
        "never the button that drops the only copy: {shown:?}"
    );
    wide(cx, window);
    click(cx, window, "stash-keep");
    assert!(!dialog_open(cx, window), "nothing in the tree: no question");
    wait_until(cx, "the strip gone", |cx| {
        ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_none())
    });
    assert_eq!(stashes(&repo), 1, "the stash stays in the list");
    assert!(clean(&repo), "nothing touched");
}

/// Keep as stash with the conflicted partial apply still in the tree: the strip button asks first (nothing
/// changes on Cancel), then the tree is clean and the stash listed.
#[gpui_kit::test]
fn keep_as_stash_with_the_partial_apply_in_the_tree_asks_first(cx: &mut TestAppContext) {
    let repo = conflicted_put_back(false);
    let (window, ws) = open_waiting(cx, &repo, "main");
    wait_until(cx, "the conflicted situation", |cx| {
        situation(cx, &ws) == Some(Situation::Conflicts(1))
    });
    let shown = labels(cx, &ws);
    assert_eq!(shown[0], msg::merge::BANNER_RESOLVE.get(), "{shown:?}");
    assert!(
        shown.contains(&msg::autostash::KEEP.get().to_string()),
        "{shown:?}"
    );
    wide(cx, window);
    click(cx, window, "stash-keep");
    assert!(dialog_open(cx, window), "Keep as stash asks first");
    answer(cx, window, 1);
    assert!(!clean(&repo), "Cancel changes nothing");
    assert!(ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_some()));
    click(cx, window, "stash-keep");
    answer(cx, window, 0);
    wait_until(cx, "the strip gone", |cx| {
        ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_none())
    });
    wait_until(cx, "the partial apply out", |_| clean(&repo));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1 upstream\n2\n3\n4\n5\n"
    );
    assert_eq!(stashes(&repo), 1);
}

/// A narrow window loses no button: what does not fit is behind a `...` at the end of the strip, the way
/// forward and Keep as stash stay on the row longest, and a row of its menu runs the folded button.
#[gpui_kit::test]
fn a_narrow_strip_folds_its_buttons_into_a_more_menu_that_runs_them(cx: &mut TestAppContext) {
    let repo = conflicted_put_back(false);
    let (window, ws) = open_waiting(cx, &repo, "main");
    wait_until(cx, "the conflicted situation", |cx| {
        situation(cx, &ws) == Some(Situation::Conflicts(1))
    });
    // Wide enough for the words' half of the row and every button.
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(3200.0), gpui_kit::px(1200.0)));
    settle(cx, window);
    let strip = bounds(cx, window, "stuck-autostash");
    assert!(drawn(cx, window, "stash-drop"), "{strip:?}");
    assert!(!drawn(cx, window, "stuck-autostash-more"), "wide: no `...`");
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(900.0)));
    }
    settle(cx, window);
    settle(cx, window);
    assert!(
        drawn(cx, window, "stuck-autostash-more"),
        "the `...` button"
    );
    assert!(drawn(cx, window, "stash-resolve"), "the way forward stays");
    assert!(drawn(cx, window, "stash-keep"), "Keep as stash stays");
    assert!(
        !drawn(cx, window, "stash-over"),
        "Undo and re-apply folds first"
    );
    let strip = bounds(cx, window, "stuck-autostash");
    let more = bounds(cx, window, "stuck-autostash-more");
    assert!(
        more.right() <= strip.right() + gpui_kit::px(1.0),
        "{more:?} {strip:?}"
    );
    click(cx, window, "stuck-autostash-more");
    let rows = ws
        .read_with(cx, |ws, cx| {
            ws.ref_menu().map(|m| {
                let m = m.read(cx);
                (m.title().map(str::to_string), m.labels())
            })
        })
        .expect("the menu opens");
    assert_eq!(rows.0.as_deref(), Some(msg::button_bar::MORE.get()));
    let over = msg::autostash::START_OVER.get();
    let ix = rows
        .1
        .iter()
        .position(|l| l == over)
        .unwrap_or_else(|| panic!("Undo and re-apply folded: {:?}", rows.1));
    click(cx, window, &format!("strip-more-row-{ix}"));
    assert!(
        dialog_open(cx, window),
        "the folded Undo and re-apply ran: it asks first"
    );
    answer(cx, window, 1);
    assert!(ws.read_with(cx, |ws, _| ws.pending_auto_stash().is_some()));
}
