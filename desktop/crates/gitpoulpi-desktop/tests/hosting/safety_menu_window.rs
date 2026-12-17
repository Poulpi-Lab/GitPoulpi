//! The undo-safety panel's row menu, as the terminal UI's (`safety_panel::input`): `.` opens it on the
//! selected row with the row's actions in the button row's order, Enter runs the highlighted one; a
//! right-click on another row selects it and opens its menu; Esc closes it and the panel stays.

use crate::activity_common;
use crate::refs_ops_common;

use activity_common::*;
use gitpoulpi_desktop::panels::activity::safety_model::Tab;
use gitpoulpi_i18n::msg::undo_safety as m;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, VisualTestContext};
use refs_ops_common::*;

use gitpoulpi_desktop::panels::activity::safety::SafetyView;

fn key(cx: &mut TestAppContext, window: AnyWindowHandle, k: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(gpui_kit::Keystroke::parse(k).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn menu_labels(cx: &mut TestAppContext, view: &Entity<SafetyView>) -> Option<Vec<String>> {
    let menu = view.read_with(cx, |v, _| v.row_menu().cloned())?;
    Some(menu.read_with(cx, |m, _| m.labels()))
}

#[gpui_kit::test]
fn dot_opens_the_reflog_row_menu_and_enter_runs_its_action(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    assert_eq!(menu_labels(cx, &view), None);
    key(cx, window, ".");
    let labels = menu_labels(cx, &view).expect("`.` opens the row menu");
    // The terminal UI's menu of a reflog position: its actions, in the buttons' order.
    assert_eq!(
        &labels[..5],
        &[
            m::BTN_SHOW_IN_LOG.get(),
            m::BTN_CREATE_BRANCH.get(),
            m::BTN_CREATE_TAG.get(),
            m::BTN_APPLY.get(),
            m::BTN_STASH.get(),
        ]
    );
    assert!(labels.contains(&m::MENU_RESTORE_REF.get().to_string()));
    // Esc closes the menu, the panel stays.
    key(cx, window, "escape");
    assert_eq!(menu_labels(cx, &view), None);
    assert!(cx
        .update(|cx| gitpoulpi_desktop::panels::activity::safety::current(cx))
        .is_some());
    // Down to Create branch, Enter: its name form opens.
    key(cx, window, ".");
    key(cx, window, "down");
    key(cx, window, "enter");
    wait_until(cx, "the name form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    assert_eq!(
        menu_labels(cx, &view),
        None,
        "the menu closed with its choice"
    );
}

#[gpui_kit::test]
fn a_right_click_on_a_history_row_selects_it_and_opens_its_menu(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    new_branch(cx, &ws, &repo, "one");
    new_branch(cx, &ws, &repo, "two");
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    draw_frames(cx, window);
    // The second action row (the older branch): the line under the newest one, past any day heading.
    let (first, second) = view.read_with(cx, |v, _| {
        let rows: Vec<usize> = (0..v.history.lines.len())
            .filter(|ix| v.history.row_at(*ix).is_some())
            .collect();
        (rows[0], rows[1])
    });
    assert_eq!(view.read_with(cx, |v, _| v.history.selected), first);
    let id: &'static str = Box::leak(format!("safety-row-{second}").into_boxed_str());
    let row = VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .expect("the row is drawn");
    let at = row.center();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    v.simulate_mouse_down(
        at,
        gpui_kit::MouseButton::Right,
        gpui_kit::Modifiers::default(),
    );
    v.simulate_mouse_up(
        at,
        gpui_kit::MouseButton::Right,
        gpui_kit::Modifiers::default(),
    );
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.history.selected),
        second,
        "the right-click selected the row"
    );
    let labels = menu_labels(cx, &view).expect("the right-click opens the row menu");
    assert_eq!(labels[0], m::BTN_UNDO_TO.get());
    // Not the newest row: no "Restore the ... position" offer, as in the terminal UI.
    assert!(!labels.contains(&m::MENU_OFFER.get().to_string()));
}

/// The panel's tabs are a row of filled buttons (the terminal UI's `button_row`: the lit tab on the accent,
/// the others grey), not plain words; a click on one switches the view.
#[gpui_kit::test]
fn the_tabs_are_filled_buttons_and_a_click_switches(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    let mut v = VisualTestContext::from_window(window, cx);
    for id in [
        "safety-tab-history-filled",
        "safety-tab-reflog-filled",
        "safety-tab-lost-filled",
    ] {
        assert!(v.debug_bounds(id).is_some(), "{id}: a filled button");
    }
    let at = v.debug_bounds("safety-tab-lost-filled").unwrap().center();
    v.simulate_mouse_move(at, None, Default::default());
    v.simulate_mouse_down(at, gpui_kit::MouseButton::Left, Default::default());
    v.simulate_mouse_up(at, gpui_kit::MouseButton::Left, Default::default());
    v.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.tab), Tab::Lost);
}

/// A history entry's label carries a tooltip: its whole text (the label is cut to the list's width) and
/// the lines the detail area shows for it, as the terminal UI's detail lines. The pointer rests on the
/// second entry, not the selected one: the tooltip is its own.
///
/// Falsified: with the label's tooltip removed nothing is shown on hover.
#[gpui_kit::test]
fn a_history_label_shows_its_whole_text_and_details_on_hover(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::panels::log::tips;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    new_branch(cx, &ws, &repo, "one");
    new_branch(cx, &ws, &repo, "two");
    let view = open_safety(cx, window, "global.undo_history", Tab::History);
    draw_frames(cx, window);
    let second = view.read_with(cx, |v, _| {
        (0..v.history.lines.len())
            .filter(|ix| v.history.row_at(*ix).is_some())
            .nth(1)
            .unwrap()
    });
    let texts = history_texts(cx, &view);
    let id: &'static str = Box::leak(format!("safety-label-{second}").into_boxed_str());
    let at = VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .expect("the label is drawn")
        .center();
    tips::forget_last();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    for _ in 0..3 {
        v.executor()
            .advance_clock(std::time::Duration::from_millis(900));
        v.run_until_parked();
    }
    let shown = tips::last_shown().expect("the label shows a tooltip");
    assert_eq!(shown.lines().next(), Some(texts[1].as_str()), "{shown}");
    assert!(
        shown.contains(m::DETAIL_UNDOABLE.get()),
        "the entry's detail lines follow: {shown}"
    );
}
