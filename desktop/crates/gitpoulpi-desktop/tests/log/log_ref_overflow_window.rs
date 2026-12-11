//! The Ref column's `+N` overflow as the terminal UI has it (`RefPopupState`): the refs a row hides are a
//! list to pick from, never a tooltip. The pointer on a multi-ref Ref cell opens the list under the row;
//! it stays while the pointer is on the row or in it and closes after; a click on the `+N` chip pins it
//! (Escape or a click elsewhere closes it); Right opens it from the keyboard under the selected row. A
//! click selects an entry, Enter or a double click checks it out, a right click opens its pill menu.

use crate::log_audit_common;

use gitpoulpi_desktop::panels::log::{tips, PopupOpened, POPUP_ROW_BASE};
use gitpoulpi_i18n::msg::menu_ref;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, Bounds, MouseButton, Pixels, Point, TestAppContext};
use log_audit_common::*;
use std::time::Duration;

/// `initial`, `add a` (`side`), `add b` (`main` checked out, `other`, `zeta` and the tag `v2`): the Log's
/// first row shows `main` and a `+3` chip; its list is `other`, `zeta`, `v2`.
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
    repo.git(&["branch", "zeta"]);
    repo.git(&["tag", "v2"]);
    repo
}

const LIST: [&str; 3] = ["other", "zeta", "v2"];

fn move_to(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
}

/// Rests the pointer at `at` long enough for a tooltip to come.
fn rest(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    move_to(cx, win, at);
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_millis(900));
        redraw(cx, win);
    }
}

fn names(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup_names())
}

fn opened(cx: &mut TestAppContext, win: &Win) -> Option<PopupOpened> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.opened))
}

fn entry(win: &mut Win, i: usize) -> Point<Pixels> {
    bounds(win, &format!("log-pill-{}", POPUP_ROW_BASE + i)).center()
}

fn head(win: &Win) -> String {
    win.repo
        .git(&["branch", "--show-current"])
        .trim()
        .to_string()
}

/// The list hangs under its row from the Ref cell's left edge and is at least as wide as the column.
fn assert_hangs_under(list: Bounds<Pixels>, cell: Bounds<Pixels>) {
    let (dx, dy) = (
        f32::from(list.left() - cell.left()).abs(),
        f32::from(list.top() - cell.bottom()).abs(),
    );
    assert!(dx <= 1.0 && dy <= 1.0, "list {list:?} under cell {cell:?}");
    assert!(list.size.width >= cell.size.width - px(1.0), "{list:?}");
}

#[gpui_kit::test]
fn the_pointer_on_a_multi_ref_cell_opens_the_list_of_the_other_refs_not_a_tooltip(
    cx: &mut TestAppContext,
) {
    // The last tooltip shown is process-wide: no other window may show one meanwhile.
    gitpoulpi_desktop::process_lock::exclusive();
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    tips::forget_last();
    let chip = bounds(&mut win, "log-chip-0").center();
    rest(cx, &mut win, chip);
    assert_eq!(names(cx, &win), LIST, "the list of the hidden refs opened");
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover));
    assert!(on_screen(&mut win, "log-ref-popup"));
    let pill = bounds(&mut win, "log-pill-0").center();
    rest(cx, &mut win, pill);
    assert!(
        tips::last_shown().is_none(),
        "no tooltip over the chip or the pill: {:?}",
        tips::last_shown()
    );
    // A row with one ref keeps its tooltip, its name (the list, over that row, closed first).
    let away = message_point(&mut win, 2);
    move_to(cx, &mut win, away);
    assert!(opened(cx, &win).is_none());
    let side = bounds(&mut win, "log-pill-1").center();
    rest(cx, &mut win, side);
    assert_eq!(tips::last_shown().as_deref(), Some("side"));
    assert!(opened(cx, &win).is_none(), "a one-ref row opens no list");
}

#[gpui_kit::test]
fn the_list_hangs_under_its_row_from_the_ref_cell(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let cell = bounds(&mut win, "log-ref-cell-0");
    let chip = bounds(&mut win, "log-chip-0").center();
    click_at(cx, &mut win, chip, NO_MODS);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Click));
    assert_hangs_under(bounds(&mut win, "log-ref-popup"), cell);
}

#[gpui_kit::test]
fn a_hover_list_stays_on_its_row_and_in_itself_and_closes_once_the_pointer_leaves_both(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover));
    // Along its own row: it stays.
    let along = message_point(&mut win, 0);
    move_to(cx, &mut win, along);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover), "on its row");
    // Into the list: it stays.
    let inside = entry(&mut win, 2);
    move_to(cx, &mut win, inside);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover), "in the list");
    // Another row, outside the list: it closes.
    let away = message_point(&mut win, 2);
    move_to(cx, &mut win, away);
    assert!(opened(cx, &win).is_none(), "closed once the pointer left");
}

#[gpui_kit::test]
fn a_click_on_the_chip_pins_the_list_and_escape_or_a_click_elsewhere_closes_it(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let chip = bounds(&mut win, "log-chip-0").center();
    // The pointer comes to the chip first (the list opens), then clicks it: pinned, not closed.
    move_to(cx, &mut win, chip);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover));
    click_at(cx, &mut win, chip, NO_MODS);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Click));
    let away = message_point(&mut win, 2);
    move_to(cx, &mut win, away);
    assert_eq!(
        opened(cx, &win),
        Some(PopupOpened::Click),
        "a pinned list ignores the pointer"
    );
    press_key(cx, &mut win, "escape");
    assert!(opened(cx, &win).is_none(), "Escape closed it");
    click_at(cx, &mut win, chip, NO_MODS);
    assert!(opened(cx, &win).is_some());
    click_at(cx, &mut win, away, NO_MODS);
    assert!(opened(cx, &win).is_none(), "a click elsewhere closed it");
}

#[gpui_kit::test]
fn right_opens_the_list_under_the_selected_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    // The lane colour the row's own pills wear, as the pointer's list takes it.
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    let row_lane = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.lane));
    let at = message_point(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    // The pointer away from the Ref column, so only the keyboard opens it.
    let away = message_point(&mut win, 2);
    move_to(cx, &mut win, away);
    press_key(cx, &mut win, "right");
    assert_eq!(opened(cx, &win), Some(PopupOpened::Keyboard));
    assert_eq!(names(cx, &win), LIST);
    let cell = bounds(&mut win, "log-ref-cell-0");
    assert_hangs_under(bounds(&mut win, "log-ref-popup"), cell);
    // Its pills wear the commit's lane colour, as the chip's do.
    let lane = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.lane));
    assert!(row_lane.is_some());
    assert_eq!(lane, row_lane, "the row's lane colour");
}

/// `initial`, `add a`, then `side work` on a side lane (`side`, `side2`), then `add b` on main (`main`,
/// `main2`): two rows with a `+1` chip on two lanes, so one of them is not in the accent's colour.
fn side_lane_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let trunk = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "side work"]);
    repo.git(&["branch", "side2"]);
    repo.git(&["checkout", "-q", &trunk]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "add b"]);
    repo.git(&["branch", "main2"]);
    repo
}

#[gpui_kit::test]
fn the_keyboards_list_wears_its_rows_lane_colour(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, side_lane_repo(), 4);
    let accent = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().accent);
    // The row whose list the pointer opens in a lane colour other than the accent.
    let mut found = None;
    for row in 0..4 {
        let cell = bounds(&mut win, &format!("log-ref-cell-{row}"));
        let at = gpui_kit::point(cell.right() - px(4.0), cell.center().y);
        move_to(cx, &mut win, at);
        let lane = win
            .ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.lane));
        let away = message_point(&mut win, 3);
        move_to(cx, &mut win, away);
        if let Some(lane) = lane.filter(|l| *l != accent) {
            found = Some((row, lane));
            break;
        }
    }
    let (row, row_lane) =
        found.expect("precondition: a list in a lane colour other than the accent");
    let at = message_point(&mut win, row);
    click_at(cx, &mut win, at, NO_MODS);
    let away = message_point(&mut win, 3);
    move_to(cx, &mut win, away);
    press_key(cx, &mut win, "right");
    assert_eq!(opened(cx, &win), Some(PopupOpened::Keyboard));
    let lane = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.lane));
    assert_eq!(
        lane,
        Some(row_lane),
        "the row's lane colour, not the accent"
    );
}

#[gpui_kit::test]
fn a_click_selects_an_entry_and_enter_checks_it_out(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let chip = bounds(&mut win, "log-chip-0").center();
    click_at(cx, &mut win, chip, NO_MODS);
    let zeta = entry(&mut win, 1);
    click_at(cx, &mut win, zeta, NO_MODS);
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.selected)),
        Some(1),
        "the click selected zeta"
    );
    press_key(cx, &mut win, "enter");
    crate::commit_ops_common::wait_until(cx, "zeta checked out", |_| head(&win) == "zeta");
    // The Ref column's picked pill stays zeta once the checkout has put it first (the index alone named
    // another ref after the reorder).
    crate::commit_ops_common::wait_until(cx, "the pills reordered", |cx| {
        win.ws.read_with(cx, |ws, cx| {
            let log = ws.log.read(cx);
            log.pills_of_selected()
                .first()
                .is_some_and(|p| p.full == "zeta")
        })
    });
    let shown = win.ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        log.pill_cursor()
            .and_then(|(_, i)| log.pills_of_selected().get(i).map(|p| p.full.clone()))
    });
    assert_eq!(shown.as_deref(), Some("zeta"), "the picked pill is zeta");
}

#[gpui_kit::test]
fn a_double_click_on_an_entry_checks_it_out(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    let zeta = entry(&mut win, 1);
    move_to(cx, &mut win, zeta);
    // A real double click: the second press and release carry a click count of two.
    for count in [1, 2] {
        win.v.simulate_event(gpui_kit::MouseDownEvent {
            position: zeta,
            modifiers: NO_MODS,
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        win.v.simulate_event(gpui_kit::MouseUpEvent {
            position: zeta,
            modifiers: NO_MODS,
            button: MouseButton::Left,
            click_count: count,
        });
    }
    redraw(cx, &mut win);
    crate::commit_ops_common::wait_until(cx, "zeta checked out", |_| head(&win) == "zeta");
}

#[gpui_kit::test]
fn a_right_click_on_an_entry_opens_that_refs_menu(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    let zeta = entry(&mut win, 1);
    move_to(cx, &mut win, zeta);
    right_click_at(cx, &mut win, zeta);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    assert!(
        rows.iter().any(|r| r.contains(&menu_ref::rename("zeta"))),
        "the menu of zeta: {rows:?}"
    );
    assert!(
        opened(cx, &win).is_none(),
        "the list gives way to the menu (the terminal UI's rule)"
    );
}
