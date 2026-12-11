//! The small arrows of the chrome under the pointer, driven by real pointer moves on the headless window: the
//! `▾` of each split toolbar button (Undo, Pull, Push) shows the pointing hand and goes from the button's fill
//! to the button's own hover fill, on its own (the button beside it stays as it was). Not the terminal UI's
//! `toolbar_arrow_bg` at rest: in the light themes it is almost the hover fill. The "Open in" button's `▾`
//! and the Refs sections' chevrons (their headers) show the pointing hand and a hover fill too.

use crate::gesture_common::{bounds, fills, settle, window_skin, Painted};
use crate::tabs_common::*;

use gitpoulpi_desktop::util::grab;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Hsla, Modifiers, Pixels, Point, TestAppContext,
    VisualTestContext,
};

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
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
    let slack = gpui_kit::px(1.0);
    let outer = Bounds::new(
        Point::new(within.left() - slack, within.top() - slack),
        gpui_kit::size(
            within.size.width + slack * 2.0,
            within.size.height + slack * 2.0,
        ),
    );
    fills(cx, window)
        .into_iter()
        .filter(|f: &Painted| {
            f.bounds.contains(&at)
                && f.bounds.left() >= outer.left()
                && f.bounds.right() <= outer.right()
                && f.bounds.top() >= outer.top()
                && f.bounds.bottom() <= outer.bottom()
        })
        .max_by_key(|f| (f.order, f.index))
        .map(|f| f.color)
}

/// Somewhere on the window no control covers (the middle of the Log).
fn away(cx: &mut TestAppContext, window: AnyWindowHandle) -> Point<Pixels> {
    let size = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    Point::new(size.width * 0.5, size.height * 0.4)
}

#[gpui_kit::test]
fn each_split_buttons_arrow_shows_the_pointing_hand_and_its_own_hover_fill(
    cx: &mut TestAppContext,
) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    let window = w.window;
    {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
        v.run_until_parked();
    }
    settle(cx, window);
    let skin = window_skin(cx);
    for id in ["tb-undo", "tb-pull", "tb-push"] {
        let arrow_sel = format!("{id}-arrow");
        let arrow = bounds(cx, window, &arrow_sel);
        let button = bounds(cx, window, id);
        let rest_at = away(cx, window);
        hover(cx, window, rest_at);
        let arrow_rest = fill_at(cx, window, arrow, arrow.center());
        assert_eq!(
            arrow_rest,
            Some(skin.tb_bg),
            "{id}-arrow: the button's fill at rest"
        );
        let button_rest = fill_at(cx, window, button, button.center());

        // The button's own hover fill, the style the arrow follows (a dimmed button has none: nothing to
        // undo, no remote to pull from; its arrow still opens its menu).
        hover(cx, window, button.center());
        let button_hover = fill_at(cx, window, button, button.center());

        hover(cx, window, arrow.center());
        assert!(
            pointing(cx, window),
            "{arrow_sel}: the pointing hand on hover, as on its button"
        );
        let arrow_hover = fill_at(cx, window, arrow, arrow.center());
        assert_ne!(
            arrow_hover, arrow_rest,
            "{arrow_sel}: a hover fill of its own"
        );
        assert_eq!(
            arrow_hover,
            Some(skin.tb_bg_hover),
            "{arrow_sel}: the button's own hover fill (the terminal UI's toolbar_bg_hover)"
        );
        if button_hover != button_rest {
            assert_eq!(
                arrow_hover, button_hover,
                "{arrow_sel}: lit as its button is lit"
            );
        }
        assert_eq!(
            fill_at(cx, window, button, button.center()),
            button_rest,
            "{id}: the button stays unlit while only its arrow is hovered"
        );
    }
}

#[gpui_kit::test]
fn the_open_in_arrow_and_the_refs_section_chevrons_show_the_pointing_hand_and_a_hover_fill(
    cx: &mut TestAppContext,
) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    let window = w.window;
    {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
        v.run_until_parked();
    }
    settle(cx, window);
    for sel in ["title-open-in-hand", "sec-head-0"] {
        let b = bounds(cx, window, sel);
        // The arrow sits at the button's right end, the chevron at the header's left end.
        let at = if sel == "sec-head-0" {
            Point::new(b.left() + gpui_kit::px(12.0), b.center().y)
        } else {
            Point::new(b.right() - gpui_kit::px(8.0), b.center().y)
        };
        let rest_at = away(cx, window);
        hover(cx, window, rest_at);
        let rest = fill_at(cx, window, b, at);
        hover(cx, window, at);
        assert!(pointing(cx, window), "{sel}: the pointing hand on hover");
        let lit = fill_at(cx, window, b, at);
        assert!(
            lit.is_some() && lit != rest,
            "{sel}: a hover fill ({rest:?} at rest, {lit:?} hovered)"
        );
    }
}
