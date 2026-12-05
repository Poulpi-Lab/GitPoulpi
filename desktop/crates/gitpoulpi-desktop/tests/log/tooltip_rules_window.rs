//! The terminal UI's tooltip rules (`tooltip.rs`) with the real pointer: a Log cell's tooltip shows after
//! the pointer rests on it, none shows while a menu is open (the menu owns the pointer, even with the
//! pointer still on the row beside it), the tab bar's "+" says nothing over its own open menu, and the
//! Graph column has no tooltip at all.

use crate::log_audit_common;
use std::time::Duration;

use gpui_kit::{point, px, MouseButton, TestAppContext};
use log_audit_common::*;

/// Rests the pointer at `at` long enough for a tooltip to come.
fn rest(cx: &mut TestAppContext, win: &mut Win, at: gpui_kit::Point<gpui_kit::Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_millis(900));
        redraw(cx, win);
    }
}

fn tooltip_drawn(win: &mut Win) -> bool {
    on_screen(win, "gp-tooltip")
}

#[gpui_kit::test]
fn no_log_tooltip_is_drawn_while_the_commit_menu_is_open(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let cell = bounds(&mut win, "log-message-tip-1");
    let at = point(cell.origin.x + px(20.0), cell.center().y);
    rest(cx, &mut win, at);
    assert!(tooltip_drawn(&mut win), "the message cell's tooltip shows");
    right_click_at(cx, &mut win, at);
    assert!(menu_rows(cx, &win).is_some(), "the menu opened");
    // The pointer moves a little along the row, left of the menu, and rests again.
    let beside = point(at.x - px(8.0), at.y);
    rest(cx, &mut win, beside);
    let menu = bounds(&mut win, "gp-log-menu");
    assert!(!menu.contains(&beside), "the pointer is beside the menu");
    assert!(
        !tooltip_drawn(&mut win),
        "no tooltip while the menu is open"
    );
    press_key(cx, &mut win, "escape");
    assert!(menu_rows(cx, &win).is_none());
    rest(cx, &mut win, at);
    assert!(tooltip_drawn(&mut win), "tooltips come back once it closed");
}

#[gpui_kit::test]
fn the_new_tab_button_says_nothing_over_its_open_menu(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let plus = bounds(&mut win, "tab-new").center();
    rest(cx, &mut win, plus);
    assert!(tooltip_drawn(&mut win), "the + button's tooltip shows");
    win.v.simulate_mouse_down(plus, MouseButton::Left, NO_MODS);
    win.v.simulate_mouse_up(plus, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    assert!(
        win.ws.read_with(cx, |_, cx| {
            gitpoulpi_desktop::app::tabs::shell_of(cx)
                .is_some_and(|s| s.read(cx).tab_menu().is_some())
        }),
        "the + menu opened"
    );
    // The menu hangs from the pointer: the pointer stays where it clicked, and then rests on the `+` just
    // left of the menu's corner.
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_millis(900));
        redraw(cx, &mut win);
    }
    assert!(!tooltip_drawn(&mut win), "no tooltip over the open menu");
    rest(cx, &mut win, point(plus.x - px(2.0), plus.y));
    assert!(!tooltip_drawn(&mut win), "none on the + beside it either");
}

#[gpui_kit::test]
fn the_graph_column_has_no_tooltip(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let graph = bounds(&mut win, "log-graph-1");
    rest(cx, &mut win, graph.center());
    assert!(!tooltip_drawn(&mut win), "the Graph column says nothing");
}

/// A dialog opened by a click leaves the pointer on the button behind it: that button's tooltip does not
/// come over the dialog (the terminal UI draws none while a popup has the keyboard).
#[gpui_kit::test]
fn the_button_that_opened_a_dialog_says_nothing_over_it(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let search = bounds(&mut win, "title-search").center();
    win.v.simulate_mouse_move(search, None, NO_MODS);
    redraw(cx, &mut win);
    win.v
        .simulate_mouse_down(search, MouseButton::Left, NO_MODS);
    win.v.simulate_mouse_up(search, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    assert!(
        win.ws.read_with(cx, |_, cx| {
            gitpoulpi_desktop::panels::workspaces::search::current(cx).is_some()
        }),
        "Global search opened"
    );
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_millis(900));
        redraw(cx, &mut win);
    }
    assert!(!tooltip_drawn(&mut win), "no tooltip over the dialog");
}
