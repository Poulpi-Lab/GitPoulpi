//! The ghost pill (`ui.graph_ghost_ref`) by the terminal UI's rules (`event_loop/draw/log.rs`,
//! `log_pills::ghost_pill_spans`, shared as `gitpoulpi_app::graph::ghost_ref::{ghost_shows, ghost_fill}`):
//! a commit with no ref of its own shows the ref it is deduced to belong to only while the pointer is on
//! its row or a reveal flashes it, never for the selection alone and never while an inline name box is
//! open; it is filled with the lane's pill colour faded a second time toward the background, opaque; it
//! takes no click of its own (a click selects the commit, a right click opens the commit's menu).

use crate::log_audit_common;

use gitpoulpi_desktop::panels::log::inline_name::NameKind;
use gitpoulpi_desktop::theme::{rgb_of, Skin};
use gpui_kit::{AppContext as _, Pixels, Point, TestAppContext};
use log_audit_common::*;

// The fixture (`small_repo`): rows 0 "add b" (main, side), 1 "add a" (v1), 2 the initial commit (no ref).
const GHOST: &str = "log-ghost-2";

fn move_to(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v
        .simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    redraw(cx, win);
}

fn oid_of_row(cx: &mut TestAppContext, win: &mut Win, ix: usize) -> gitpoulpi_core::domain::Oid {
    let at = message_point(win, ix);
    click_at(cx, win, at, NO_MODS);
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).selected_commit())
        .expect("a commit row")
}

#[gpui_kit::test]
fn the_ghost_shows_only_while_the_pointer_is_on_its_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    assert!(!on_screen(&mut win, GHOST), "no ghost before the hover");
    let on_row = message_point(&mut win, 2);
    move_to(cx, &mut win, on_row);
    assert!(on_screen(&mut win, GHOST), "the ghost on the hovered row");
    assert!(
        !on_screen(&mut win, "log-ghost-0"),
        "a commit with its own pill has none"
    );
    let away = message_point(&mut win, 0);
    move_to(cx, &mut win, away);
    assert!(!on_screen(&mut win, GHOST), "gone once the pointer left");
}

#[gpui_kit::test]
fn the_selection_alone_does_not_show_the_ghost(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let on_row = message_point(&mut win, 2);
    click_at(cx, &mut win, on_row, NO_MODS);
    assert_eq!(selected(cx, &win), 2);
    let away = message_point(&mut win, 0);
    move_to(cx, &mut win, away);
    assert!(
        !on_screen(&mut win, GHOST),
        "selected, not hovered: no ghost"
    );
}

#[gpui_kit::test]
fn a_reveal_flash_shows_the_ghost_as_a_hover_does(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let oid = oid_of_row(cx, &mut win, 2);
    let away = message_point(&mut win, 0);
    click_at(cx, &mut win, away, NO_MODS);
    win.ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.reveal_oid(oid, cx))
    });
    redraw(cx, &mut win);
    assert!(
        on_screen(&mut win, "log-flash-2"),
        "precondition: the row flashes"
    );
    assert!(
        on_screen(&mut win, GHOST),
        "the flashing row shows its ghost"
    );
}

#[gpui_kit::test]
fn no_ghost_while_an_inline_name_box_is_open(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let head = oid_of_row(cx, &mut win, 0);
    let ws = win.ws.clone();
    cx.update_window(win.window, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.log.update(cx, |l, cx| {
                assert!(l.begin_inline_name(NameKind::Branch, head, true, None, window, cx))
            })
        })
    })
    .unwrap();
    redraw(cx, &mut win);
    assert!(on_screen(&mut win, "log-inline-name"), "precondition");
    let on_row = message_point(&mut win, 2);
    move_to(cx, &mut win, on_row);
    assert!(
        !on_screen(&mut win, GHOST),
        "an inline name box hides every ghost"
    );
}

#[gpui_kit::test]
fn the_ghost_is_the_lane_pill_colour_faded_toward_the_background_and_opaque(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let on_row = message_point(&mut win, 2);
    move_to(cx, &mut win, on_row);
    assert!(on_screen(&mut win, GHOST));
    let fill = gitpoulpi_desktop::weight::drawn_color(GHOST).expect("the ghost's fill is noted");
    assert_eq!(fill.a, 1.0, "opaque: the row's hover does not show through");
    let skin = cx.update(|cx| cx.global::<Skin>().clone());
    // The shared rule: the lane's pill colour, 35 parts, and the background, 65.
    let matches = skin.lanes.iter().any(|lane| {
        rgb_of(fill)
            == gitpoulpi_app::graph::ghost_ref::ghost_fill(rgb_of(skin.pill_bg(*lane)), skin.rgb_bg)
    });
    assert!(matches, "{fill:?} is a lane's ghost fill");
}

#[gpui_kit::test]
fn a_click_on_the_ghost_selects_its_commit_and_a_right_click_opens_the_commit_menu(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let on_row = message_point(&mut win, 2);
    move_to(cx, &mut win, on_row);
    let ghost = bounds(&mut win, GHOST).center();
    move_to(cx, &mut win, ghost);
    click_at(cx, &mut win, ghost, NO_MODS);
    assert_eq!(selected(cx, &win), 2, "the click is the row's");
    assert!(
        !on_screen(&mut win, "log-inline-name"),
        "a click on the ghost creates nothing"
    );
    right_click_at(cx, &mut win, ghost);
    let rows = menu_rows(cx, &win).expect("the commit menu opened");
    assert!(
        rows.iter()
            .any(|r| r == gitpoulpi_i18n::msg::menu_log::CREATE_BRANCH_HERE.get()),
        "{rows:?}"
    );
    assert!(
        !rows
            .iter()
            .any(|r| r.contains(&gitpoulpi_i18n::msg::menu_ref::rename("main"))),
        "not a ref menu: {rows:?}"
    );
}
