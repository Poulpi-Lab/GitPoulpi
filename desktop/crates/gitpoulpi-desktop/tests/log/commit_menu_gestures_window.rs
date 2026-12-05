//! The commit context menu opened by a real right click, as the terminal UI's (`mouse_right.rs`,
//! `context_menu.rs`): the menu owns the keyboard (the arrows move its rows, not the Log behind; Esc closes
//! it), a click outside closes it, the right click leaves the Log's selection where it was, and the caption
//! is the short SHA with no close cross.

use crate::commit_ops_common::*;
use crate::gesture_common::{bounds, centre, click_at, drawn, right_click_at, settle};
use gpui_kit::{px, Modifiers, Point, TestAppContext};

fn selected_row(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> usize {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row())
}

#[gpui_kit::test]
fn a_right_clicked_commit_menu_owns_the_keyboard_and_keeps_the_selection(cx: &mut TestAppContext) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 4);
    let first = oid(&repo, "HEAD");
    select(cx, &ws, first);
    let before = selected_row(cx, &ws);

    let target = centre(cx, window, &format!("log-row-{}", before + 2));
    right_click_at(cx, window, target);
    assert!(
        menu_labels(cx, &ws).is_some(),
        "the right click opened the menu"
    );
    // The right click does not select the row under the pointer (the terminal UI keeps the selection).
    assert_eq!(selected_row(cx, &ws), before, "the selection stayed");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(first)
    );
    // The caption is the short SHA of the clicked commit, without a close cross.
    let clicked = oid(&repo, "HEAD~2");
    let title = ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).menu().unwrap().read(cx).title().to_string()
    });
    assert_eq!(title, clicked.to_hex()[..7]);
    assert!(
        !drawn(cx, window, "gp-log-menu-close"),
        "no close cross on a menu"
    );

    // Down moves the menu's cursor, not the Log.
    let cursor = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().map(|m| m.read(cx).cursor())
        })
    };
    let c0 = cursor(cx).unwrap();
    press(cx, window, "down");
    assert_eq!(selected_row(cx, &ws), before, "Down did not move the Log");
    assert_ne!(cursor(cx).unwrap(), c0, "Down moved the menu's row");
    // Esc closes it.
    press(cx, window, "escape");
    assert!(menu_labels(cx, &ws).is_none(), "Esc closed the menu");
    assert_eq!(selected_row(cx, &ws), before);
}

#[gpui_kit::test]
fn a_click_outside_closes_the_commit_menu(cx: &mut TestAppContext) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 4);
    select(cx, &ws, oid(&repo, "HEAD"));
    let row = bounds(cx, window, "log-row-1");
    right_click_at(cx, window, row.center());
    assert!(menu_labels(cx, &ws).is_some(), "the menu opened");
    settle(cx, window);
    // The empty Log area under the last row, left of the menu.
    let last = (0..64)
        .take_while(|ix| drawn(cx, window, &format!("log-row-{ix}")))
        .last()
        .unwrap();
    let below = bounds(cx, window, &format!("log-row-{last}"));
    let menu = bounds(cx, window, "gp-log-menu");
    let at = Point::new(row.origin.x + px(4.0), below.bottom() + px(40.0));
    assert!(!menu.contains(&at), "the point is outside the menu");
    click_at(cx, window, at, Modifiers::default());
    assert!(
        menu_labels(cx, &ws).is_none(),
        "the click outside closed the menu"
    );
    // Again, after the arrows moved in it, with the click on another pane (the right column): the menu's
    // own close on a press outside it is what closes it, not the Log's click.
    right_click_at(cx, window, row.center());
    assert!(menu_labels(cx, &ws).is_some(), "the menu opened again");
    settle(cx, window);
    press(cx, window, "down");
    let menu = bounds(cx, window, "gp-log-menu");
    let log = bounds(cx, window, "log-row-1");
    let away = Point::new(menu.right() + px(60.0), log.origin.y);
    assert!(!menu.contains(&away));
    click_at(cx, window, away, Modifiers::default());
    assert!(
        menu_labels(cx, &ws).is_none(),
        "a click on another pane closed the menu"
    );
}

#[gpui_kit::test]
fn running_a_row_of_a_right_clicked_commit_acts_on_that_commit(cx: &mut TestAppContext) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 4);
    let first = oid(&repo, "HEAD");
    select(cx, &ws, first);
    let before = selected_row(cx, &ws);
    let target = oid(&repo, "HEAD~1");
    let ix = ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(target).unwrap());
    let at = centre(cx, window, &format!("log-row-{ix}"));
    right_click_at(cx, window, at);
    assert_eq!(selected_row(cx, &ws), before);
    let labels = menu_labels(cx, &ws).unwrap();
    let steps = labels
        .iter()
        .position(|l| l == gitpoulpi_i18n::msg::menu_log::CHECKOUT_COMMIT.get())
        .unwrap();
    for _ in 0..steps {
        press(cx, window, "down");
    }
    press(cx, window, "enter");
    wait_until(cx, "HEAD detached on the right-clicked commit", |_| {
        oid_of_head(&repo) == target
    });
    // The terminal UI acts on the menu's commit and never selects it: the selection stays on HEAD's old
    // commit, the right column with it.
    settle(cx, window);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(first),
        "running the row left the selection where it was"
    );
}

#[gpui_kit::test]
fn create_tag_here_from_a_right_clicked_commit_opens_on_its_row_and_selects_it(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_side();
    let (window, ws) = open_log(cx, &repo, 4);
    let first = oid(&repo, "HEAD");
    select(cx, &ws, first);
    let target = oid(&repo, "HEAD~2");
    let ix = ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(target).unwrap());
    let at = centre(cx, window, &format!("log-row-{ix}"));
    right_click_at(cx, window, at);
    let labels = menu_labels(cx, &ws).unwrap();
    let steps = labels
        .iter()
        .position(|l| l == gitpoulpi_i18n::msg::menu_log::CREATE_TAG_HERE.get())
        .unwrap_or_else(|| panic!("a Create tag row in {labels:?}"));
    for _ in 0..steps {
        press(cx, window, "down");
    }
    press(cx, window, "enter");
    settle(cx, window);
    // The name box opens on the right-clicked commit's row, and that commit becomes the selection, as the
    // terminal UI's prompt selects the commit its box is on (its first frame).
    let boxed = ws.read_with(cx, |ws, cx| ws.log.read(cx).inline_name_row());
    assert_eq!(boxed, Some(ix), "the box is on the clicked row");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(target)
    );
}

#[gpui_kit::test]
fn the_wip_row_menu_has_its_caption_and_no_key_hints(cx: &mut TestAppContext) {
    let repo = repo_with_side();
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    let (window, ws) = open_log(cx, &repo, 4);
    wait_until(cx, "the WIP row", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).has_wip_row())
    });
    select(cx, &ws, oid(&repo, "HEAD"));
    let before = selected_row(cx, &ws);
    // The WIP row is the Log's first row.
    let at = centre(cx, window, "log-row-0");
    right_click_at(cx, window, at);
    let (title, keys) = ws.read_with(cx, |ws, cx| {
        let m = ws
            .log
            .read(cx)
            .menu()
            .expect("the WIP menu opened")
            .read(cx);
        (
            m.title(),
            m.items()
                .iter()
                .map(|i| i.shortcut.clone())
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(title, gitpoulpi_i18n::msg::input::WIP_MENU_TITLE.get());
    assert!(keys.iter().all(String::is_empty), "no key hints: {keys:?}");
    assert_eq!(selected_row(cx, &ws), before, "the selection stayed");
    press(cx, window, "escape");
    assert!(menu_labels(cx, &ws).is_none());
}
