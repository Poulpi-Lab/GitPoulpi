//! The Ref column's `+N` overflow, expanded: the row's own pill heads the list where it rests (no chip),
//! and the other refs follow under it, every row a pill tall, with no frame around the list and none
//! around its rows. Every row is its ref's whole target, and the pointer can walk from the chip into the
//! list without it closing.

use crate::gesture_common as g;
use crate::log_audit_common;

use gitpoulpi_desktop::panels::log::{PopupOpened, POPUP_ANCHOR, POPUP_ROW_BASE};
use gitpoulpi_i18n::msg::menu_ref;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, Bounds, Pixels, Point, TestAppContext};
use log_audit_common::*;

/// `initial`, then `add a` carrying `test` (checked out) and `desktop`: the Log's first row shows `test` and
/// a `+1` chip, as in the owner's screenshot.
fn two_ref_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let trunk = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "test"]);
    repo.git(&["branch", "desktop"]);
    repo.git(&["branch", "-D", &trunk]);
    repo
}

/// `initial`, `add a` (`side`), `add b` (`main` checked out, `other`, `zeta` and the tag `v2`): the first
/// row shows `main` and a `+3` chip; its list is `other`, `zeta`, `v2`.
fn four_ref_repo() -> FixtureRepo {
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

fn move_to(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
}

fn opened(cx: &mut TestAppContext, win: &Win) -> Option<PopupOpened> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.opened))
}

fn names(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup_names())
}

fn entry_bounds(win: &mut Win, i: usize) -> Bounds<Pixels> {
    bounds(win, &format!("log-pill-{}", POPUP_ROW_BASE + i))
}

/// The ref the Log's pill cursor is on (what a click on a pill selects).
fn picked(cx: &mut TestAppContext, win: &Win) -> Option<String> {
    win.ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        log.pill_cursor()
            .and_then(|(_, i)| log.pills_of_selected().get(i).map(|p| p.full.clone()))
    })
}

fn near(a: Pixels, b: Pixels) -> bool {
    (f32::from(a) - f32::from(b)).abs() <= 1.0
}

/// The chip is not painted (the Ref cell keeps it in place, unseen, under the list).
fn assert_chip_unseen(cx: &mut TestAppContext, win: &mut Win, chip: Bounds<Pixels>, what: &str) {
    let seen = g::fills(cx, win.window).into_iter().any(|f| {
        near(f.bounds.left(), chip.left())
            && near(f.bounds.right(), chip.right())
            && near(f.bounds.top(), chip.top())
            && near(f.bounds.bottom(), chip.bottom())
    });
    assert!(!seen, "{what}");
}

fn assert_same(a: Bounds<Pixels>, b: Bounds<Pixels>, what: &str) {
    assert!(
        near(a.left(), b.left())
            && near(a.top(), b.top())
            && near(a.right(), b.right())
            && near(a.bottom(), b.bottom()),
        "{what}: {a:?} vs {b:?}"
    );
}

#[gpui_kit::test]
fn hovering_the_chip_expands_every_ref_as_a_pill_row_from_the_pill_with_no_frame(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, two_ref_repo(), 2);
    let body = bounds(&mut win, "log-pill-body-0");
    let chip_at = bounds(&mut win, "log-chip-0");
    let chip = chip_at.center();
    move_to(cx, &mut win, chip);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover));
    assert_eq!(names(cx, &win), ["desktop"]);
    // The row's own pill is the first row, where it rests, and the chip is not drawn.
    assert_chip_unseen(cx, &mut win, chip_at, "no +1 chip while expanded");
    let own = bounds(&mut win, &format!("log-pill-{POPUP_ANCHOR}"));
    assert_same(
        bounds(&mut win, "log-band-anchor-0"),
        own,
        "the row's band is its pill's row",
    );
    assert!(
        near(own.left(), body.left())
            && near(own.top(), body.top())
            && near(own.size.height, body.size.height),
        "the row's own pill where it rests: {own:?} vs {body:?}"
    );
    // The list carries on down: a pill tall per ref, under the row's own pill, and nothing around its
    // rows (no frame, no padding).
    let list = bounds(&mut win, "log-ref-popup");
    let first = entry_bounds(&mut win, 0);
    assert!(
        near(first.size.height, body.size.height),
        "a pill tall: {first:?}"
    );
    assert!(
        near(first.left(), own.left()) && first.top() >= own.bottom(),
        "the second ref under the first: {first:?} vs {own:?}"
    );
    assert_same(
        list,
        Bounds::from_corners(own.origin, first.bottom_right()),
        "the list is its rows, nothing around them",
    );
    // The row's own band selects its ref and keeps the list, pinned (where the chip was, its click did).
    let own_at = own.center();
    click_at(cx, &mut win, own_at, NO_MODS);
    assert_eq!(picked(cx, &win).as_deref(), Some("test"));
    assert_eq!(
        opened(cx, &win),
        Some(PopupOpened::Click),
        "pinned, still open"
    );
    // The second ref's whole band is its target: a click near its right edge selects it.
    let at = point(first.right() - gpui_kit::px(3.0), first.center().y);
    click_at(cx, &mut win, at, NO_MODS);
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.selected)),
        Some(0),
        "the click selected desktop"
    );
    assert_eq!(picked(cx, &win).as_deref(), Some("desktop"));
    assert_eq!(opened(cx, &win), Some(PopupOpened::Click), "pinned");
    // Its right click gives that ref's menu.
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    assert!(
        rows.iter()
            .any(|r| r.contains(&menu_ref::rename("desktop"))),
        "the menu of desktop: {rows:?}"
    );
}

#[gpui_kit::test]
fn the_keyboard_expands_the_refs_the_same_way(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, four_ref_repo(), 3);
    let body = bounds(&mut win, "log-pill-body-0");
    let chip = bounds(&mut win, "log-chip-0");
    let at = message_point(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    let away = message_point(&mut win, 2);
    move_to(cx, &mut win, away);
    press_key(cx, &mut win, "right");
    assert_eq!(opened(cx, &win), Some(PopupOpened::Keyboard));
    assert_chip_unseen(cx, &mut win, chip, "no +3 chip while expanded");
    let own = bounds(&mut win, "log-band-anchor-0");
    assert!(
        near(own.left(), body.left()) && near(own.top(), body.top()),
        "the row's own pill where it rests: {own:?} vs {body:?}"
    );
    let mut above = own;
    for i in 0..3 {
        let b = entry_bounds(&mut win, i);
        assert!(
            b.top() >= above.bottom()
                && near(b.left(), body.left())
                && near(b.size.height, body.size.height),
            "ref {i} a pill tall under the one before: {b:?} after {above:?}"
        );
        above = b;
    }
    press_key(cx, &mut win, "down");
    press_key(cx, &mut win, "down");
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.selected)),
        Some(2)
    );
    press_key(cx, &mut win, "up");
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.selected)),
        Some(1)
    );
}

#[gpui_kit::test]
fn the_pointer_walks_from_the_chip_down_into_the_list_and_it_never_closes_on_the_way(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, four_ref_repo(), 3);
    let start = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, start);
    assert_eq!(opened(cx, &win), Some(PopupOpened::Hover));
    // The second ref of the list, at its left end: the walk crosses the row's band and the first ref.
    let target = entry_bounds(&mut win, 1);
    let end = point(target.left() + gpui_kit::px(6.0), target.center().y);
    let (dx, dy) = (f32::from(end.x - start.x), f32::from(end.y - start.y));
    let steps = (dx.abs().max(dy.abs()) / 2.0).ceil().max(1.0) as usize;
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let at = point(
            start.x + gpui_kit::px(dx * t),
            start.y + gpui_kit::px(dy * t),
        );
        move_to(cx, &mut win, at);
        assert_eq!(
            opened(cx, &win),
            Some(PopupOpened::Hover),
            "open at step {k}/{steps} ({at:?})"
        );
        assert_eq!(
            names(cx, &win),
            ["other", "zeta", "v2"],
            "same list at step {k}"
        );
        assert!(on_screen(&mut win, "log-ref-popup"), "drawn at step {k}");
    }
    click_at(cx, &mut win, end, NO_MODS);
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().map(|p| p.selected)),
        Some(1),
        "the click selected zeta"
    );
    assert_eq!(picked(cx, &win).as_deref(), Some("zeta"));
}
