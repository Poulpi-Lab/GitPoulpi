//! The banner strips over the Log, driven by real gestures: where they sit (over the Log's column, not
//! the whole window), the terminal UI's order and its two slots, the rebase strip's own words and buttons
//! (Resolve only while it stopped on a conflict, Skip without asking), and the proactive conflict badge.

use crate::commit_ops_common;
use crate::gesture_common;

use std::time::{Duration, SystemTime};

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_core::domain::conflict_prevention::{ConflictPrediction, PredictionStatus};
use gitpoulpi_core::domain::{Oid, OperationKind, OperationState, StashId};
use gitpoulpi_i18n::msg;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState, RepoState};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn conflicting_merge() -> FixtureRepo {
    conflicting_merge_with(false)
}

/// With `stash`, an auto-stash of `z.txt` and its record exist before the merge stops.
fn conflicting_merge_with(stash: bool) -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "base\n", "add a")
        .unwrap()
        .commit_file("z.txt", "z\n", "add z")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "a.txt", "side\n", "side edits a");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "a.txt", "main\n", "main edits a");
    if stash {
        std::fs::write(repo.root().join("z.txt"), "changed\n").unwrap();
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
            state: PendingAutoStashState::Applied,
            error: None,
            after_operation: false,
        });
        file.save(&path).unwrap();
    }
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

fn linear() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .commit_file("three.txt", "3\n", "three")
        .unwrap()
        .build()
}

fn wait_for_merge(cx: &mut TestAppContext, ws: &Entity<gitpoulpi_desktop::app::Workspace>) {
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
}

#[gpui_kit::test]
fn the_strip_sits_on_the_logs_column_above_its_titles_not_across_the_window(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_for_merge(cx, &ws);
    let strip = bounds(cx, window, "operation-banner");
    let head = bounds(cx, window, "log-head-0");
    // Over the Log's column: right of the Refs pane, left of the details pane, above the column titles.
    assert!(strip.origin.x > gpui_kit::px(100.0), "{strip:?}");
    assert!(
        strip.bottom() <= head.top() + gpui_kit::px(1.0),
        "{strip:?} {head:?}"
    );
    assert!(strip.origin.x <= head.origin.x, "{strip:?} {head:?}");
    // The Log keeps all its width: the strip does not reach the details pane.
    let win = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    assert!(strip.right() < win.width, "{strip:?}");
    // The words and the buttons of a merge with a conflict: Resolve, Abort merge.
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.banner_button_labels(cx)),
        [
            msg::merge::BANNER_RESOLVE.get().to_string(),
            msg::merge::BANNER_ABORT_MERGE.get().to_string()
        ]
    );
    let resolve = bounds(cx, window, "op-resolve");
    let abort = bounds(cx, window, "op-abort");
    assert!(resolve.right() <= abort.left(), "buttons keep their order");
    assert!(abort.right() <= strip.right(), "inside the strip");
}

#[gpui_kit::test]
fn a_rebase_stopped_on_an_edit_has_its_own_words_and_no_resolve_and_skip_does_not_ask(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    select(cx, &ws, oid(&repo, "HEAD~3"));
    run(
        cx,
        window,
        "palette.interactive_rebase_from_selected_commit",
    );
    assert!(rebase_open(cx, window));
    press(cx, window, "down");
    press(cx, window, "e");
    press(cx, window, "ctrl-s");
    let git_dir = repo.root().join(".git");
    wait_until(cx, "the rebase stopped", |_| {
        git_dir.join("rebase-merge").exists()
    });
    wait_until(cx, "the banner", |cx| {
        ws.read_with(cx, |ws, cx| !ws.banner_button_labels(cx).is_empty())
    });
    // Continue, Skip, Abort: no Resolve, the rebase did not stop on a conflict.
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.banner_button_labels(cx)),
        [
            msg::merge::BANNER_CONTINUE.get().to_string(),
            msg::rebase_banner::SKIP.get().to_string(),
            msg::merge::BANNER_ABORT.get().to_string()
        ]
    );
    // Its words, without a conflict tail.
    let text = ws
        .read_with(cx, |ws, _| {
            ws.operation()
                .map(|s| gitpoulpi_desktop::app::banner_text(s, 0))
        })
        .unwrap();
    assert!(text.contains("2/3") || text.contains("2/"), "{text}");
    assert!(
        !text.contains(msg::merge::BANNER_ALL_RESOLVED.get()),
        "no tail: {text}"
    );
    // Skip does not ask: it runs at once.
    let p = centre(cx, window, "op-skip");
    click_at(cx, window, p, NONE);
    assert!(!dialog_open(cx, window), "Skip does not ask");
    wait_until(cx, "the rebase finished", |_| {
        !git_dir.join("rebase-merge").exists()
    });
}

#[gpui_kit::test]
fn two_strips_fill_the_top_and_bottom_rows_in_the_terminal_uis_order_and_a_third_is_not_drawn(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge_with(true);
    // A stale lock, beside the merge and the auto-stash.
    let lock = repo.root().join(".git").join("index.lock");
    std::fs::write(&lock, "").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_for_merge(cx, &ws);
    wait_until(cx, "the lock and the record seen", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.index_lock().is_some_and(|l| l.stale) && ws.pending_auto_stash().is_some()
        })
    });
    let top = bounds(cx, window, "operation-banner");
    let bottom = bounds(cx, window, "stuck-autostash");
    let head = bounds(cx, window, "log-head-0");
    assert!(top.bottom() <= head.top() + gpui_kit::px(1.0));
    assert!(
        bottom.top() >= head.bottom(),
        "the second strip is under the Log's rows"
    );
    assert_eq!(bottom.origin.x, top.origin.x);
    assert!(
        !drawn(cx, window, "stuck-lock"),
        "a third strip has no room"
    );
}

#[gpui_kit::test]
fn the_conflict_badge_shows_for_this_head_only_and_its_button_opens_the_popup(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    assert!(
        !drawn(cx, window, "conflict-badge"),
        "nothing predicted yet"
    );
    let head = oid(&repo, "HEAD");
    let prediction = |head: Oid| ConflictPrediction {
        status: PredictionStatus::Conflicts,
        head: Some(head.to_hex()),
        base_ref: Some("origin/main".to_string()),
        files: vec!["a.txt".to_string(), "b.txt".to_string()],
        ..Default::default()
    };
    // An answer for another commit is not shown.
    ws.update(cx, |ws, cx| {
        ws.adopt_prediction(prediction(Oid([9; 20])), cx)
    });
    assert!(!drawn(cx, window, "conflict-badge"));
    ws.update(cx, |ws, cx| ws.adopt_prediction(prediction(head), cx));
    assert!(drawn(cx, window, "conflict-badge"));
    let text = msg::conflict_prevention::badge(2, "origin/main");
    assert_eq!(gitpoulpi_desktop::app::badge_text(&prediction(head)), text);
    // The button is the palette's `Conflicts: Show predicted conflicts`.
    let p = centre(cx, window, "conflict-badge-show");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the popup or its note", |cx| {
        dialog_open(cx, window) || !notice(cx, &ws).is_empty()
    });
}

fn resize(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, w: f32, h: f32) {
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    v.run_until_parked();
    settle(cx, window);
}

/// Which of the banner's three texts is drawn (the index in its selector), if any.
fn text_index(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> Option<usize> {
    (0..3).find(|i| drawn(cx, window, &format!("operation-banner-text-{i}")))
}

#[gpui_kit::test]
fn a_narrow_banner_falls_back_to_shorter_words_then_drops_buttons_from_the_left(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_for_merge(cx, &ws);
    resize(cx, window, 1920.0, 1200.0);
    // Wide: the full words and every button.
    assert_eq!(text_index(cx, window), Some(0));
    assert!(drawn(cx, window, "op-resolve") && drawn(cx, window, "op-abort"));
    let (mut last_text, mut last_room, mut last_buttons) = (0, f32::MAX, 1);
    let mut dropped_resolve_at = None;
    let mut shortened_at = None;
    let mut width = 1920.0;
    while width >= 420.0 {
        resize(cx, window, width, 1200.0);
        let strip = bounds(cx, window, "operation-banner");
        if strip.size.width < gpui_kit::px(160.0) {
            // Not even room for the Abort button: nothing to say about the layout.
            break;
        }
        let text = text_index(cx, window).expect("a text is always drawn");
        // With the same buttons the words only ever get shorter as the strip's own width shrinks (a dropped
        // button gives its room back to them).
        let room = strip.size.width.as_f32();
        let buttons = usize::from(drawn(cx, window, "op-resolve"));
        assert!(
            text >= last_text || room > last_room || buttons != last_buttons,
            "{width}: text {text} after {last_text} at {room} (was {last_room})"
        );
        (last_text, last_room, last_buttons) = (text, room, buttons);
        if text > 0 && shortened_at.is_none() {
            shortened_at = Some(width);
        }
        // Abort is the button that stays; it is inside the strip, and so is every other part.
        let abort = bounds(cx, window, "op-abort");
        assert!(
            abort.right() <= strip.right() + gpui_kit::px(1.0),
            "{width}: {abort:?} {strip:?}"
        );
        let text_box = bounds(cx, window, &format!("operation-banner-text-{text}"));
        assert!(
            text_box.right() <= abort.left() + gpui_kit::px(1.0),
            "{width}"
        );
        if !drawn(cx, window, "op-resolve") && dropped_resolve_at.is_none() {
            dropped_resolve_at = Some(width);
            // The first button to give way is the left one (Resolve); Abort stays.
            assert!(drawn(cx, window, "op-abort"));
        }
        width -= 60.0;
    }
    let shortened = shortened_at.expect("the words were shortened before the buttons went");
    let dropped = dropped_resolve_at.expect("Resolve was dropped when the strip got narrow");
    assert!(
        dropped <= shortened,
        "the words give way first: shortened at {shortened}, Resolve dropped at {dropped}"
    );
}

#[gpui_kit::test]
fn the_banner_words_are_the_shared_fallbacks_longest_first(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (_window, ws) = open_log(cx, &repo, 3);
    wait_for_merge(cx, &ws);
    let texts = ws
        .read_with(cx, |ws, _| {
            ws.operation()
                .map(|s| gitpoulpi_desktop::app::banner_texts(s, 1))
        })
        .unwrap();
    assert_eq!(texts.len(), 3);
    assert!(texts[0].chars().count() > texts[1].chars().count());
    assert!(texts[1].chars().count() > texts[2].chars().count());
    assert!(texts[1].contains(&msg::merge::BANNER_MERGE_SHORT.get().to_string()));
}

#[gpui_kit::test]
fn a_settings_change_forgets_the_prediction_so_it_is_asked_again(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    let head = oid(&repo, "HEAD");
    ws.update(cx, |ws, cx| {
        ws.adopt_prediction(
            ConflictPrediction {
                status: PredictionStatus::Conflicts,
                head: Some(head.to_hex()),
                base_ref: Some("origin/main".to_string()),
                files: vec!["a.txt".to_string()],
                ..Default::default()
            },
            cx,
        )
    });
    assert!(drawn(cx, window, "conflict-badge"));
    // The Base branches or the switch may have changed: the answer is dropped, not kept for the old settings.
    ws.update(cx, |ws, cx| ws.settings_changed(cx));
    assert!(!drawn(cx, window, "conflict-badge"));
}
