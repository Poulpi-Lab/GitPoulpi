//! `ui.tabs_position = "left"`: the tab column down the window's left edge and the repository beside
//! it, taking the whole height as with the tabs on top (the terminal UI's tab column).

use crate::tabs_common::*;
use gitpoulpi_config::{ConfigPaths, DesktopConfig};
use gpui_kit::{AppContext as _, TestAppContext, VisualTestContext};

fn bounds(
    cx: &mut TestAppContext,
    w: &Win,
    sel: &'static str,
) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    frames(cx, w);
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel} is drawn"))
}

#[gpui_kit::test]
fn with_the_tabs_on_the_left_the_repository_fills_the_height(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    DesktopConfig::set_in_file(&paths, "ui.tabs_position", "left").unwrap();
    DesktopConfig::set_in_file(&paths, "ui.toolbar_position", "top").unwrap();
    DesktopConfig::set_in_file(&paths, "ui.statusbar_position", "top").unwrap();
    let w = open_on_in(cx, repo.root(), dir);
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
    let home = bounds(cx, &w, "tab-home");
    let centre = bounds(cx, &w, "pane-centre");
    let right = bounds(cx, &w, "pane-right");
    let window_h = cx
        .update_window(w.window, |_, window, _| window.viewport_size().height)
        .unwrap();
    assert!(
        centre.origin.x >= home.origin.x + home.size.width,
        "the Log is beside the tab column: {centre:?} {home:?}"
    );
    // The status line and the toolbar are over the panes; the panes take the rest, down to the bottom.
    let bottom = centre.origin.y + centre.size.height;
    assert!(
        bottom >= window_h - gpui_kit::px(40.0),
        "the Log reaches the window's bottom: ends at {bottom:?} of {window_h:?}"
    );
    assert!(
        centre.origin.y <= gpui_kit::px(160.0),
        "the Log starts under the chrome, not halfway down: {centre:?}"
    );
    assert_eq!(
        right.origin.y, centre.origin.y,
        "the right pane sits level with the Log"
    );
}

#[gpui_kit::test]
fn the_new_tab_button_sits_right_under_the_last_tab_and_opens_its_menu(cx: &mut TestAppContext) {
    // The terminal UI's tab column: the `+` is the row after the last tab, not the window's bottom.
    let repo = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    DesktopConfig::set_in_file(&paths, "ui.tabs_position", "left").unwrap();
    let w = open_on_in(cx, repo.root(), dir);
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 2);
    let last = bounds(cx, &w, "tab-0");
    let plus = bounds(cx, &w, "tab-new");
    let window_h = cx
        .update_window(w.window, |_, window, _| window.viewport_size().height)
        .unwrap();
    let gap = plus.origin.y - (last.origin.y + last.size.height);
    assert!(
        gap >= gpui_kit::px(0.0) && gap <= gpui_kit::px(12.0),
        "the `+` follows the last tab: tab {last:?}, + {plus:?}"
    );
    assert!(
        plus.origin.y + plus.size.height < window_h - gpui_kit::px(100.0),
        "the `+` is not pushed to the window's bottom: {plus:?} of {window_h:?}"
    );
    // A real click on it opens its menu.
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.simulate_click(plus.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    assert!(
        w.shell.read_with(cx, |s, _| s.tab_menu().is_some()),
        "the + menu opened"
    );
}
