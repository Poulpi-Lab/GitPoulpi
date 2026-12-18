//! The title bar's actionable items under a real pointer: the logo, the version, "Open in", "Palette",
//! "Global search", the gear, minimize and maximize each light up with the title bar's hover fill and show
//! the pointing hand; close keeps its red and shows the hand too. The command palette's button sits in the
//! title bar, left of "Global search", with its words, and opens the palette.

use crate::gesture_common::{
    bounds, click_at, fills, hover_at, settle, wide_for, window_skin, Painted,
};
use crate::tabs_common::*;

use gitpoulpi_desktop::util::grab;
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Bounds, Decorations, Hsla, Modifiers, Pixels, Point,
    TestAppContext, Tiling, VisualTestContext,
};

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    hover_at(cx, window, at);
    settle(cx, window);
}

fn pointing(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| grab::pointing(w, cx))
        .unwrap()
}

/// The fill painted on top at `at` among those that lie inside `within` (a pixel of slack): the element's
/// own background there, `None` when it has none (the bar shows through).
fn fill_at(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    within: Bounds<Pixels>,
    at: Point<Pixels>,
) -> Option<Hsla> {
    let slack = px(1.0);
    fills(cx, window)
        .into_iter()
        .filter(|f: &Painted| {
            f.bounds.contains(&at)
                && f.bounds.left() >= within.left() - slack
                && f.bounds.right() <= within.right() + slack
                && f.bounds.top() >= within.top() - slack
                && f.bounds.bottom() <= within.bottom() + slack
        })
        .max_by_key(|f| (f.order, f.index))
        .map(|f| f.color)
}

/// Somewhere on the window no control covers (the middle of the Log).
fn away(cx: &mut TestAppContext, window: AnyWindowHandle) -> Point<Pixels> {
    let size = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    Point::new(size.width * 0.5, size.height * 0.5)
}

/// A window whose title bar draws its own window controls (as on Windows, and on Linux under client-side
/// decorations), wide enough for every item with its words whatever the length of the fixture's path.
fn open_decorated(cx: &mut TestAppContext) -> Win {
    let repo = repo_with(1);
    let width = wide_for(repo.root(), 1600.0);
    let w = open_on(cx, repo.root()).keeping(repo);
    cx.simulate_window_decorations_change(
        w.window,
        Decorations::Client {
            tiling: Tiling::default(),
        },
    );
    resize(cx, w.window, width, 900.0);
    w
}

#[gpui_kit::test]
fn each_title_bar_item_lights_up_and_shows_the_hand_under_the_pointer(cx: &mut TestAppContext) {
    let w = open_decorated(cx);
    let window = w.window;
    let skin = window_skin(cx);
    for sel in [
        "title-about",
        "title-version",
        "title-open-in-hand",
        "palette-button",
        "global-search",
        "gear",
        "title-minimize",
        "title-maximize",
    ] {
        let b = bounds(cx, window, sel);
        let at = b.center();
        let rest_at = away(cx, window);
        hover(cx, window, rest_at);
        let rest = fill_at(cx, window, b, at);
        hover(cx, window, at);
        assert!(pointing(cx, window), "{sel}: the pointing hand on hover");
        let lit = fill_at(cx, window, b, at);
        assert_ne!(lit, rest, "{sel}: a hover fill ({rest:?} at rest)");
        assert_eq!(
            lit,
            Some(skin.tb_bg_hover),
            "{sel}: the title bar's one hover fill, the toolbar buttons' hover"
        );
    }
    // Close keeps its red, and shows the hand as well.
    let b = bounds(cx, window, "title-close");
    let rest_at = away(cx, window);
    hover(cx, window, rest_at);
    let rest = fill_at(cx, window, b, b.center());
    hover(cx, window, b.center());
    assert!(
        pointing(cx, window),
        "title-close: the pointing hand on hover"
    );
    let lit = fill_at(cx, window, b, b.center());
    assert_ne!(lit, rest, "title-close: lit");
    assert_eq!(lit, Some(skin.danger), "title-close: its red");
}

/// The window controls' layer lies exactly over the controls the title bar draws: minimize, maximize and
/// close at the bar's right end, one bar height wide each.
#[gpui_kit::test]
fn the_window_controls_sit_at_the_right_end_of_the_title_bar(cx: &mut TestAppContext) {
    let w = open_decorated(cx);
    let window = w.window;
    let (min, max, close) = (
        bounds(cx, window, "title-minimize"),
        bounds(cx, window, "title-maximize"),
        bounds(cx, window, "title-close"),
    );
    let width = cx
        .update_window(window, |_, w, _| w.viewport_size().width)
        .unwrap();
    // Close ends the bar: the window's frame is as wide at the right as at the top (its client-side inset).
    assert!(
        ((width - close.right()) - close.top()).abs() < px(1.0) && width - close.right() < px(32.0),
        "close ends the bar: {close:?} in {width:?}"
    );
    assert!(
        (max.right() - close.left()).abs() < px(1.0),
        "{max:?} / {close:?}"
    );
    assert!(
        (min.right() - max.left()).abs() < px(1.0),
        "{min:?} / {max:?}"
    );
    let search = bounds(cx, window, "global-search");
    assert!(
        (min.center().y - search.center().y).abs() < px(3.0),
        "on the title bar's row: {min:?} / {search:?}"
    );
}

#[gpui_kit::test]
fn the_palette_button_sits_left_of_global_search_shows_its_words_and_opens_the_palette(
    cx: &mut TestAppContext,
) {
    let w = open_decorated(cx);
    let window = w.window;
    let palette = bounds(cx, window, "palette-button");
    let search = bounds(cx, window, "global-search");
    assert!(
        palette.right() <= search.left() && search.left() - palette.right() < px(12.0),
        "right before Global search: {palette:?} / {search:?}"
    );
    assert!(
        (palette.center().y - search.center().y).abs() < px(1.0),
        "on the same row: {palette:?} / {search:?}"
    );
    // Its words beside the icon, as Global search has.
    let label = bounds(cx, window, "palette-button-label");
    assert!(
        label.size.width > px(30.0) && label.left() > palette.left() + px(14.0),
        "the words after the icon: {label:?} in {palette:?}"
    );
    assert_eq!(gitpoulpi_i18n::msg::tab_bar::PALETTE.get(), "Palette");
    // Its tooltip names the palette and its shortcut.
    let tip = gitpoulpi_desktop::app::palette_tooltip();
    assert!(tip.ends_with("(Ctrl+P)"), "{tip}");
    // One place only: the tab bar's old button is gone.
    assert!(
        VisualTestContext::from_window(window, cx)
            .debug_bounds("tab-palette")
            .is_none(),
        "no palette button left in the tab bar"
    );
    let palette_open = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gitpoulpi_desktop::commands::picker::current(cx)
                .is_some_and(|p| p.read(cx).is_palette())
        })
    };
    assert!(!palette_open(cx));
    click_at(cx, window, palette.center(), Modifiers::default());
    settle(cx, window);
    assert!(
        palette_open(cx),
        "a click opens the command palette, as Ctrl+P does"
    );
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").unwrap(), cx);
    })
    .unwrap();
    settle(cx, window);
    assert!(!palette_open(cx), "Escape closes it");
}

/// In a narrow window both words give way together, the icons stay.
#[gpui_kit::test]
fn the_palette_words_give_way_with_global_searchs(cx: &mut TestAppContext) {
    let w = open_decorated(cx);
    let window = w.window;
    resize(cx, window, 700.0, 800.0);
    let palette = bounds(cx, window, "palette-button");
    let search = bounds(cx, window, "global-search");
    assert!(palette.size.width < px(40.0), "the icon alone: {palette:?}");
    assert!(search.size.width < px(40.0), "the icon alone: {search:?}");
    assert!(palette.right() <= search.left());
}
