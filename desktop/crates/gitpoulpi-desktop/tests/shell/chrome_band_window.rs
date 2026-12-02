//! The chrome's bands against the terminal UI (`chrome::split`): the status line is the first row, above the
//! tab bar, when `ui.statusbar_position = top` (the last row otherwise), and the "Open in" popup hangs under
//! its button, not at the pointer. Real clicks on the headless window.

use crate::gesture_common::{bounds, click_at, drawn, settle};
use crate::tabs_common::*;

use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext};

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn with_ui(cx: &mut TestAppContext, line: &str) -> Win {
    let repo = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("desktop.toml"), format!("[ui]\n{line}\n")).unwrap();
    let w = open_on_in(cx, repo.root(), dir);
    std::mem::forget(repo);
    resize(cx, w.window, 1600.0, 900.0);
    w
}

#[gpui_kit::test]
fn the_status_line_is_the_last_row_by_default_and_the_first_above_the_tabs_when_on_top(
    cx: &mut TestAppContext,
) {
    // `ui.statusbar_position` defaults to the bottom (gitpoulpi-config schema/ui.rs, `StatusbarPosition`).
    let w = with_ui(cx, "");
    let status = bounds(cx, w.window, "status-activity");
    let tab = bounds(cx, w.window, "tab-0");
    assert!(status.origin.y > tab.origin.y, "under the tabs by default");
    assert!(status.origin.y > gpui_kit::px(800.0), "the last row");

    let w = with_ui(cx, "statusbar_position = \"top\"");
    let status = bounds(cx, w.window, "status-activity");
    let tab = bounds(cx, w.window, "tab-0");
    assert!(
        status.bottom() <= tab.origin.y,
        "the status line is above the tab bar: {status:?} {tab:?}"
    );
    assert!(
        status.origin.y < gpui_kit::px(120.0),
        "the first row under the title bar"
    );
    let toolbar = bounds(cx, w.window, "toolbar");
    assert!(
        toolbar.origin.y > gpui_kit::px(800.0),
        "the toolbar keeps its place under the panes"
    );
}

#[gpui_kit::test]
fn the_open_in_popup_hangs_under_its_button_not_at_the_pointer(cx: &mut TestAppContext) {
    let w = with_ui(cx, "");
    let button = bounds(cx, w.window, "title-open-in");
    // Click the button's right end: a popup placed at the pointer would start there.
    let at = gpui_kit::Point::new(button.right() - gpui_kit::px(4.0), button.center().y);
    click_at(cx, w.window, at, Modifiers::default());
    assert!(drawn(cx, w.window, "pop-menu"), "the popup is open");
    let popup = bounds(cx, w.window, "pop-menu");
    assert!(
        (popup.origin.x - button.origin.x).abs() < gpui_kit::px(2.0),
        "left edges aligned: popup {popup:?}, button {button:?}"
    );
    assert!(
        (popup.origin.y - button.bottom()).abs() < gpui_kit::px(4.0),
        "directly under the button: popup {popup:?}, button {button:?}"
    );
}
