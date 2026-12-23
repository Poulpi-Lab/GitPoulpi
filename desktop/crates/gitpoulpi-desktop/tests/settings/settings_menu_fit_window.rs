//! Settings in long languages: the section menu ends a label too long for it in an ellipsis inside its
//! padding and shows the label whole in its tooltip (nothing runs into the menu's edge or disappears), and
//! the page's header stays opaque over its scrolling rows, closed by a hairline, the rows clipped under it.
//! The language is process-wide, so each test holds the exclusive lock and puts English back.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::{
    assert_opaque_on_top, border_lines, bounds, drawn, fills, rest_tooltip, settle,
};
use gitpoulpi_i18n::{msg, Lang};
use gpui_kit::{px, AnyWindowHandle, AppContext as _, TestAppContext, VisualTestContext};

/// English again when the test ends, passed or not.
struct English;

impl Drop for English {
    fn drop(&mut self) {
        gitpoulpi_i18n::set(Lang::En);
    }
}

fn open_settings(cx: &mut TestAppContext, lang: Lang) -> AnyWindowHandle {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let repo = repo_with_side();
    let (window, _ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    std::mem::forget(repo);
    gitpoulpi_i18n::set(lang);
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1400.0), px(900.0)));
    v.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::settings::open(None, w, cx);
    })
    .unwrap();
    settle(cx, window);
    settle(cx, window);
    window
}

/// Falsified: the page titles back as the row's own text (no shrinking text box): red, a Russian title
/// runs past the row's right padding; the heading's tooltip taken away: red.
#[gpui_kit::test]
fn a_long_menu_label_ends_in_an_ellipsis_inside_the_padding_and_shows_whole_in_its_tooltip(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _english = English;
    let window = open_settings(cx, Lang::Ru);
    let menu = bounds(cx, window, "settings-pages");
    // Every page title keeps the row's right padding (0.75 rem) clear.
    let mut n = 0;
    while drawn(cx, window, &format!("settings-page-{n}")) {
        let row = bounds(cx, window, &format!("settings-page-{n}"));
        let text = bounds(cx, window, &format!("settings-page-text-{n}"));
        assert!(
            text.right() <= row.right() - px(11.0),
            "page {n}: its title {text:?} runs into the padding of its row {row:?}"
        );
        assert!(row.right() <= menu.right() + px(1.0));
        n += 1;
    }
    assert!(n > 10, "the pages are drawn: {n}");

    // The repository's heading, too long for the menu in Italian: cut inside the menu, whole in its tooltip.
    gitpoulpi_i18n::set(Lang::It);
    settle(cx, window);
    let heading = msg::settings_screen::REPO_SPECIFIC.get_in(Lang::It);
    let head = bounds(cx, window, "settings-head-repo");
    assert!(head.right() <= menu.right() + px(1.0), "{head:?} {menu:?}");
    assert_eq!(
        rest_tooltip(cx, window, "settings-head-repo").as_deref(),
        Some(heading),
        "the cut heading shows whole in its tooltip"
    );
    // A short one fits and has none.
    assert_eq!(rest_tooltip(cx, window, "settings-head"), None);
}

/// Falsified: the header's background, hairline and gap taken away: red.
#[gpui_kit::test]
fn the_page_header_hides_the_rows_scrolled_under_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _english = English;
    let window = open_settings(cx, Lang::It);
    let title = bounds(cx, window, "settings-title");
    let rows = bounds(cx, window, "settings-rows");
    assert!(
        rows.top() >= title.bottom() + px(3.0),
        "the rows are clipped a few pixels under the header: {title:?} {rows:?}"
    );
    assert_opaque_on_top(cx, window, "settings-title");
    // A one-sided border is painted as a fill or as a border edge, depending on the renderer.
    let mut lines = border_lines(cx, window);
    lines.extend(fills(cx, window));
    let rule = lines.into_iter().any(|l| {
        l.bounds.size.height <= px(2.0)
            && (l.bounds.top() - (title.bottom() - px(1.0))).abs() <= px(1.5)
            && l.bounds.size.width >= title.size.width - px(2.0)
    });
    assert!(rule, "a hairline closes the header: {title:?}");
}
