//! Real-gesture tests of the `+N` popup as a drop place: a ref carried over a Log row's `+N` chip opens the
//! popup of the refs the Ref column hides, a drop on one of its rows names that ref exactly (no "which
//! ref?" question), a ref is carried out of the popup onto another place, a popup the drag opened closes
//! once the drag has left it, and the keyboard route (mark, then drop on the popup's selected row).

use crate::commit_ops_common;
use crate::log_audit_common;

use gitpoulpi_desktop::panels::log::POPUP_ROW_BASE;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_i18n::msg::menu_drop;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, MouseButton, Pixels, Point, TestAppContext};
use log_audit_common::*;

/// `initial`, `add a` (`side`), `add b` (`main` checked out, `other` and the tag `v2`): the Log's first row
/// shows `main` and a `+2` chip; its popup lists `other` and `v2`.
fn multi_ref_repo() -> FixtureRepo {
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
    repo.git(&["branch", "other"]);
    repo.git(&["tag", "v2"]);
    repo
}

/// The held left button moved from `from` to `to` in steps, the window drawn after each step.
fn move_held(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>, to: Point<Pixels>) {
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, win);
    }
}

fn press(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_down(at, MouseButton::Left, NO_MODS);
    redraw(cx, win);
}

fn release(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_up(at, MouseButton::Left, NO_MODS);
    redraw(cx, win);
}

fn popup_names(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup_names())
}

fn popup_open(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_some())
}

fn popup_row(win: &mut Win, i: usize) -> Point<Pixels> {
    bounds(win, &format!("log-pill-{}", POPUP_ROW_BASE + i)).center()
}

/// The open ref menu's title.
fn menu_title(cx: &mut TestAppContext, win: &Win) -> Option<Option<String>> {
    let menu = win.ws.read_with(cx, |ws, _| ws.ref_menu().cloned())?;
    Some(menu.read_with(cx, |m, _| m.title().map(str::to_string)))
}

#[gpui_kit::test]
fn a_ref_carried_over_the_plus_chip_opens_the_popup_and_a_drop_on_its_row_is_exact(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    assert!(!popup_open(cx, &win));
    // `side` (row 1) picked up and carried onto the first row's `+2` chip.
    let from = bounds(&mut win, "log-pill-1").center();
    let chip = bounds(&mut win, "log-chip-0").center();
    press(cx, &mut win, from);
    move_held(cx, &mut win, from, chip);
    assert_eq!(
        popup_names(cx, &win),
        ["other", "v2"],
        "the chip opened the popup of the hidden refs while the ref was carried"
    );
    // On to the popup's `other` row, and let go there.
    let other = popup_row(&mut win, 0);
    move_held(cx, &mut win, chip, other);
    assert!(
        popup_open(cx, &win),
        "the popup stays while the pointer is in it"
    );
    release(cx, &mut win, other);
    // The drop menu names `other` at once: no "Drop side on which ref?" step.
    let title = menu_title(cx, &win).expect("the drop menu opened");
    assert_ne!(
        title.as_deref(),
        Some(menu_drop::pick_target("side").as_str())
    );
    assert_eq!(title.as_deref(), Some("side \u{25B8} other"));
}

#[gpui_kit::test]
fn a_popup_the_drag_opened_closes_once_the_drag_leaves_it(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let from = bounds(&mut win, "log-pill-1").center();
    let chip = bounds(&mut win, "log-chip-0").center();
    press(cx, &mut win, from);
    move_held(cx, &mut win, from, chip);
    assert!(popup_open(cx, &win));
    // Away to the Message column of the last row: neither the chip nor the popup.
    let away = message_point(&mut win, 2);
    move_held(cx, &mut win, chip, away);
    assert!(
        !popup_open(cx, &win),
        "the popup closed when the drag left it"
    );
    release(cx, &mut win, away);
}

#[gpui_kit::test]
fn a_ref_is_carried_out_of_the_popup_onto_another_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let chip = bounds(&mut win, "log-chip-0").center();
    click_at(cx, &mut win, chip, NO_MODS);
    redraw(cx, &mut win);
    assert_eq!(popup_names(cx, &win), ["other", "v2"]);
    // `other`, picked up in the popup, dropped on `side` in the Refs sidebar (the list hangs under its row
    // over the Ref column, as the terminal UI's does, so it covers the pills of the rows below).
    let other = popup_row(&mut win, 0);
    let side = crate::gesture_common::refs_row_centre(
        cx,
        win.window,
        &win.ws,
        gitpoulpi_desktop::panels::refs::SectionKind::Local,
        "side",
    );
    press(cx, &mut win, other);
    assert!(popup_open(cx, &win), "a press on a popup row keeps it open");
    move_held(cx, &mut win, other, side);
    release(cx, &mut win, side);
    let title = menu_title(cx, &win).expect("the drop menu opened");
    assert_eq!(title.as_deref(), Some("other \u{25B8} side"));
}

#[gpui_kit::test]
fn the_keyboard_marks_a_ref_and_drops_it_on_the_popup_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    // `side` marked in the Refs pane.
    let found = win.ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| {
            r.select_target(&RefTarget::Local("side".into()), cx)
        })
    });
    assert!(found);
    commit_ops_common::run(cx, win.window, "refs.mark_drop");
    // The first row's popup from the keyboard, `other` selected, then Shift+M lets go of `side` there.
    commit_ops_common::run(cx, win.window, "palette.focus_log");
    let at = message_point(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    press_key(cx, &mut win, "right");
    assert_eq!(popup_names(cx, &win), ["other", "v2"]);
    press_key(cx, &mut win, "shift-M");
    let title = menu_title(cx, &win).expect("the drop menu opened");
    assert_eq!(title.as_deref(), Some("side \u{25B8} other"));
    assert!(
        !popup_open(cx, &win),
        "the drop menu took over from the popup"
    );
    press_key(cx, &mut win, "escape");

    // And the other way: `m` in the popup marks its selected row (`v2`), dropped on `side` in the Refs pane.
    press_key(cx, &mut win, "right");
    press_key(cx, &mut win, "down");
    press_key(cx, &mut win, "m");
    press_key(cx, &mut win, "escape");
    assert!(!popup_open(cx, &win));
    let found = win.ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| {
            r.select_target(&RefTarget::Local("side".into()), cx)
        })
    });
    assert!(found);
    commit_ops_common::run(cx, win.window, "refs.drop_marked");
    let title = menu_title(cx, &win).expect("the drop menu opened");
    assert_eq!(title.as_deref(), Some("v2 \u{25B8} side"));
}
