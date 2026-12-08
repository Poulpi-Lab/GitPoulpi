//! Gaps a side by side capture against the terminal UI found in the shell: where the palette's show/hide
//! checklist of the Refs sections hangs, where the keyboard stays after a right click on a Refs row, and
//! `Alt+W` with no workspace. Every test goes through the window: keys, the palette and real clicks.

use crate::gesture_common::{bounds, refs_row_centre, right_click_at};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::panels::refs::SectionKind;
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext};

/// The palette's "Left pane: Show/Hide Sections..." opens the checklist under the pane's top left corner,
/// as the terminal UI does (`refs_area.x + 2, refs_area.y + 1`), not at the selected row.
#[gpui_kit::test]
fn the_palettes_sections_checklist_hangs_from_the_top_of_the_refs_pane(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // A row well down the pane is selected: the old place was under it.
    select(cx, &ws, local("topic"));
    let tag = refs_row_centre(cx, window, &ws, SectionKind::Tags, "v1");
    press(cx, window, "ctrl-p");
    cx.simulate_input(window, "Show/Hide Sections");
    cx.run_until_parked();
    press(cx, window, "enter");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the checklist is open");
    let at = menu.read_with(cx, |m, _| m.position);
    let header = bounds(cx, window, "refs-header");
    assert!(
        at.y <= header.bottom() + gpui_kit::px(16.0) && at.y >= header.top(),
        "under the pane's title: {at:?} {header:?}"
    );
    assert!(
        at.x <= header.left() + gpui_kit::px(24.0),
        "at the pane's left: {at:?} {header:?}"
    );
    assert!(at.y < tag.y, "not down at the rows: {at:?} {tag:?}");
}

/// A right click on a branch row opens its menu without taking the keyboard to the Refs pane (the terminal
/// UI keeps its focus for a ref, stash, submodule or worktree row): after Esc, Shift+F10 opens the menu of
/// the pane that had the keyboard (the Log's WIP row), not the branch's again.
#[gpui_kit::test]
fn a_right_click_on_a_branch_row_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    cx.update_window(window, |_, w, cx| {
        let handle = ws.read(cx).log.read(cx).focus_handle(cx);
        handle.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let row = refs_row_centre(cx, window, &ws, SectionKind::Local, "topic");
    right_click_at(cx, window, row);
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some()),
        "the branch's menu opened"
    );
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    let (refs_focused, log_focused) = cx
        .update_window(window, |_, w, cx| {
            let ws = ws.read(cx);
            (
                ws.refs.read(cx).focus_handle(cx).contains_focused(w, cx),
                ws.log.read(cx).focus_handle(cx).contains_focused(w, cx),
            )
        })
        .unwrap();
    assert!(!refs_focused, "the Refs pane did not take the keyboard");
    assert!(log_focused, "the Log keeps it");
    press(cx, window, "shift-f10");
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_none()),
        "Shift+F10 does not reopen the branch's menu"
    );
}
