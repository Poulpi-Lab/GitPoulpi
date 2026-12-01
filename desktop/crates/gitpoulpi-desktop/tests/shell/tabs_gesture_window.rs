//! The tab bar driven with the mouse: a click switches, the cross and a middle click close (after asking),
//! a drag onto another tab moves it, a right click opens the tab menu.

use crate::tabs_common;

use gitpoulpi_desktop::app::tabs::model::Which;
use gpui_kit::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point, TestAppContext,
    VisualTestContext,
};
use tabs_common::*;

fn at(cx: &mut TestAppContext, w: &Win, id: &'static str) -> Point<gpui_kit::Pixels> {
    frames(cx, w);
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center()
}

fn event<E: gpui_kit::InputEvent>(cx: &mut TestAppContext, w: &Win, e: E) {
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.simulate_event(e);
    v.run_until_parked();
}

fn down(p: Point<gpui_kit::Pixels>, button: MouseButton) -> MouseDownEvent {
    MouseDownEvent {
        position: p,
        modifiers: Modifiers::default(),
        button,
        click_count: 1,
        first_mouse: false,
    }
}

fn up(p: Point<gpui_kit::Pixels>, button: MouseButton) -> MouseUpEvent {
    MouseUpEvent {
        position: p,
        modifiers: Modifiers::default(),
        button,
        click_count: 1,
    }
}

fn click(cx: &mut TestAppContext, w: &Win, p: Point<gpui_kit::Pixels>, button: MouseButton) {
    event(cx, w, down(p, button));
    event(cx, w, up(p, button));
}

#[gpui_kit::test]
fn the_tab_bar_answers_clicks_the_cross_a_middle_click_a_drag_and_a_right_click(
    cx: &mut TestAppContext,
) {
    let (a, b, c) = (repo_with(2), repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    let names = w.names(cx);
    assert_eq!(w.active(cx), Which::Repo(2));

    // A click on a tab switches to it.
    let p = at(cx, &w, "tab-0");
    click(cx, &w, p, MouseButton::Left);
    assert_eq!(w.active(cx), Which::Repo(0));

    // A right click opens the tab menu, Escape closes it.
    let p = at(cx, &w, "tab-1");
    event(cx, &w, down(p, MouseButton::Right));
    assert!(
        w.shell.read_with(cx, |s, _| s.tab_menu().is_some()),
        "a right click opens the tab menu"
    );
    press(cx, w.window, "escape");
    assert!(w.shell.read_with(cx, |s, _| s.tab_menu().is_none()));

    // A drag of the first tab onto the last one moves it there.
    let from = at(cx, &w, "tab-0");
    let to = at(cx, &w, "tab-2");
    event(cx, &w, down(from, MouseButton::Left));
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y);
        event(
            cx,
            &w,
            MouseMoveEvent {
                position: p,
                modifiers: Modifiers::default(),
                pressed_button: Some(MouseButton::Left),
            },
        );
    }
    event(cx, &w, up(to, MouseButton::Left));
    frames(cx, &w);
    assert_eq!(
        w.names(cx),
        [names[1].clone(), names[2].clone(), names[0].clone()],
        "the drag moved the first tab to the end"
    );

    // The cross asks, Cancel keeps the tab; a middle click asks too and closes on the answer.
    let p = at(cx, &w, "tab-close-1");
    click(cx, &w, p, MouseButton::Left);
    assert!(dialog_open(cx, w.window), "the cross asks first");
    answer(cx, w.window, 1);
    assert_eq!(w.names(cx).len(), 3, "Cancel keeps the tab");

    let p = at(cx, &w, "tab-1");
    click(cx, &w, p, MouseButton::Middle);
    assert!(dialog_open(cx, w.window), "a middle click asks first");
    answer(cx, w.window, 0);
    assert_eq!(w.names(cx).len(), 2, "the answer closed the tab");
}
