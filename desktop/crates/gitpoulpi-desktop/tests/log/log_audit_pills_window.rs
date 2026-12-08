//! Real-gesture audit of the Log's ref pills, the WIP and stash rows, and the hover tooltips.

use crate::commit_ops_common;
use crate::log_audit_common;

use std::time::Duration;

use gitpoulpi_desktop::panels::log::tips;
use gitpoulpi_i18n::msg::{menu_drop, menu_log as m};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, MouseButton, TestAppContext};
use log_audit_common::*;

/// main at "add b", `side` on "add a" (its own row).
fn branches_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo
}

/// A real drag: press, move in steps, release.
fn drag(
    cx: &mut TestAppContext,
    win: &mut Win,
    from: gpui_kit::Point<gpui_kit::Pixels>,
    to: gpui_kit::Point<gpui_kit::Pixels>,
) {
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, win);
    }
    win.v.simulate_mouse_up(to, MouseButton::Left, NO_MODS);
    redraw(cx, win);
}

#[gpui_kit::test]
fn dragging_a_pill_onto_another_opens_the_drop_menu_and_a_row_runs(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, branches_repo(), 3);
    let head = win
        .repo
        .git(&["branch", "--show-current"])
        .trim()
        .to_string();
    // `side` is the pill of "add a" (commit 1), the checked-out branch the pill of "add b" (commit 0).
    let from = bounds(&mut win, "log-pill-1").center();
    let to = bounds(&mut win, "log-pill-0").center();
    drag(cx, &mut win, from, to);
    let menu = win
        .ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu opened");
    let labels = menu.read_with(cx, |m, _| m.labels());
    // `side` is behind the checked-out branch: the rows that move `side` lead, those that would move the
    // checked-out branch follow below a rule.
    assert_eq!(labels.len(), 7, "{labels:?}");
    assert!(
        labels[0].contains(&gitpoulpi_i18n::msg::menu_ref::fast_forward("side", &head)),
        "{labels:?}"
    );
    assert!(
        labels[1].contains(&format!("Merge {head} into side")),
        "{labels:?}"
    );
    assert!(labels[2].contains("Rebase"), "{labels:?}");
    assert!(labels[3].contains("Interactive rebase"), "{labels:?}");
    assert!(
        labels[5].contains(&menu_drop::merge_into("side", &head)),
        "{labels:?}"
    );
    assert!(labels[6].contains("Fast-forward"), "{labels:?}");
}

#[gpui_kit::test]
fn dropping_a_pill_on_itself_or_on_nothing_opens_no_menu(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, branches_repo(), 3);
    let from = bounds(&mut win, "log-pill-1").center();
    // On itself.
    drag(cx, &mut win, from, from + point(px(2.0), px(0.0)));
    assert!(win.ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    // On a plain row cell.
    let on_row = message_point(&mut win, 2);
    drag(cx, &mut win, from, on_row);
    assert!(win.ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
}

/// A real double click: the second press and release carry a click count of two.
fn double_click(cx: &mut TestAppContext, win: &mut Win, at: gpui_kit::Point<gpui_kit::Pixels>) {
    use gpui_kit::{MouseDownEvent, MouseUpEvent};
    for count in [1, 2] {
        win.v.simulate_event(MouseDownEvent {
            position: at,
            modifiers: NO_MODS,
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        win.v.simulate_event(MouseUpEvent {
            position: at,
            modifiers: NO_MODS,
            button: MouseButton::Left,
            click_count: count,
        });
    }
    redraw(cx, win);
}

#[gpui_kit::test]
fn a_double_click_on_a_pill_checks_the_branch_out_and_a_right_click_opens_its_menu(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, branches_repo(), 3);
    let at = bounds(&mut win, "log-pill-1").center();
    double_click(cx, &mut win, at);
    commit_ops_common::wait_until(cx, "the checkout", |cx| {
        let _ = cx;
        win.repo.git(&["branch", "--show-current"]).trim() == "side"
    });
    redraw(cx, &mut win);
    // Right click: the ref menu opens at once, on that ref.
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    assert!(rows.iter().any(|r| r.contains("Rename")), "{rows:?}");
}

#[gpui_kit::test]
fn a_right_clicked_pill_keeps_the_selection_and_its_rows_act_on_the_pills_commit(
    cx: &mut TestAppContext,
) {
    // The terminal UI's `mouse_right.rs`: the pill's menu carries its commit; nothing selects it.
    let mut win = open_drawn(cx, branches_repo(), 3);
    let at = message_point(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    let before = selected(cx, &win);
    assert_eq!(before, 0);
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    assert_eq!(
        selected(cx, &win),
        before,
        "the right click selected nothing"
    );
    // A commit row of the menu acts on the pill's commit (`side`), not on the selection.
    let copy = menu_ix(&rows, gitpoulpi_i18n::msg::menu_pill::COPY_COMMIT_SHA.get());
    click_menu_row(cx, &mut win, copy);
    redraw(cx, &mut win);
    let side = win.repo.git(&["rev-parse", "side"]).trim().to_string();
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some(side.as_str()), "the pill's commit");
    assert_eq!(
        selected(cx, &win),
        before,
        "running the row kept the selection"
    );
}

fn inline_text(cx: &mut TestAppContext, win: &Win) -> Option<String> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_name_text(cx))
}

fn rename_from_the_pill(cx: &mut TestAppContext, win: &mut Win) {
    let at = bounds(win, "log-pill-1").center();
    right_click_at(cx, win, at);
    let rows = menu_rows(cx, win).expect("the pill menu opened");
    let label = gitpoulpi_i18n::msg::menu_ref::rename("side");
    let rename = rows
        .iter()
        .position(|r| r.contains(&label))
        .unwrap_or_else(|| panic!("no {label:?} in {rows:?}"));
    click_menu_row(cx, win, rename);
    redraw(cx, win);
}

#[gpui_kit::test]
fn renaming_from_a_pill_types_the_new_name_on_the_pill_itself(cx: &mut TestAppContext) {
    // The terminal UI's `RenameSpot::Pill`: the box opens over the branch's pill with its name typed.
    let mut win = open_drawn(cx, branches_repo(), 3);
    rename_from_the_pill(cx, &mut win);
    assert_eq!(
        inline_text(cx, &win).as_deref(),
        Some("side"),
        "on the pill"
    );
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_none(),
        "no name box"
    );
    // The same name closes it and changes nothing.
    press_key(cx, &mut win, "enter");
    assert_eq!(inline_text(cx, &win), None);
    // A taken name stays in the box with its reason.
    rename_from_the_pill(cx, &mut win);
    press_key(cx, &mut win, "ctrl-a");
    win.v.simulate_input("main");
    press_key(cx, &mut win, "enter");
    assert!(inline_text(cx, &win).is_some(), "refused, still open");
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_name_error().is_some()));
    press_key(cx, &mut win, "escape");
    assert_eq!(inline_text(cx, &win), None);
    // A new name renames the branch.
    rename_from_the_pill(cx, &mut win);
    win.v.simulate_input("-2");
    press_key(cx, &mut win, "enter");
    commit_ops_common::wait_until(cx, "the rename", |_| {
        win.repo
            .try_git(&["rev-parse", "--verify", "refs/heads/side-2"])
            .is_some()
    });
    assert!(win
        .repo
        .try_git(&["rev-parse", "--verify", "refs/heads/side"])
        .is_none());
}

#[gpui_kit::test]
fn right_clicking_the_wip_row_opens_the_whole_tree_menu(cx: &mut TestAppContext) {
    let repo = branches_repo();
    std::fs::write(repo.root().join("new.txt"), "x\n").unwrap();
    let mut win = open_drawn(cx, repo, 4);
    assert!(win.ws.read_with(cx, |ws, cx| ws.log.read(cx).has_wip_row()));
    let at = message_point(&mut win, 0);
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the WIP menu opened");
    assert_eq!(
        rows,
        [
            m::WIP_PATCH.get().to_string(),
            m::APPLY_PATCH.get().to_string(),
            "-".to_string(),
            m::STASH_ALL.get().to_string(),
            m::STAGE_ALL.get().to_string(),
            m::DISCARD_ALL.get().to_string(),
        ]
    );
    // Stage all, through a click on its row.
    let stage = menu_ix(&rows, m::STAGE_ALL.get());
    click_menu_row(cx, &mut win, stage);
    commit_ops_common::wait_until(cx, "the file to be staged", |_| {
        win.repo.git(&["status", "--short"]).starts_with("A")
    });
}

#[gpui_kit::test]
fn right_clicking_a_stash_row_opens_the_stashs_own_menu(cx: &mut TestAppContext) {
    let repo = branches_repo();
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    repo.git(&["stash", "push", "-q", "-m", "parked"]);
    let mut win = open_drawn(cx, repo, 4);
    let row = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).stash_row())
        .expect("a stash row");
    let at = message_point(&mut win, row);
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the stash menu opened");
    assert!(rows.iter().any(|r| r.contains("Pop")), "{rows:?}");
    assert!(rows.iter().any(|r| r.contains("Apply")), "{rows:?}");
    assert!(rows.iter().any(|r| r.contains("Drop")), "{rows:?}");
    assert!(
        !rows.iter().any(|r| r.contains("Reveal")),
        "the Log is already there: {rows:?}"
    );
}

/// Rests the pointer on `at` long enough for a tooltip.
fn hover(cx: &mut TestAppContext, win: &mut Win, at: gpui_kit::Point<gpui_kit::Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
    cx.executor().advance_clock(Duration::from_millis(900));
    redraw(cx, win);
    cx.executor().advance_clock(Duration::from_millis(900));
    redraw(cx, win);
}

#[gpui_kit::test]
fn resting_on_a_cell_shows_the_terminal_uis_tooltip(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, branches_repo(), 3);
    for (selector, expect) in [
        ("log-message-tip-0", "add b"),
        ("log-author-tip-0", "<testkit@gitpoulpi.local>"),
        ("log-sha-tip-0", ""),
        ("log-date-tip-0", ""),
        ("log-pill-0", "main"),
    ] {
        tips::forget_last();
        let at = bounds(&mut win, selector).center();
        hover(cx, &mut win, at);
        let shown = tips::last_shown().unwrap_or_else(|| panic!("no tooltip on {selector}"));
        assert!(shown.contains(expect), "{selector}: {shown:?}");
    }
    // The SHA tooltip is the full hash, not the seven characters of the cell.
    tips::forget_last();
    let at = bounds(&mut win, "log-sha-tip-0").center();
    hover(cx, &mut win, at);
    let full = win.repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(tips::last_shown().as_deref(), Some(full.trim()));
}

/// A name too long for the Ref column shows its end with the caret after it, as the terminal UI's prompt
/// (`…er-are-missing`), not its start.
#[gpui_kit::test]
fn a_long_name_in_the_inline_box_shows_its_end(cx: &mut TestAppContext) {
    let long = "side-with-a-name-far-too-long-for-the-ref-column-of-the-log";
    let repo = branches_repo();
    repo.git(&["branch", "-m", "side", long]);
    let mut win = open_drawn(cx, repo, 3);
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    let label = gitpoulpi_i18n::msg::menu_ref::rename(long);
    let rename = rows
        .iter()
        .position(|r| r.contains(&label))
        .unwrap_or_else(|| panic!("no {label:?} in {rows:?}"));
    click_menu_row(cx, &mut win, rename);
    redraw(cx, &mut win);
    redraw(cx, &mut win);
    assert_eq!(inline_text(cx, &win).as_deref(), Some(long));
    let scrolled = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_name_scrolled(cx))
        .expect("the box is open");
    assert!(scrolled > 0.0, "the end of the name shows: {scrolled}");
}
