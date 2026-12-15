//! Headless tests of branches on the real main window: the forms and questions that come first, name
//! validation, the safety confirmations, merge, rebase and fast-forward, each against a fixture repository
//! with a local bare repository as its remote, with Undo after every mutation.

use crate::gesture_common;
use crate::refs_ops_common;

use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::BannerButton;
use gitpoulpi_desktop::commands::refs_ops::RefOp;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_i18n::msg;
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext};
use refs_ops_common::*;

// -- branches ---------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_new_branch_is_created_at_head_after_its_name_passes_the_checks_and_undo_removes_it(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let main_at = repo.git(&["rev-parse", "main"]);
    // Named inline in the Log (the terminal UI's box on HEAD's row). Refused names keep the box open with
    // the reason on the row; nothing is created.
    for bad in ["has space", "main", "x..y", ""] {
        run(cx, window, "git_prefix.new_branch");
        assert!(inline_open(cx, &ws), "the inline box is open");
        assert!(!dialog_open(cx, window), "no form");
        name_inline(cx, window, bad);
        assert!(inline_open(cx, &ws), "{bad:?} keeps the box open");
        assert!(inline_error(cx, &ws).is_some(), "{bad:?} says why");
        press(cx, window, "escape");
        assert!(!inline_open(cx, &ws));
    }
    assert_eq!(branches(&repo).len(), 2, "main and topic only");
    // Enter creates it at HEAD and checks it out (the terminal UI's `BranchCreate`).
    run(cx, window, "git_prefix.new_branch");
    name_inline(cx, window, "feature/new");
    assert!(!inline_open(cx, &ws));
    wait_until(cx, "the branch", |_| has_branch(&repo, "feature/new"));
    wait_until(cx, "checked out", |_| head(&repo) == "feature/new");
    assert_eq!(
        repo.git(&["rev-parse", "feature/new"]),
        main_at,
        "created at HEAD"
    );
    undo(cx, window, &ws);
    wait_until(cx, "the branch gone", |_| !has_branch(&repo, "feature/new"));
}

#[gpui_kit::test]
fn the_inline_box_moves_the_log_cursor_but_the_right_pane_stays(cx: &mut TestAppContext) {
    // The terminal UI's inline name box selects its commit's row (`frame.rs`) and the pane beside the Log
    // keeps what it showed: with the WIP row selected, the working changes stay there.
    let repo = repo();
    dirty(&repo);
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the working changes on the right", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    run(cx, window, "git_prefix.new_branch");
    assert!(inline_open(cx, &ws), "the inline box is open");
    frames(cx, window, 3);
    let head_at = repo.git(&["rev-parse", "HEAD"]);
    let selected = ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit());
    assert_eq!(
        selected.map(|o| o.to_string()),
        Some(head_at.trim().to_string()),
        "the Log's cursor is on HEAD's row"
    );
    assert!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes()),
        "the right pane still shows the working changes"
    );
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes()));
}

#[gpui_kit::test]
fn the_name_box_asks_the_name_only_and_checks_the_new_branch_out(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // Without a Ref column the Log cannot carry the inline box: the name box (a form) takes over.
    run(cx, window, "palette.toggle_column_ref");
    run(cx, window, "git_prefix.new_branch");
    // The terminal UI's name box: one field, no checkout choice (its `BranchCreate` always checks out).
    let fields = form(cx).read_with(cx, |f, _| f.spec().fields.len());
    assert_eq!(fields, 1, "the name only");
    type_into(cx, window, 0, "go");
    submit(cx, window);
    wait_until(cx, "HEAD on the new branch", |_| head(&repo) == "go");
    undo(cx, window, &ws);
    wait_until(cx, "undone", |_| {
        head(&repo) == "main" || !has_branch(&repo, "go")
    });
}

#[gpui_kit::test]
fn a_double_click_checks_a_branch_out_and_a_remote_branch_goes_through_a_tracking_branch(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // Checkout of a local branch through the palette command on the selection.
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.checkout_selected_ref");
    wait_until(cx, "topic checked out", |_| head(&repo) == "topic");
    undo(cx, window, &ws);
    wait_until(cx, "back on main", |cx| {
        head(&repo) == "main" && shown_head(cx, &ws).as_deref() == Some("main")
    });

    // A remote branch no local branch tracks: offer to create one, never a detached checkout.
    run_op(
        cx,
        window,
        &ws,
        RefOp::Checkout,
        Some(RefTarget::Remote("origin/remote-only".into())),
    );
    assert!(dialog_open(cx, window), "asks before creating the branch");
    assert!(question_title(cx).contains("remote-only"));
    answer(cx, window, 1);
    assert!(!has_branch(&repo, "remote-only"), "cancel creates nothing");
    run_op(
        cx,
        window,
        &ws,
        RefOp::Checkout,
        Some(RefTarget::Remote("origin/remote-only".into())),
    );
    answer(cx, window, 0);
    wait_until(cx, "the tracking branch", |_| head(&repo) == "remote-only");
    assert_eq!(
        repo.git(&["config", "branch.remote-only.remote"]).trim(),
        "origin"
    );
    // Its "undid" line lands after the checkout, and the next command's answer must not be covered by it.
    undo_latest(cx, window, &ws);
    wait_until(cx, "back on main", |cx| {
        head(&repo) == "main" && shown_head(cx, &ws).as_deref() == Some("main")
    });

    // A remote branch whose local name is taken by an unrelated branch says so and does nothing.
    run_op(
        cx,
        window,
        &ws,
        RefOp::Checkout,
        Some(RefTarget::Remote("origin/topic".into())),
    );
    assert!(!dialog_open(cx, window));
    wait_until(cx, "the refusal", |cx| notice(cx, &ws).contains("topic"));
    assert_eq!(head(&repo), "main");
}

#[gpui_kit::test]
fn a_tag_checks_out_detached(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run_op(
        cx,
        window,
        &ws,
        RefOp::Checkout,
        Some(RefTarget::Tag("v1".into())),
    );
    wait_until(cx, "detached", |_| head(&repo).is_empty());
    undo(cx, window, &ws);
    wait_until(cx, "on main again", |_| head(&repo) == "main");
}

/// Replaces what the focused field holds with `text` and presses Enter.
fn retype(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, text: &str) {
    draw_frames(cx, window);
    press(cx, window, "ctrl-a");
    cx.simulate_input(window, text);
    draw_frames(cx, window);
    press(cx, window, "enter");
    draw_frames(cx, window);
}

fn refs_rename_open(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> bool {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).rename_open())
}

/// A click on the drawn element `sel`.
fn click_on(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &'static str) {
    frames(cx, window, 3);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let at = v.debug_bounds(sel).expect("drawn").center();
    v.simulate_click(at, Default::default());
    v.run_until_parked();
}

#[gpui_kit::test]
fn renaming_validates_the_name_and_undo_restores_it(cx: &mut TestAppContext) {
    // The palette's rename (the terminal UI's `RenameSpot::Auto`): the box over the branch's LOCAL row,
    // the name typed; a refused name keeps it open with the reason.
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.rename_selected_branch");
    assert!(!dialog_open(cx, window), "no name box");
    assert!(refs_rename_open(cx, &ws), "the box over the LOCAL row");
    assert!(!inline_open(cx, &ws), "not in the Log");
    let typed = ws.read_with(cx, |ws, cx| ws.refs.read(cx).rename_text(cx));
    assert_eq!(typed.as_deref(), Some("topic"), "it starts on the name");
    draw_frames(cx, window);
    let drawn = gpui_kit::VisualTestContext::from_window(window, cx).debug_bounds("refs-rename");
    assert!(drawn.is_some(), "the box is drawn on the row");
    retype(cx, window, "main");
    assert!(refs_rename_open(cx, &ws), "a taken name keeps it open");
    assert!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).rename_error().is_some()),
        "and says why"
    );
    retype(cx, window, "renamed");
    assert!(!refs_rename_open(cx, &ws));
    wait_until(cx, "renamed", |_| {
        has_branch(&repo, "renamed") && !has_branch(&repo, "topic")
    });
    undo(cx, window, &ws);
    wait_until(cx, "renamed back", |_| has_branch(&repo, "topic"));
}

#[gpui_kit::test]
fn the_refs_menu_renames_over_the_row_and_letters_stay_typing(cx: &mut TestAppContext) {
    // The menu's Rename row, clicked (the terminal UI's `RenameSpot::Refs`). The rows' letter keys type
    // into the box; Esc closes it and nothing is renamed.
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let at = row_point(cx, window, &ws, local("topic"));
    sim(
        cx,
        window,
        gpui_kit::MouseDownEvent {
            position: at,
            modifiers: Default::default(),
            button: gpui_kit::MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
    cx.run_until_parked();
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    let ix = labels
        .iter()
        .position(|l| l.contains("Rename"))
        .unwrap_or_else(|| panic!("no Rename row in {labels:?}"));
    click_on(
        cx,
        window,
        Box::leak(format!("ref-menu-row-{ix}").into_boxed_str()),
    );
    assert!(refs_rename_open(cx, &ws), "the box over the LOCAL row");
    draw_frames(cx, window);
    let hint = cx
        .update_window(window, |_, w, cx| ws.read(cx).mode_hint(w, cx))
        .unwrap();
    assert_eq!(
        hint.as_deref(),
        Some("(Enter: confirm, Esc: cancel)"),
        "the footer names its keys"
    );
    cx.simulate_input(window, "jkhl");
    draw_frames(cx, window);
    let typed = ws.read_with(cx, |ws, cx| ws.refs.read(cx).rename_text(cx));
    assert_eq!(typed.as_deref(), Some("topicjkhl"), "the letters are typed");
    press(cx, window, "escape");
    assert!(!refs_rename_open(cx, &ws));
    assert!(has_branch(&repo, "topic"));
}

#[gpui_kit::test]
fn alt_right_and_alt_left_scroll_the_selected_section_sideways(cx: &mut TestAppContext) {
    // The terminal UI's `refs.scroll_right` / `refs.scroll_left`: a name wider than the section is reached
    // by scrolling it sideways, four cells a press, never past either end.
    use gitpoulpi_desktop::panels::refs::SectionKind;
    let repo = repo();
    let long = "feature/a-very-long-branch-name-that-is-much-wider-than-the-refs-pane-is";
    repo.git(&["branch", long]);
    let (window, ws) = open(cx, &repo);
    // The row selected and the Refs pane holding the keyboard (a right click on a branch row keeps the
    // keyboard where it was, as the terminal UI's does, so the pane is given it here).
    select(cx, &ws, local(long));
    cx.update_window(window, |_, w, cx| {
        let handle = ws.read(cx).refs.read(cx).focus_handle(cx);
        handle.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let scrolled = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).section_scrolled_x(SectionKind::Local)
        })
    };
    draw_frames(cx, window);
    assert_eq!(scrolled(cx), 0.0);
    press(cx, window, "alt-right");
    draw_frames(cx, window);
    let once = scrolled(cx);
    assert!(once > 0.0, "it moved right");
    press(cx, window, "alt-right");
    draw_frames(cx, window);
    assert!(scrolled(cx) > once, "a press is one step");
    for _ in 0..200 {
        press(cx, window, "alt-right");
    }
    draw_frames(cx, window);
    let end = scrolled(cx);
    press(cx, window, "alt-right");
    draw_frames(cx, window);
    assert_eq!(scrolled(cx), end, "it stops at the end");
    for _ in 0..200 {
        press(cx, window, "alt-left");
    }
    draw_frames(cx, window);
    assert_eq!(scrolled(cx), 0.0, "and back at the start");
}

#[gpui_kit::test]
fn with_local_folded_the_palette_rename_takes_the_pill_then_the_name_box(cx: &mut TestAppContext) {
    // `RenameSpot::Auto`: LOCAL folded (a click on its header), the pill on screen takes the box; with
    // the Ref column hidden too, the name box.
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    click_on(cx, window, "sec-head-0");
    run(cx, window, "palette.rename_selected_branch");
    assert!(!refs_rename_open(cx, &ws));
    assert!(inline_open(cx, &ws), "the pill's box in the Log");
    press(cx, window, "escape");
    run(cx, window, "palette.toggle_column_ref");
    run(cx, window, "palette.rename_selected_branch");
    assert!(dialog_open(cx, window), "the name box");
}

#[gpui_kit::test]
fn deleting_a_branch_asks_first_offers_a_way_for_the_checked_out_one_and_undo_brings_it_back(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::guided as g;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // The checked-out branch: the guided question (check out another branch, then delete), no dialog.
    select(cx, &ws, local("main"));
    run(cx, window, "git_prefix.delete_ref");
    wait_until(cx, "the question", |cx| question_menu(cx, &ws).is_some());
    assert!(!dialog_open(cx, window));
    let (title, rows) = question_menu(cx, &ws).unwrap();
    assert_eq!(title, g::delete_checked_out("main"));
    assert!(
        rows.iter()
            .any(|r| *r == g::choice_switch_delete("topic", "main")),
        "{rows:?}"
    );
    press(cx, window, "escape");
    assert!(has_branch(&repo, "main"));
    assert_eq!(head(&repo), "main");

    select(cx, &ws, local("topic"));
    run(cx, window, "git_prefix.delete_ref");
    wait_until(cx, "the confirmation", |cx| dialog_open(cx, window));
    assert!(question_title(cx).contains("topic"));
    // The terminal UI's confirmation box: Delete is focused (y / Enter confirm, as `InputMode::Confirm`),
    // and Cancel keeps the branch.
    let highlighted = cx
        .update(|cx| dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().highlight_first);
    assert!(highlighted, "the confirming button is focused");
    answer(cx, window, 1);
    assert!(has_branch(&repo, "topic"));
    run(cx, window, "git_prefix.delete_ref");
    wait_until(cx, "the confirmation again", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "topic deleted", |_| !has_branch(&repo, "topic"));
    undo(cx, window, &ws);
    wait_until(cx, "topic back", |_| has_branch(&repo, "topic"));
}

#[gpui_kit::test]
fn the_remote_branch_can_be_deleted_after_a_confirmation_naming_the_remote(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.delete_selected_remote_branch");
    assert!(dialog_open(cx, window));
    let title = question_title(cx);
    assert!(
        title.contains("origin") && title.contains("topic"),
        "{title}"
    );
    assert_eq!(
        confirm_hint(cx),
        "",
        "the terminal UI's Confirm box has no key line (no \"confirm the discard\" for a delete)"
    );
    answer(cx, window, 1);
    assert!(remote_has(&repo, "refs/heads/topic"), "cancel keeps it");
    run(cx, window, "palette.delete_selected_remote_branch");
    answer(cx, window, 0);
    wait_until(cx, "gone from the remote", |_| {
        !remote_has(&repo, "refs/heads/topic")
    });
    assert!(has_branch(&repo, "topic"), "the local branch stays");
}

#[gpui_kit::test]
fn the_upstream_is_set_and_unset_from_the_remotes_dialog_and_undo_takes_it_back(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.set_upstream");
    wait_until(cx, "the dialog", |cx| dialog_open(cx, window));
    wait_until(cx, "the remotes", |cx| {
        gesture_common::drawn(cx, window, "remotes-row-0")
    });
    type_into(cx, window, 0, "nowhere/topic");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "an unknown remote is refused");
    type_into(cx, window, 0, "origin/topic");
    submit(cx, window);
    wait_until(cx, "upstream set", |_| {
        repo.try_git(&["config", "branch.topic.remote"]).is_some()
    });
    undo(cx, window, &ws);
    wait_until(cx, "upstream undone", |_| {
        repo.try_git(&["config", "branch.topic.remote"]).is_none()
    });
}

#[gpui_kit::test]
fn merge_rebase_and_fast_forward_act_on_the_selected_branch_and_each_undoes_as_one_entry(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let main_before = repo.git(&["rev-parse", "main"]);
    let topic = repo.git(&["rev-parse", "topic"]);

    // Merge topic into main (a fast-forward here).
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.merge_selected_ref");
    wait_until(cx, "merged", |_| is_ancestor(&repo, "topic", "main"));
    undo_latest(cx, window, &ws);
    wait_until(cx, "merge undone", |_| {
        repo.git(&["rev-parse", "main"]) == main_before
    });

    // Fast-forward the checked-out branch to the selected one.
    run(cx, window, "palette.fast_forward_current_to_selected");
    wait_until(cx, "fast-forwarded", |_| {
        repo.git(&["rev-parse", "main"]) == topic
    });
    undo_latest(cx, window, &ws);
    // The next row reads where main is from the sidebar: wait until it follows.
    wait_until(cx, "fast-forward undone", |cx| {
        repo.git(&["rev-parse", "main"]) == main_before
            && ws.read_with(cx, |ws, cx| {
                ws.refs
                    .read(cx)
                    .snapshot()
                    .head()
                    .is_some_and(|(_, at)| at.to_hex() == main_before.trim())
            })
    });

    // Fast-forward the selected branch to the checked-out one: topic is ahead, so it is refused by the
    // daemon or said before sending; either way nothing moves.
    run(cx, window, "palette.fast_forward_selected_to_current");
    cx.run_until_parked();
    assert_eq!(repo.git(&["rev-parse", "topic"]), topic);
}

#[gpui_kit::test]
fn rebasing_onto_the_selected_branch_replays_the_commits_and_a_conflict_is_reported(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // main gets its own commit, so topic diverges from it.
    repo.git(&["commit", "--allow-empty", "-m", "main moves on"]);
    repo.git(&["checkout", "topic"]);
    wait_until(cx, "the window to follow", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().head().map(|h| h.0.to_string()) == Some("topic".into())
        })
    });
    select(cx, &ws, local("main"));
    run(cx, window, "git_prefix.rebase_onto");
    wait_until(cx, "rebased", |_| is_ancestor(&repo, "main", "topic"));
    undo_latest(cx, window, &ws);
    wait_until(cx, "rebase undone", |_| {
        !is_ancestor(&repo, "main", "topic")
    });

    // A conflicting rebase stops: the operation banner (the one a merge or a cherry-pick uses) shows it,
    // with Resolve (not available yet), Skip and Abort.
    repo.git(&["checkout", "main"]);
    std::fs::write(repo.root().join("t.txt"), "main's version\n").unwrap();
    repo.git(&["add", "t.txt"]);
    repo.git(&["commit", "-m", "conflicting"]);
    repo.git(&["checkout", "topic"]);
    wait_until(cx, "the window to follow", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().head().map(|h| h.0.to_string()) == Some("topic".into())
        })
    });
    select(cx, &ws, local("main"));
    run(cx, window, "git_prefix.rebase_onto");
    wait_until(cx, "the stopped rebase", |cx| {
        ws.read_with(cx, |ws, _| {
            matches!(ws.operation(), Some(OperationState::Rebase(_)))
        })
    });
    let status = ws.read_with(cx, |ws, cx| ws.operation_status(cx)).unwrap();
    assert!(status.contains("topic"), "{status}");
    let buttons = ws.read_with(cx, |ws, cx| ws.banner_button_labels(cx));
    assert!(
        buttons.contains(&msg::rebase_banner::SKIP.get().to_string())
            && buttons.contains(&msg::merge::BANNER_ABORT.get().to_string()),
        "{buttons:?}"
    );
    // Abort asks first and brings the branch back.
    let before = repo.git(&["rev-parse", "topic"]);
    let abort = ws.read_with(cx, |ws, cx| {
        ws.banner_button_labels(cx)
            .iter()
            .position(|l| l == msg::merge::BANNER_ABORT.get())
            .unwrap()
    });
    let _ = abort;
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Abort, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dialog_open(cx, window), "abort asks first");
    answer(cx, window, 0);
    wait_until(cx, "the rebase aborted", |cx| {
        ws.read_with(cx, |ws, _| ws.operation().is_none())
    });
    assert_eq!(repo.git(&["rev-parse", "topic"]), before);
    assert_eq!(head(&repo), "topic");
}

/// The open question's key line.
fn confirm_hint(cx: &mut TestAppContext) -> String {
    cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("a question is open")
        .read_with(cx, |d, _| d.spec().hint.clone())
}

#[gpui_kit::test]
fn a_confirm_that_discards_nothing_carries_no_discard_key_line(cx: &mut TestAppContext) {
    // "Reset every key" was asked with the discard question's key line; the terminal UI's Confirm box
    // draws none, whatever the question.
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::settings::keys_page::ask_reset_all(w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dialog_open(cx, window));
    assert_eq!(confirm_hint(cx), "");
    answer(cx, window, 1);
}

/// "Remotes of main": the whole table shows, its State column ("in sync") included, and the four buttons
/// sit on one row, as the terminal UI's dialog (the State column was cut at the form's usual width).
#[gpui_kit::test]
fn the_remotes_dialog_shows_its_state_column_and_its_buttons_on_one_row(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("main"));
    run(cx, window, "palette.set_upstream");
    wait_until(cx, "the dialog", |cx| dialog_open(cx, window));
    wait_until(cx, "the remotes", |cx| {
        gesture_common::drawn(cx, window, "remotes-row-0")
    });
    frames(cx, window, 3);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let row = v.debug_bounds("remotes-row-0").expect("the row");
    let state = v.debug_bounds("remotes-state-0").expect("the State cell");
    assert!(
        state.size.width >= gpui_kit::px(90.0) && state.right() <= row.right() + gpui_kit::px(1.0),
        "the State cell has room inside the row: {state:?} in {row:?}"
    );
    let submit = v.debug_bounds("form-submit").expect("Apply");
    let cancel = v.debug_bounds("form-cancel").expect("Cancel");
    assert_eq!(
        submit.origin.y, cancel.origin.y,
        "Apply on the same row as Cancel and the other buttons"
    );
}
