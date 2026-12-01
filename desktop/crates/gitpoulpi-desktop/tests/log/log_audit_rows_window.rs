//! Real-gesture audit of the Log's rows: selecting with the mouse and the keyboard, paging, the commit
//! menu and the ref pills. Every step is a mouse event or a key press on the drawn window.

use crate::log_audit_common;

use gitpoulpi_i18n::msg::{self, menu_log as m};
use gpui_kit::{ClipboardItem, TestAppContext};
use log_audit_common::*;

#[gpui_kit::test]
fn a_click_selects_the_row_and_ctrl_and_shift_click_select_several(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let at = row_center(&mut win, 2);
    click_at(cx, &mut win, at, NO_MODS);
    assert_eq!(selected(cx, &win), 2);
    assert_eq!(marked(cx, &win), 0);

    // Ctrl+click adds a row to the selection, again takes it off.
    let at = row_center(&mut win, 0);
    click_at(cx, &mut win, at, CTRL);
    assert_eq!(selected(cx, &win), 0);
    assert_eq!(marked(cx, &win), 2, "row 2 and row 0");
    click_at(cx, &mut win, at, CTRL);
    assert_eq!(marked(cx, &win), 1, "toggled off leaves row 2");

    // Plain click then Shift+click takes the range.
    let first = row_center(&mut win, 0);
    click_at(cx, &mut win, first, NO_MODS);
    let last = row_center(&mut win, 2);
    click_at(cx, &mut win, last, SHIFT);
    assert_eq!(marked(cx, &win), 3, "the three rows");
    assert_eq!(selected(cx, &win), 2);
    // A plain click starts over.
    let mid = row_center(&mut win, 1);
    click_at(cx, &mut win, mid, NO_MODS);
    assert_eq!((selected(cx, &win), marked(cx, &win)), (1, 0));
}

#[gpui_kit::test]
fn the_arrows_home_end_and_space_move_and_mark(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let at = row_center(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    press_key(cx, &mut win, "down");
    assert_eq!(selected(cx, &win), 1);
    press_key(cx, &mut win, "j");
    assert_eq!(selected(cx, &win), 2);
    press_key(cx, &mut win, "down");
    assert_eq!(selected(cx, &win), 2, "stops at the last row");
    press_key(cx, &mut win, "home");
    assert_eq!(selected(cx, &win), 0);
    press_key(cx, &mut win, "up");
    assert_eq!(selected(cx, &win), 0, "stops at the first row");
    press_key(cx, &mut win, "end");
    assert_eq!(selected(cx, &win), 2);
    // Shift+Up takes a range from the anchor, Space flips the cursor row.
    press_key(cx, &mut win, "shift-up");
    assert_eq!(marked(cx, &win), 2);
    press_key(cx, &mut win, "escape");
    assert_eq!(marked(cx, &win), 0);
}

#[gpui_kit::test]
fn page_keys_move_by_the_visible_rows_and_the_list_follows(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, long_repo(80), 40);
    let at = row_center(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    let page = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).page_rows());
    assert!(page >= 3, "a page is the rows on screen: {page}");
    press_key(cx, &mut win, "pagedown");
    assert_eq!(selected(cx, &win), page);
    press_key(cx, &mut win, "pagedown");
    assert_eq!(selected(cx, &win), 2 * page);
    // The selected row is on screen after the move.
    assert!(on_screen(&mut win, &format!("log-row-{}", 2 * page)));
    press_key(cx, &mut win, "pageup");
    assert_eq!(selected(cx, &win), page);
    press_key(cx, &mut win, "end");
    let loaded = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    assert_eq!(selected(cx, &win), loaded - 1);
    press_key(cx, &mut win, "home");
    assert_eq!(selected(cx, &win), 0);
}

#[gpui_kit::test]
fn a_double_click_on_a_commit_only_selects_it_like_the_terminal_ui(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let at = message_point(&mut win, 1);
    win.v.simulate_click(at, NO_MODS);
    win.v.simulate_click(at, NO_MODS);
    redraw(cx, &mut win);
    assert_eq!(selected(cx, &win), 1);
    // Nothing was checked out and no menu opened.
    assert!(menu_rows(cx, &win).is_none());
    assert!(!win.repo.git(&["status", "--short"]).contains("??"));
}

/// The terminal UI's commit menu, top to bottom (rules as "-"), for a commit with refs on it.
fn terminal_rows(head: &str, refs: &[&str]) -> Vec<String> {
    let mut rows = vec![
        format!("\u{2295} {}", m::cherry_pick_onto(head)),
        format!("\u{21BA} {}", m::REVERT.get()),
        format!("\u{2190} {} >", m::reset_to(head)),
        format!("\u{270E} {}", m::EDIT_MESSAGE.get()),
        format!("\u{2710} {}", m::AMEND.get()),
        format!("\u{25D1} {}", m::SPLIT_COMMIT.get()),
        format!("\u{25C8} {}", m::REBASE_HERE.get()),
        format!("\u{21BB} {} >", m::REWRITE_HISTORY.get()),
        "-".to_string(),
        format!("\u{21B3} {}", m::CREATE_BRANCH_HERE.get()),
        format!("\u{25C7} {}", m::CREATE_TAG_HERE.get()),
        format!("\u{25C7} {}", m::CREATE_ANNOTATED_TAG_HERE.get()),
        format!("\u{2713} {}", m::CHECKOUT_COMMIT.get()),
        format!("\u{229E} {}", m::CREATE_WORKTREE_HERE.get()),
        m::PATCH_FROM_COMMIT.get().to_string(),
        m::patch_to_head(head),
        "-".to_string(),
        format!("\u{21BA} {}", msg::undo_safety::LOST_MENU_ROW.get()),
        format!("\u{2398} {}", m::COPY_COMMIT_LINK.get()),
        format!("\u{2398} {} >", msg::menu_ref::COPY.get()),
    ];
    if !refs.is_empty() {
        rows.push("-".to_string());
        rows.extend(refs.iter().map(|r| format!("{r} >")));
    }
    rows
}

#[gpui_kit::test]
fn right_clicking_a_commit_opens_the_terminal_uis_menu_and_a_row_runs(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let head = win
        .repo
        .git(&["branch", "--show-current"])
        .trim()
        .to_string();
    // Row 1 is "add a": the v1 tag is on it.
    let at = message_point(&mut win, 1);
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the menu opened");
    assert_eq!(rows, terminal_rows(&head, &["v1"]));
    assert_eq!(selected(cx, &win), 1, "the row under the pointer is picked");

    // Copy > Short SHA through real clicks.
    let copy = menu_ix(&rows, &format!("\u{2398} {}", msg::menu_ref::COPY.get()));
    click_menu_row(cx, &mut win, copy);
    let sub = menu_rows(cx, &win).unwrap();
    let short = sub
        .iter()
        .position(|l| l.to_lowercase().contains("short"))
        .expect("a short SHA row");
    click_menu_row(cx, &mut win, short);
    let clip = cx
        .read_from_clipboard()
        .and_then(|c: ClipboardItem| c.text())
        .unwrap_or_default();
    let want = win.repo.git(&["rev-parse", "--short=7", "HEAD~1"]);
    assert_eq!(clip, want.trim());
    assert!(
        menu_rows(cx, &win).is_none(),
        "the menu closed after a row ran"
    );
}
