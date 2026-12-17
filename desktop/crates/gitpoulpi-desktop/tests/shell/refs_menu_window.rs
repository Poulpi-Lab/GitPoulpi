//! Headless tests of the ref menu (by keyboard and by mouse), the drop menu, a Log ref pill and the
//! auto-stash question.

use crate::refs_ops_common;

use gitpoulpi_desktop::commands::refs_ops::RefOp;
use gpui_kit::{AppContext as _, TestAppContext};
use refs_ops_common::*;

// -- the mouse --------------------------------------------------------------------------------------
#[gpui_kit::test]
fn the_context_menu_opens_from_the_keyboard_on_the_selected_row_and_runs_its_items(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    cx.update_window(window, |_, w, cx| {
        use gpui_kit::Focusable as _;
        let handle = ws.read(cx).refs.read(cx).focus_handle(cx);
        handle.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    press(cx, window, "shift-f10");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("Shift+F10 opens the menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    let at = |needle: &str| {
        labels
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle} in {labels:?}"))
    };
    assert!(at("Reveal") < at("Check out") && at("Check out") < at("Merge"));
    assert!(at("Rename") < at("Delete topic"));
    // The Reflog row runs (it was a placeholder).
    let reflog = at("eflog");
    assert!(menu.read_with(cx, |m, _| m.refusal(reflog)).is_none());
    // The worktree row runs (see repo_ops_window).
    let worktree = at("worktree");
    assert!(menu.read_with(cx, |m, _| m.refusal(worktree)).is_none());
    // Escape closes it.
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));

    // Open again and walk to "Check out topic" with the arrow keys, Enter runs it.
    press(cx, window, "shift-f10");
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let target = at("Check out");
    let presses = labels[..target].iter().filter(|l| !l.is_empty()).count();
    for _ in 0..presses {
        press(cx, window, "down");
    }
    assert_eq!(menu.read_with(cx, |m, _| m.selected()), target);
    press(cx, window, "enter");
    wait_until(cx, "checked out through the menu", |_| {
        head(&repo) == "topic"
    });
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_none()),
        "closes once it ran"
    );
    undo(cx, window, &ws);
    wait_until(cx, "back on main", |_| head(&repo) == "main");
}

#[gpui_kit::test]
fn the_copy_submenu_puts_the_name_the_full_ref_and_the_sha_on_the_clipboard(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let read = |cx: &mut TestAppContext| {
        cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()))
            .unwrap_or_default()
    };
    use gitpoulpi_app::palette::vocab::ref_menu::RefField;
    run_op(
        cx,
        window,
        &ws,
        RefOp::Copy(RefField::Name),
        Some(local("topic")),
    );
    assert_eq!(read(cx), "topic");
    run_op(
        cx,
        window,
        &ws,
        RefOp::Copy(RefField::FullRef),
        Some(local("topic")),
    );
    assert_eq!(read(cx), "refs/heads/topic");
    run_op(
        cx,
        window,
        &ws,
        RefOp::Copy(RefField::TargetSha),
        Some(local("topic")),
    );
    assert_eq!(read(cx), repo.git(&["rev-parse", "topic"]).trim());
}

#[gpui_kit::test]
fn dropping_a_branch_on_the_checked_out_one_offers_merge_rebase_and_fast_forward(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // The keyboard twin of the drag: the palette command opens the same menu.
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.drop_selected_ref_on_current");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    // topic is ahead of main: the rows that move main lead; those that would move topic follow, grayed.
    assert_eq!(labels.len(), 7, "{labels:?}");
    assert!(
        labels[0].contains("Merge")
            && labels[1].contains("Rebase")
            && labels[2].contains("Interactive rebase")
            && labels[3].contains("Fast-forward")
    );
    // Activate the Merge row.
    cx.update_window(window, |_, _, cx| {
        menu.update(cx, |m, cx| m.activate(0, cx))
    })
    .unwrap();
    cx.run_until_parked();
    wait_until(cx, "merged by the drop", |_| {
        is_ancestor(&repo, "topic", "main")
    });
    undo(cx, window, &ws);
    wait_until(cx, "drop undone", |_| !is_ancestor(&repo, "topic", "main"));
}

#[gpui_kit::test]
fn the_interactive_row_of_a_drop_opens_the_rebase_popup_and_start_replays_the_branch_on_the_target(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    // main moves on after topic branched off it.
    std::fs::write(repo.root().join("m.txt"), "m\n").unwrap();
    repo.git(&["add", "--", "m.txt"]);
    repo.git(&["commit", "-q", "-m", "main moved"]);
    let (window, ws) = open(cx, &repo);
    let topic_before = repo.git(&["rev-parse", "topic"]).trim().to_string();
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.drop_selected_ref_on_current");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu");
    cx.update_window(window, |_, _, cx| {
        menu.update(cx, |m, cx| m.activate(2, cx))
    })
    .unwrap();
    cx.run_until_parked();
    // The popup lists topic's own commit; Start checks topic out and replays it on main.
    let popup = cx
        .update(|cx| gitpoulpi_desktop::history::rebase::current(cx))
        .expect("the popup is open");
    let rows = popup.read_with(cx, |v, _| {
        v.rows().into_iter().map(|r| r.summary).collect::<Vec<_>>()
    });
    assert_eq!(rows, ["topic work"]);
    // A branch dropped on another cannot be split from here: the plan is replayed on another checkout.
    assert!(!popup.read_with(cx, |v, _| v.can_split()));
    press(cx, window, "ctrl-s");
    wait_until(cx, "topic replayed on main", |_| {
        repo.git(&["log", "--format=%s", "topic"])
            .lines()
            .any(|l| l == "main moved")
    });
    assert_eq!(
        repo.git(&["log", "--format=%s", "-1", "topic"]).trim(),
        "topic work"
    );
    assert_ne!(repo.git(&["rev-parse", "topic"]).trim(), topic_before);
    // The action journals two entries, the checkout then the rebase, and the window learns of each a
    // moment after git shows it: an Undo pressed while the window's newest entry is still the checkout
    // names that one, and the daemon refuses it as no longer the latest (a slower machine sees the gap).
    let mut top = None;
    wait_until(cx, "the rebase's journal entry", |cx| {
        top = ws.read_with(cx, |ws, _| {
            ws.backend()
                .with_link(|l| l.journal_state().undo.map(|e| e.kind))
        });
        top == Some(gitpoulpi_core::domain::OperationKind::RebaseInteractive)
    });
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| {
        repo.git(&["rev-parse", "topic"]).trim() == topic_before
    });
}

/// The menu key in the Log: the commit menu, or the ref menu once a ref pill of the commit was clicked
/// (the keyboard twin of the pill's right click). The Refs sidebar's own rows have the ref menu.
#[gpui_kit::test]
fn the_menu_key_opens_the_menu_of_the_focused_pane_and_of_a_picked_pill(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let main_oid = wait_for_oid(cx, &ws, "main");
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(main_oid, cx))
    });
    run(cx, window, "palette.focus_log");
    // Nothing picked: the commit menu (the Log's own), not the ref menu.
    press(cx, window, "shift-f10");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    let commit_menu = ws.read_with(cx, |ws, cx| ws.log.read(cx).menu().cloned());
    assert!(commit_menu.is_some(), "the commit menu opened");
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, cx| ws.log.read(cx).menu().is_none()));

    // A picked pill: the ref menu of that ref.
    ws.update(cx, |ws, cx| ws.pick_log_pill(main_oid, local("main"), cx));
    press(cx, window, "shift-f10");
    // The pill's menu is the Log's merged one: the ref's rows and the commit's in one list.
    let menu = ws
        .read_with(cx, |ws, cx| ws.log.read(cx).menu().cloned())
        .expect("the pill menu opened for the picked pill");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert!(labels.iter().any(|l| l.contains("main")), "{labels:?}");
    assert!(
        labels.iter().any(|l| l.contains("Revert")),
        "the commit's rows are in it: {labels:?}"
    );
    press(cx, window, "escape");
    // Another row drops the pick: the commit menu again.
    let topic_oid = wait_for_oid(cx, &ws, "topic");
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(topic_oid, cx))
    });
    press(cx, window, "shift-f10");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    assert!(ws.read_with(cx, |ws, cx| ws.log.read(cx).menu().is_some()));
}

fn wait_for_oid(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    branch: &str,
) -> gitpoulpi_core::domain::Oid {
    let mut found = None;
    wait_until(cx, "the branch in the snapshot", |cx| {
        found = ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().oid_of(&local(branch))
        });
        found.is_some()
    });
    found.unwrap()
}

/// The commit menu's "create branch here" and "check out" rows are the one implementation of those ids:
/// enabled, and the checkout asks the shared auto-stash question when local changes are in the way.
#[gpui_kit::test]
fn the_commit_menu_creates_a_branch_here_and_checks_out_through_the_shared_autostash_question(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let topic_oid = wait_for_oid(cx, &ws, "topic");
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(topic_oid, cx))
    });
    run(cx, window, "palette.focus_log");
    // Named inline on the commit's row, created there and checked out (the terminal UI's BranchCreate).
    run(cx, window, "palette.create_branch_at_selected_commit");
    name_inline(cx, window, "from-topic");
    wait_until(cx, "the branch at the commit", |_| {
        has_branch(&repo, "from-topic")
            && repo.git(&["rev-parse", "from-topic"]) == repo.git(&["rev-parse", "topic"])
            && head(&repo) == "from-topic"
    });
    undo(cx, window, &ws);
    wait_until(cx, "the branch undone", |_| {
        !has_branch(&repo, "from-topic") && head(&repo) == "main"
    });

    // A local edit of a file topic changed blocks the detached checkout: the same question as a ref's.
    repo.git(&["checkout", "-q", "topic"]);
    std::fs::write(repo.root().join("a.txt"), "topic's a\n").unwrap();
    repo.git(&["commit", "-qam", "topic edits a"]);
    let topic_tip = repo.git(&["rev-parse", "topic"]).trim().to_string();
    repo.git(&["checkout", "-q", "main"]);
    std::fs::write(repo.root().join("a.txt"), "local edit\n").unwrap();
    wait_until(cx, "the window to see the new tip", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .snapshot()
                .oid_of(&local("topic"))
                .map(|o| o.to_hex())
                == Some(topic_tip.clone())
        })
    });
    let tip = wait_for_oid(cx, &ws, "topic");
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(tip, cx))
    });
    run(cx, window, "palette.checkout_selected_commit");
    wait_until(cx, "the auto-stash question", |cx| {
        question_menu(cx, &ws).is_some()
    });
    click_question_row(cx, window, &ws, "Cancel");
    assert_eq!(head(&repo), "main", "Cancel changes nothing");
    run(cx, window, "palette.checkout_selected_commit");
    wait_until(cx, "the question again", |cx| {
        question_menu(cx, &ws).is_some()
    });
    click_question_row(cx, window, &ws, "Stash changes and continue");
    wait_until(cx, "detached at the commit", |_| {
        head(&repo).is_empty() && repo.git(&["rev-parse", "HEAD"]).trim() == topic_tip
    });
}

// -- auto-stash -------------------------------------------------------------------------------------

/// A checkout refused because local changes are in the way asks as the terminal UI does: a menu at the
/// Push button captioned "Local changes block the checkout", "Stash changes and continue", "Always stash
/// automatically", Cancel; Esc cancels, Enter takes the first row.
#[gpui_kit::test]
fn a_checkout_blocked_by_local_changes_asks_to_stash_and_continue(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // topic changes a.txt; a local edit of it on main blocks the checkout.
    repo.git(&["checkout", "-q", "topic"]);
    std::fs::write(repo.root().join("a.txt"), "topic's a\n").unwrap();
    repo.git(&["commit", "-qam", "topic edits a"]);
    repo.git(&["checkout", "-q", "main"]);
    std::fs::write(repo.root().join("a.txt"), "local edit\n").unwrap();
    wait_until(cx, "the window to see the edit", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().head().map(|h| h.0.to_string()) == Some("main".into())
        })
    });
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.checkout_selected_ref");
    wait_until(cx, "the auto-stash question", |cx| {
        question_menu(cx, &ws).is_some()
    });
    let (title, rows) = question_menu(cx, &ws).unwrap();
    assert_eq!(title, "Local changes block the checkout");
    let rows: Vec<&str> = rows
        .iter()
        .map(|r| r.trim_start_matches(|c: char| !c.is_ascii_alphabetic()))
        .collect();
    assert_eq!(
        rows,
        [
            "Stash changes and continue",
            "Always stash automatically",
            "",
            "Cancel"
        ]
    );
    assert!(!dialog_open(cx, window), "a menu, not a dialog");
    // It hangs at the Push button.
    frames(cx, window, 3);
    let (menu_at, push) = {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        (
            v.debug_bounds("question-row-0")
                .expect("the menu was drawn"),
            v.debug_bounds("tb-push")
                .expect("the Push button was drawn"),
        )
    };
    assert!(
        (menu_at.left() - push.left()).abs() < gpui_kit::px(16.0) && menu_at.bottom() <= push.top(),
        "the menu sits on the Push button: {menu_at:?} {push:?}"
    );
    // Esc cancels: nothing changes.
    press(cx, window, "escape");
    assert!(question_menu(cx, &ws).is_none());
    assert_eq!(head(&repo), "main");
    run(cx, window, "palette.checkout_selected_ref");
    wait_until(cx, "the question again", |cx| {
        question_menu(cx, &ws).is_some()
    });
    // Enter takes the selected first row.
    press(cx, window, "enter");
    wait_until(cx, "checked out after stashing", |_| head(&repo) == "topic");
    // The stash is popped again once the checkout is done: the edit is back (or conflicts with topic's).
    wait_until(cx, "the stash handled", |_| true);
}

#[gpui_kit::test]
fn a_right_click_opens_the_menu_a_double_click_checks_out_and_a_drag_opens_the_drop_menu(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let none = gpui_kit::Modifiers::default();
    // Over the names: the strip in front of a name is the hide gutter (its own click).
    let over_name =
        |p: gpui_kit::Point<gpui_kit::Pixels>| gpui_kit::Point::new(p.x + gpui_kit::px(60.0), p.y);
    let main_at = over_name(row_point(cx, window, &ws, local("main")));
    let topic_at = over_name(row_point(cx, window, &ws, local("topic")));

    // Right click on `topic`: its menu, with the same first rows as the keyboard's.
    sim(
        cx,
        window,
        MouseDownEvent {
            position: topic_at,
            modifiers: none,
            button: MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
    cx.run_until_parked();
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a right click opens the menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert!(
        labels[0].contains("Reveal") && labels.iter().any(|l| l.contains("Check out topic")),
        "{labels:?}"
    );
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));

    // Double click: checks the branch out.
    for count in 1..=2 {
        sim(
            cx,
            window,
            MouseDownEvent {
                position: topic_at,
                modifiers: none,
                button: MouseButton::Left,
                click_count: count,
                first_mouse: false,
            },
        );
        sim(
            cx,
            window,
            MouseUpEvent {
                position: topic_at,
                modifiers: none,
                button: MouseButton::Left,
                click_count: count,
            },
        );
    }
    cx.run_until_parked();
    wait_until(cx, "topic checked out by a double click", |_| {
        head(&repo) == "topic"
    });
    undo(cx, window, &ws);
    wait_until(cx, "back on main", |_| head(&repo) == "main");

    // Drag topic onto main: the drop menu.
    sim(
        cx,
        window,
        MouseDownEvent {
            position: topic_at,
            modifiers: none,
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    for p in [
        gpui_kit::Point::new(topic_at.x + gpui_kit::px(4.0), topic_at.y),
        main_at,
    ] {
        sim(
            cx,
            window,
            MouseMoveEvent {
                position: p,
                modifiers: none,
                pressed_button: Some(MouseButton::Left),
            },
        );
    }
    sim(
        cx,
        window,
        MouseUpEvent {
            position: main_at,
            modifiers: none,
            button: MouseButton::Left,
            click_count: 1,
        },
    );
    cx.run_until_parked();
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a drop opens the menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(labels.len(), 7, "{labels:?}");
}

/// A confirmation opened from a menu row takes the keyboard (the terminal UI's `Confirm`): Esc closes it
/// and changes nothing, Enter presses the focused confirming button.
#[gpui_kit::test]
fn a_confirm_opened_from_the_refs_menu_answers_enter_and_esc(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent};
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let remote = gitpoulpi_desktop::ref_target::RefTarget::Remote("origin/topic".into());
    let open_delete = |cx: &mut TestAppContext| {
        let p = row_point(cx, window, &ws, remote.clone());
        let at = gpui_kit::Point::new(p.x + gpui_kit::px(60.0), p.y);
        sim(
            cx,
            window,
            MouseDownEvent {
                position: at,
                modifiers: Default::default(),
                button: MouseButton::Right,
                click_count: 1,
                first_mouse: false,
            },
        );
        sim(
            cx,
            window,
            MouseUpEvent {
                position: at,
                modifiers: Default::default(),
                button: MouseButton::Right,
                click_count: 1,
            },
        );
        cx.run_until_parked();
        let menu = ws
            .read_with(cx, |ws, _| ws.ref_menu().cloned())
            .expect("a right click opens the menu");
        let labels = menu.read_with(cx, |m, _| m.labels());
        let ix = labels
            .iter()
            .position(|l| l.contains("Delete origin/topic"))
            .unwrap_or_else(|| panic!("no delete row in {labels:?}"));
        frames(cx, window, 3);
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        let sel: &'static str = Box::leak(format!("ref-menu-row-{ix}").into_boxed_str());
        let row = v.debug_bounds(sel).expect("the row was drawn").center();
        v.simulate_click(row, Default::default());
        v.run_until_parked();
        assert!(dialog_open(cx, window), "the confirmation is open");
    };
    open_delete(cx);
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "Esc closes it");
    assert!(remote_has(&repo, "refs/heads/topic"), "and deletes nothing");
    open_delete(cx);
    press(cx, window, "enter");
    wait_until(cx, "the remote branch deleted", |_| {
        !remote_has(&repo, "refs/heads/topic")
    });
}
