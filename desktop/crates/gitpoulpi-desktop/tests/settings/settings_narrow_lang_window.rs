//! Settings at 960 x 700 in German: the section menu's long heading ("Repository-spezifische
//! Einstellungen") stays on one line, cut at the menu's edge, as the terminal UI's. The language is
//! process-wide, so the test holds the exclusive lock and puts English back.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_i18n::{msg, Lang};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, VisualTestContext};

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_long_settings_heading_stays_on_one_line_in_german(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, _ws) = open(cx, repo.root(), prefs.path());
    gitpoulpi_i18n::set(Lang::De);
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(960.0), gpui_kit::px(700.0)));
    v.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::settings::open(None, w, cx);
    })
    .unwrap();
    draw(cx, window);
    let heading = msg::settings_screen::REPO_SPECIFIC.get_in(Lang::De);
    assert!(heading.len() > 30, "the long German heading: {heading}");
    let mut v = VisualTestContext::from_window(window, cx);
    let repo_head = v
        .debug_bounds("settings-head-repo")
        .expect("the repository heading is drawn");
    let plain_head = v
        .debug_bounds("settings-head")
        .expect("a one-line heading is drawn");
    let menu = v.debug_bounds("settings-pages").expect("the section menu");
    gitpoulpi_i18n::set(Lang::En);
    assert!(
        (repo_head.size.height - plain_head.size.height).abs() < gpui_kit::px(1.0),
        "one line, as tall as the short heading: {:?} vs {:?}",
        repo_head.size.height,
        plain_head.size.height
    );
    assert!(
        repo_head.origin.x + repo_head.size.width
            <= menu.origin.x + menu.size.width + gpui_kit::px(1.0),
        "cut at the menu's edge"
    );
}
