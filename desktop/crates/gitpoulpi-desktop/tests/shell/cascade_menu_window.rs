//! Cascading submenus (owner request 74), with real gestures on the ref menu (which also serves the pane,
//! file, hosting and toolbar menus) and the tab menu: a submenu opens beside its parent after the pointer
//! rests on its row, the parent stays with its row lit, leaving both closes nothing, a click outside
//! closes both, the keyboard opens and leaves it, and it flips to the left near the window's right edge.
//! The commit menu's twin, with the diagonal move, is `log/commit_menu_cascade_window.rs`.

use std::time::Duration;

use crate::gesture_common::{bounds, click_at, drawn, hover_at, right_click_at, settle};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::ref_menu::{Item, RefMenu};
use gpui_kit::{px, AnyWindowHandle, AppContext as _, Entity, Modifiers, Point, TestAppContext};

/// Lets `ms` of the clock pass (the hover delay), then redraws.
fn wait(cx: &mut TestAppContext, window: AnyWindowHandle, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    settle(cx, window);
}

fn menu(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<RefMenu> {
    ws.read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open")
}

fn open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.ref_menu().is_some())
}

/// The row of the first level that opens a submenu (the branch's Copy).
fn submenu_row(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    menu(cx, ws)
        .read_with(cx, |m, _| {
            m.items_at(0)
                .iter()
                .position(|i| matches!(i, Item::Submenu { .. }))
        })
        .expect("the branch menu has a submenu")
}

/// The window on the fixture, with `topic`'s menu opened by a right click on its Refs row.
fn branch_menu(
    cx: &mut TestAppContext,
) -> (
    gitpoulpi_testkit::FixtureRepo,
    AnyWindowHandle,
    Entity<Workspace>,
) {
    let repo = repo();
    let (window, ws) = crate::refs_ops_common::open(cx, &repo);
    frames(cx, window, 3);
    let at = row_point(cx, window, &ws, local("topic"));
    right_click_at(cx, window, at);
    settle(cx, window);
    assert!(open(cx, &ws), "the right click opened the branch menu");
    (repo, window, ws)
}

#[gpui_kit::test]
fn hovering_a_submenu_row_opens_it_beside_the_parent_which_stays(cx: &mut TestAppContext) {
    let (_repo, window, ws) = branch_menu(cx);
    let copy = submenu_row(cx, &ws);
    let row = bounds(cx, window, &format!("ref-menu-row-{copy}"));
    hover_at(cx, window, row.center());
    settle(cx, window);
    assert!(
        !drawn(cx, window, "ref-menu-sub-1"),
        "the submenu waits for the pointer to rest"
    );
    wait(cx, window, 300);
    assert!(
        drawn(cx, window, "ref-menu-sub-1"),
        "the rest opened the submenu"
    );
    assert!(drawn(cx, window, "ref-menu"), "the parent stays open");
    let (parent, sub) = (
        bounds(cx, window, "ref-menu"),
        bounds(cx, window, "ref-menu-sub-1"),
    );
    assert!(
        sub.left() >= parent.right() - px(2.0),
        "beside the parent, on its right: {sub:?} / {parent:?}"
    );
    assert!(
        (sub.top() - row.top()).abs() < px(8.0),
        "level with its row: {sub:?} / {row:?}"
    );
    // Into the submenu: it stays, and the parent's row stays lit, in the selection colour.
    let inside = bounds(cx, window, "ref-menu-row-1-0").center();
    hover_at(cx, window, Point::new(inside.x, row.center().y));
    wait(cx, window, 300);
    assert!(drawn(cx, window, "ref-menu-sub-1"));
    let m = menu(cx, &ws);
    assert_eq!(
        m.read_with(cx, |m, _| (m.depth(), m.selected_at(0))),
        (2, Some(copy))
    );
    let lit = crate::gesture_common::window_skin(cx).selection;
    let fills = crate::gesture_common::fills(cx, window);
    assert!(
        fills
            .iter()
            .any(|f| f.color == lit && f.bounds.contains(&row.center())),
        "the parent's row is lit"
    );
    // Leaving both menus closes nothing.
    let away = Point::new(px(700.0), px(500.0));
    assert!(!parent.contains(&away) && !sub.contains(&away));
    hover_at(cx, window, away);
    wait(cx, window, 600);
    assert!(drawn(cx, window, "ref-menu-sub-1") && open(cx, &ws));
}

#[gpui_kit::test]
fn a_click_on_the_submenu_keeps_both_and_a_click_outside_closes_both(cx: &mut TestAppContext) {
    let (_repo, window, ws) = branch_menu(cx);
    let copy = submenu_row(cx, &ws);
    // A click on the row opens the submenu at once.
    let row = bounds(cx, window, &format!("ref-menu-row-{copy}"));
    click_at(cx, window, row.center(), Modifiers::default());
    settle(cx, window);
    assert!(drawn(cx, window, "ref-menu-sub-1"), "the click opened it");
    // A press on the submenu's own frame (above its first row) is not a click outside.
    let sub = bounds(cx, window, "ref-menu-sub-1");
    click_at(
        cx,
        window,
        Point::new(sub.center().x, sub.top() + px(2.0)),
        Modifiers::default(),
    );
    assert!(open(cx, &ws) && drawn(cx, window, "ref-menu-sub-1"));
    // A click outside both closes both.
    let parent = bounds(cx, window, "ref-menu");
    let away = Point::new(px(700.0), px(500.0));
    assert!(!parent.contains(&away) && !sub.contains(&away));
    click_at(cx, window, away, Modifiers::default());
    settle(cx, window);
    assert!(!open(cx, &ws), "the click outside closed the menu");
    assert!(!drawn(cx, window, "ref-menu-sub-1"));
}

#[gpui_kit::test]
fn right_or_enter_opens_the_submenu_and_left_or_escape_goes_back(cx: &mut TestAppContext) {
    let (_repo, window, ws) = branch_menu(cx);
    let copy = submenu_row(cx, &ws);
    let m = menu(cx, &ws);
    for _ in 0..40 {
        if m.read_with(cx, |m, _| m.selected()) == copy {
            break;
        }
        press(cx, window, "down");
    }
    assert_eq!(m.read_with(cx, |m, _| m.selected()), copy);
    press(cx, window, "right");
    settle(cx, window);
    let first = m.read_with(cx, |m, _| {
        m.items_at(1)
            .iter()
            .position(|i| !matches!(i, Item::Separator))
    });
    assert_eq!(
        m.read_with(cx, |m, _| (m.depth(), Some(m.selected()))),
        (2, first)
    );
    assert!(drawn(cx, window, "ref-menu-sub-1") && drawn(cx, window, "ref-menu"));
    press(cx, window, "down");
    assert_ne!(
        m.read_with(cx, |m, _| Some(m.selected())),
        first,
        "Down moves in the submenu"
    );
    press(cx, window, "left");
    settle(cx, window);
    assert_eq!(m.read_with(cx, |m, _| (m.depth(), m.selected())), (1, copy));
    assert!(
        !drawn(cx, window, "ref-menu-sub-1"),
        "Left closed the submenu"
    );
    press(cx, window, "enter");
    settle(cx, window);
    assert!(drawn(cx, window, "ref-menu-sub-1"), "Enter opened it again");
    // Esc: the submenu first, then the menu.
    press(cx, window, "escape");
    settle(cx, window);
    assert!(open(cx, &ws) && !drawn(cx, window, "ref-menu-sub-1"));
    press(cx, window, "escape");
    assert!(!open(cx, &ws), "the second Esc closed the menu");
}

#[gpui_kit::test]
fn near_the_right_edge_the_submenu_opens_on_the_left(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = crate::refs_ops_common::open(cx, &repo);
    frames(cx, window, 3);
    let width = cx
        .update_window(window, |_, w, _| w.viewport_size().width)
        .unwrap();
    // The branch's menu where a right click near the window's right edge puts it.
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_ref_menu(
                local("topic"),
                Point::new(width - px(290.0), px(80.0)),
                w,
                cx,
            )
        })
    })
    .unwrap();
    settle(cx, window);
    let copy = submenu_row(cx, &ws);
    let row = bounds(cx, window, &format!("ref-menu-row-{copy}"));
    hover_at(cx, window, row.center());
    wait(cx, window, 300);
    let (parent, sub) = (
        bounds(cx, window, "ref-menu"),
        bounds(cx, window, "ref-menu-sub-1"),
    );
    assert!(
        sub.right() <= parent.left() + px(2.0),
        "no room on the right: on the left of the parent: {sub:?} / {parent:?}"
    );
    assert!(sub.left() >= px(0.0) && parent.right() <= width);
}

#[gpui_kit::test]
fn the_tab_menus_open_in_cascades_too(cx: &mut TestAppContext) {
    use crate::tabs_common::{open_on_in, repo_with};
    let repo = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("config.toml"),
        "[[ui.open_in]]\nlabel = \"Tool A\"\ncommand = \"tool-a ${cwd}\"\n\n\
         [[ui.open_in]]\nlabel = \"Tool B\"\ncommand = \"tool-b ${cwd}\"\n",
    )
    .unwrap();
    let w = open_on_in(cx, repo.root(), dir).keeping(repo);
    settle(cx, w.window);
    let tab = bounds(cx, w.window, "tab-0");
    right_click_at(cx, w.window, tab.center());
    settle(cx, w.window);
    let menu = w
        .shell
        .read_with(cx, |s, _| s.tab_menu().cloned())
        .expect("the right click opened the tab menu");
    let open_in = menu
        .read_with(cx, |m, _| m.rows().iter().position(|r| !r.sub.is_empty()))
        .expect("the Open in submenu");
    let row = bounds(cx, w.window, &format!("pop-menu-row-{open_in}"));
    hover_at(cx, w.window, row.center());
    assert!(!drawn(cx, w.window, "pop-menu-sub-1"));
    wait(cx, w.window, 300);
    assert!(drawn(cx, w.window, "pop-menu-sub-1") && drawn(cx, w.window, "pop-menu"));
    let (parent, sub) = (
        bounds(cx, w.window, "pop-menu"),
        bounds(cx, w.window, "pop-menu-sub-1"),
    );
    assert!(
        sub.left() >= parent.right() - px(2.0),
        "{sub:?} / {parent:?}"
    );
    assert_eq!(
        menu.read_with(cx, |m, _| (m.depth(), m.selected_at(0))),
        (2, Some(open_in))
    );
    // A click outside closes both.
    let away = Point::new(parent.left() + px(10.0), parent.bottom() + px(60.0));
    assert!(!parent.contains(&away) && !sub.contains(&away));
    click_at(cx, w.window, away, Modifiers::default());
    settle(cx, w.window);
    assert!(w.shell.read_with(cx, |s, _| s.tab_menu().is_none()));
}
