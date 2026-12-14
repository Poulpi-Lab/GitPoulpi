//! The commit menu's submenus cascade (owner request 74, `menu::cascade`), with real gestures: the pointer
//! resting on Reset opens its submenu beside the menu, a diagonal move toward it across the rows under Reset
//! keeps it open, a click outside closes both, the keyboard opens and leaves it. The ref and tab menus' twin
//! is `shell/cascade_menu_window.rs`.

use std::time::Duration;

use crate::commit_ops_common::*;
use crate::gesture_common::{bounds, centre, click_at, drawn, hover_at, right_click_at, settle};
use gitpoulpi_desktop::panels::log::menu_items::Kind;
use gpui_kit::{px, AnyWindowHandle, Entity, Modifiers, Point, TestAppContext};

fn wait(cx: &mut TestAppContext, window: AnyWindowHandle, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    settle(cx, window);
}

type Menu = Entity<gitpoulpi_desktop::panels::log::menu::CommitMenu>;

fn menu(cx: &mut TestAppContext, ws: &Entity<gitpoulpi_desktop::app::Workspace>) -> Option<Menu> {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).menu().cloned())
}

/// The menu of the commit under HEAD, opened by a right click on its Log row, and its first submenu row
/// with a row under it.
fn opened(
    cx: &mut TestAppContext,
) -> (
    gitpoulpi_testkit::FixtureRepo,
    AnyWindowHandle,
    Entity<gitpoulpi_desktop::app::Workspace>,
    Menu,
    usize,
) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 3);
    let at = centre(cx, window, "log-row-1");
    right_click_at(cx, window, at);
    settle(cx, window);
    let m = menu(cx, &ws).expect("the right click opened the commit menu");
    let sub = m
        .read_with(cx, |m, _| {
            let rows = m.items_at(0);
            (0..rows.len().saturating_sub(2)).find(|&i| {
                matches!(rows[i].kind, Kind::Sub(_))
                    && matches!(rows[i + 1].kind, Kind::Run(_))
                    && matches!(rows[i + 2].kind, Kind::Run(_))
            })
        })
        .expect("a submenu with rows under it (Reset)");
    (repo, window, ws, m, sub)
}

#[gpui_kit::test]
fn a_diagonal_move_toward_the_submenu_across_other_rows_keeps_it_open(cx: &mut TestAppContext) {
    let (_repo, window, _ws, m, ix) = opened(cx);
    let row = bounds(cx, window, &format!("log-menu-row-{ix}"));
    hover_at(cx, window, row.center());
    assert!(
        !drawn(cx, window, "gp-log-menu-sub-1"),
        "not before the rest"
    );
    wait(cx, window, 300);
    assert!(drawn(cx, window, "gp-log-menu-sub-1"), "the rest opened it");
    let (parent, sub) = (
        bounds(cx, window, "gp-log-menu"),
        bounds(cx, window, "gp-log-menu-sub-1"),
    );
    assert!(
        sub.left() >= parent.right() - px(2.0),
        "{sub:?} / {parent:?}"
    );
    // Toward the submenu's third row, down and to the right: the pointer crosses the next rows of the menu.
    let below = bounds(cx, window, &format!("log-menu-row-{}", ix + 1));
    let to = bounds(cx, window, "log-menu-row-1-2").center();
    let from = row.center();
    let mut crossed = false;
    for step in 1..=12 {
        let t = step as f32 / 12.0;
        let at = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        hover_at(cx, window, at);
        crossed |= below.contains(&at);
        settle(cx, window);
        assert!(
            drawn(cx, window, "gp-log-menu-sub-1"),
            "step {step} at {at:?}: the submenu stays"
        );
        assert_eq!(m.read_with(cx, |m, _| m.selected_at(0)), Some(ix));
    }
    assert!(crossed, "the move crossed the row under the submenu's");
    wait(cx, window, 400);
    assert!(drawn(cx, window, "gp-log-menu-sub-1"), "still open in it");
    assert_eq!(m.read_with(cx, |m, _| m.depth()), 1);
    // Resting on another row of the menu switches: the submenu closes.
    hover_at(cx, window, below.center() + Point::new(px(1.0), px(0.0)));
    wait(cx, window, 300);
    assert!(
        !drawn(cx, window, "gp-log-menu-sub-1"),
        "resting elsewhere closed it"
    );
}

#[gpui_kit::test]
fn the_commit_menus_submenu_closes_on_a_click_outside_and_follows_the_keyboard(
    cx: &mut TestAppContext,
) {
    let (_repo, window, ws, m, ix) = opened(cx);
    let row = bounds(cx, window, &format!("log-menu-row-{ix}"));
    click_at(cx, window, row.center(), Modifiers::default());
    settle(cx, window);
    assert!(
        drawn(cx, window, "gp-log-menu-sub-1"),
        "a click opens it at once"
    );
    let (parent, sub) = (
        bounds(cx, window, "gp-log-menu"),
        bounds(cx, window, "gp-log-menu-sub-1"),
    );
    // Left goes back to the parent, Right opens it again on its first row, Esc closes it, then the menu.
    press(cx, window, "left");
    settle(cx, window);
    assert!(!drawn(cx, window, "gp-log-menu-sub-1"));
    assert_eq!(m.read_with(cx, |m, _| (m.depth(), m.cursor())), (0, ix));
    press(cx, window, "right");
    settle(cx, window);
    assert!(drawn(cx, window, "gp-log-menu-sub-1"));
    assert_eq!(m.read_with(cx, |m, _| (m.depth(), m.cursor())), (1, 0));
    press(cx, window, "escape");
    settle(cx, window);
    assert!(menu(cx, &ws).is_some() && !drawn(cx, window, "gp-log-menu-sub-1"));
    press(cx, window, "enter");
    settle(cx, window);
    assert!(drawn(cx, window, "gp-log-menu-sub-1"), "Enter opens it");
    // A click outside both closes both.
    let away = Point::new(parent.left() - px(20.0), parent.top() + px(10.0));
    assert!(!parent.contains(&away) && !sub.contains(&away), "{away:?}");
    click_at(cx, window, away, Modifiers::default());
    settle(cx, window);
    assert!(menu(cx, &ws).is_none(), "the click outside closed the menu");
}
