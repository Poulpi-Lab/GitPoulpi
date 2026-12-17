//! The smooth Poulpi of the About window and the title bar (`src/poulpi.rs`, the owner-approved exception to
//! "the desktop draws like the terminal UI"): eyes that follow the pointer, the colour change as a smooth
//! spin that saves where it lands, bubbles on a timer, and the title bar's picture wearing the saved colour.
//! The animation's clock is the test's (`AboutView::set_clock`), so a spin of 800 ms is stepped, not slept.

use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_desktop::info::{self, Mode};
use gitpoulpi_desktop::poulpi::{LOOK_MAX, PUPIL_REST};
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point,
    TestAppContext, VisualTestContext,
};

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn center(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &'static str,
) -> Point<gpui_kit::Pixels> {
    draw(cx, window);
    VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center()
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    for ev in [true, false] {
        if ev {
            sim(
                cx,
                window,
                MouseDownEvent {
                    position: at,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                    first_mouse: false,
                },
            );
        } else {
            sim(
                cx,
                window,
                MouseUpEvent {
                    position: at,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                },
            );
        }
    }
}

fn move_to(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    sim(
        cx,
        window,
        MouseMoveEvent {
            position: at,
            pressed_button: None,
            modifiers: Modifiers::default(),
        },
    );
}

fn about(cx: &mut TestAppContext) -> gpui_kit::Entity<info::AboutView> {
    cx.update(|cx| info::current(cx)).expect("About is open")
}

/// Steps the animation clock to `ms` and runs a frame.
fn at(cx: &mut TestAppContext, view: &gpui_kit::Entity<info::AboutView>, ms: f64) {
    view.update(cx, |v, cx| {
        v.set_clock(Some(ms));
        v.tick(cx);
    });
}

fn open_about(cx: &mut TestAppContext) -> (AnyWindowHandle, gpui_kit::Entity<info::AboutView>) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let title = center(cx, window, "title-about");
    click(cx, window, title);
    assert!(dialog_open(cx, window));
    let view = about(cx);
    view.update(cx, |v, _| v.set_clock(Some(0.0)));
    (window, view)
}

#[gpui_kit::test]
fn the_pupils_glide_toward_the_pointer_anywhere_in_the_window(cx: &mut TestAppContext) {
    let (window, view) = open_about(cx);
    draw(cx, window);
    assert_eq!(
        view.read_with(cx, |v, _| v.pupils()),
        PUPIL_REST,
        "the pointer has not moved: bottom right, as the sprite"
    );
    let logo = VisualTestContext::from_window(window, cx)
        .debug_bounds("about-logo")
        .expect("logo");

    // Far to the left of the logo, level with the eyes: the pupils go left of their eye centres (50, 110).
    let left = Point::new(gpui_kit::px(2.0), logo.origin.y + logo.size.height * 0.4);
    move_to(cx, window, left);
    for k in 1..=40 {
        at(cx, &view, k as f64 * 16.0);
    }
    let p = view.read_with(cx, |v, _| v.pupils());
    assert!(p[0].0 < 50.0 - 3.0 && p[1].0 < 110.0 - 3.0, "{p:?}");

    // A pointer under the right eye side, far right: the pupils swing to the other side, within the limit.
    let right = Point::new(
        logo.origin.x + logo.size.width + gpui_kit::px(600.0),
        logo.origin.y + logo.size.height * 0.4,
    );
    move_to(cx, window, right);
    for k in 41..=100 {
        at(cx, &view, k as f64 * 16.0);
    }
    let p = view.read_with(cx, |v, _| v.pupils());
    assert!(p[0].0 > 50.0 + 3.0 && p[1].0 > 110.0 + 3.0, "{p:?}");
    for (c, pupil) in [(50.0_f32, p[0]), (110.0, p[1])] {
        let off = (pupil.0 - c).hypot((pupil.1 - 60.0) / 1.1);
        assert!(off <= LOOK_MAX + 0.05, "{off}");
    }

    // The window paints that frame: layers in the scene's colours, the ink among them.
    draw(cx, window);
    let ink = colors::hex(&colors::ways()[view.read_with(cx, |v, _| v.way())].ink);
    let painted = view.read_with(cx, |v, _| v.painted());
    assert!(painted.len() >= 10, "{}", painted.len());
    assert!(painted.iter().any(|(c, _)| *c == ink));

    // Leaving the window sends them back to the bottom right.
    sim(
        cx,
        window,
        gpui_kit::MouseExitEvent {
            position: left,
            pressed_button: None,
            modifiers: Modifiers::default(),
        },
    );
    for k in 101..=180 {
        at(cx, &view, k as f64 * 16.0);
    }
    let p = view.read_with(cx, |v, _| v.pupils());
    assert!((p[0].0 - PUPIL_REST[0].0).abs() < 0.05, "{p:?}");
}

#[gpui_kit::test]
fn the_colour_change_is_a_smooth_spin_that_swaps_at_the_half_and_saves_where_it_lands(
    cx: &mut TestAppContext,
) {
    let (window, view) = open_about(cx);
    let before = view.read_with(cx, |v, _| v.way());
    let (from, to) = (
        colors::ways()[before].slug.clone(),
        colors::ways()[(before + 1) % colors::ways().len()]
            .slug
            .clone(),
    );
    at(cx, &view, 1000.0);

    // The title bar wears the colour the window opened with.
    draw(cx, window);
    let title_logo = |cx: &mut TestAppContext, slug: &str| {
        let slug: &'static str = Box::leak(format!("title-logo-{slug}").into_boxed_str());
        VisualTestContext::from_window(window, cx)
            .debug_bounds(slug)
            .is_some()
    };
    assert!(title_logo(cx, &from));

    // Space (the terminal UI's key) starts the spin; the horizontal scale shrinks toward nothing.
    press(cx, window, "space");
    assert!(view.read_with(cx, |v, _| v.spinning()));
    at(cx, &view, 1100.0);
    let early = view.read_with(cx, |v, _| v.poulpi().spin_view()).unwrap();
    assert!(early.scale < 1.0 && early.scale > 0.3, "{}", early.scale);
    assert_eq!(early.way, before, "the old colour until the half");

    // At the half: nearly flat, and the other colourway shows already; nothing is saved yet.
    at(cx, &view, 1399.0);
    assert_eq!(
        view.read_with(cx, |v, _| v.shown_way()),
        before,
        "just before the half"
    );
    at(cx, &view, 1400.0);
    let mid = view.read_with(cx, |v, _| v.poulpi().spin_view()).unwrap();
    assert!(mid.scale < 0.05, "{}", mid.scale);
    assert_eq!(mid.way, (before + 1) % colors::ways().len());
    draw(cx, window);
    let to_ink = colors::hex(&colors::ways()[mid.way].ink);
    assert!(
        view.read_with(cx, |v, _| v.painted())
            .iter()
            .any(|(c, _)| *c == to_ink),
        "the half paints the new colours, with no fade between"
    );
    assert_eq!(view.read_with(cx, |v, _| v.way()), before);
    let saved = cx.update(|cx| gitpoulpi_desktop::settings::installation_page::logo_color(cx));
    assert_eq!(
        colors::index_of(&saved),
        before,
        "nothing saved before it lands"
    );
    assert!(
        title_logo(cx, &from),
        "the title bar still wears the old colour"
    );

    // Another Space mid-spin changes nothing; at 800 ms it lands, saves, and the title bar follows.
    press(cx, window, "space");
    at(cx, &view, 1799.0);
    assert!(view.read_with(cx, |v, _| v.spinning()));
    at(cx, &view, 1800.0);
    assert!(!view.read_with(cx, |v, _| v.spinning()));
    assert_eq!(
        view.read_with(cx, |v, _| v.way()),
        (before + 1) % colors::ways().len()
    );
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::settings::installation_page::logo_color(cx)),
        to
    );
    draw(cx, window);
    assert!(
        title_logo(cx, &to),
        "the title bar's octopus follows the new colour"
    );
    assert!(!title_logo(cx, &from));
    // The shortcut icons are the same drawing in the saved colour.
    assert_ne!(
        gitpoulpi_desktop::settings::host_page::icon_set(&from).pngs,
        gitpoulpi_desktop::settings::host_page::icon_set(&to).pngs
    );

    // A click on the logo spins again, as in the terminal UI.
    let logo = center(cx, window, "about-logo");
    click(cx, window, logo);
    assert!(view.read_with(cx, |v, _| v.spinning()));
}

#[gpui_kit::test]
fn bubbles_come_after_two_and_a_half_seconds_the_mouth_rounds_and_none_start_in_a_spin(
    cx: &mut TestAppContext,
) {
    let (window, view) = open_about(cx);
    at(cx, &view, 2400.0);
    assert_eq!(view.read_with(cx, |v, _| v.poulpi().bubble_count()), 0);
    assert!(!view.read_with(cx, |v, _| v.poulpi().mouth_open()));
    let calm = view.read_with(cx, |v, _| v.scene()).unwrap().layers.len();

    at(cx, &view, 2500.0);
    let n = view.read_with(cx, |v, _| v.poulpi().bubble_count());
    assert!((2..=4).contains(&n), "{n}");
    assert!(
        view.read_with(cx, |v, _| v.poulpi().mouth_open()),
        "the mouth is an o"
    );

    // A moment later they have appeared and rise: translucent white discs are painted.
    at(cx, &view, 3300.0);
    draw(cx, window);
    let scene = view.read_with(cx, |v, _| v.scene()).unwrap();
    assert!(scene.layers.len() > calm, "{} {}", scene.layers.len(), calm);
    assert!(view
        .read_with(cx, |v, _| v.painted())
        .iter()
        .any(|(c, a)| *c == (255, 255, 255) && *a > 0.0 && *a <= 0.35));

    // They pop and are gone; the mouth closes.
    at(cx, &view, 7000.0);
    assert_eq!(view.read_with(cx, |v, _| v.poulpi().bubble_count()), 0);
    assert!(!view.read_with(cx, |v, _| v.poulpi().mouth_open()));

    // The next blow comes 6 to 10 s after the first (2.5 s), so it is due by 12.5 s at the latest. A spin
    // that runs then holds it back until it has landed.
    // (Clock and spin change in one update: the view's own frame timer also ticks on this clock.)
    view.update(cx, |v, cx| {
        v.set_clock(Some(12_400.0));
        v.start_spin(cx);
    });
    at(cx, &view, 12_600.0);
    assert!(view.read_with(cx, |v, _| v.spinning()));
    assert_eq!(view.read_with(cx, |v, _| v.poulpi().bubble_count()), 0);
    at(cx, &view, 13_300.0);
    assert!(!view.read_with(cx, |v, _| v.spinning()));
    assert!(view.read_with(cx, |v, _| v.poulpi().bubble_count()) > 0);
}

#[gpui_kit::test]
fn the_colour_list_is_an_opaque_popup_over_the_facts(cx: &mut TestAppContext) {
    let (window, _view) = open_about(cx);
    // The dialog's fade-in runs on the wall clock: let it end, so the facts are painted as they stay.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    draw(cx, window);
    // A right click on the octopus opens the colour list; it hangs over the facts beside the logo.
    let logo = center(cx, window, "about-logo");
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(logo, None, Modifiers::default());
    v.simulate_mouse_down(logo, MouseButton::Right, Modifiers::default());
    v.simulate_mouse_up(logo, MouseButton::Right, Modifiers::default());
    v.run_until_parked();
    draw(cx, window);
    let list = crate::gesture_common::bounds(cx, window, "about-picker");
    // The pointer rests on the list where the facts are under it.
    move_to(
        cx,
        window,
        Point::new(list.right() - gpui_kit::px(6.0), list.center().y),
    );
    draw(cx, window);
    crate::gesture_common::assert_opaque_on_top(cx, window, "about-picker");
}

/// Typing in the colour list's search line, then Enter: the highlighted colour is applied and the About stays
/// open (the terminal UI's combobox: Enter picks, Esc leaves), whether the list was opened by a right click on
/// the octopus or by `c`.
#[gpui_kit::test]
fn enter_after_typing_in_the_colour_list_applies_the_colour_and_keeps_the_about(
    cx: &mut TestAppContext,
) {
    for by_click in [true, false] {
        let (window, view) = open_about(cx);
        draw(cx, window);
        if by_click {
            let logo = center(cx, window, "about-logo");
            let mut v = VisualTestContext::from_window(window, cx);
            v.simulate_mouse_move(logo, None, Modifiers::default());
            v.simulate_mouse_down(logo, MouseButton::Right, Modifiers::default());
            v.simulate_mouse_up(logo, MouseButton::Right, Modifiers::default());
            v.run_until_parked();
        } else {
            let mut v = VisualTestContext::from_window(window, cx);
            v.simulate_keystrokes("c");
            v.run_until_parked();
        }
        draw(cx, window);
        assert!(
            view.read_with(cx, |v, _| v.picker().is_some()),
            "the list is open (by click: {by_click})"
        );
        let target = (view.read_with(cx, |v, _| v.way()) + 1) % colors::ways().len();
        let name = colors::name(&colors::ways()[target].slug).to_lowercase();
        let typed: String = name
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(4)
            .collect();
        let keys = typed
            .chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_keystrokes(&keys);
        v.run_until_parked();
        draw(cx, window);
        assert_eq!(
            view.read_with(cx, |v, _| v.picker_filter().to_string()),
            typed,
            "the letters went to the search line (by click: {by_click})"
        );
        let shown = view.read_with(cx, |v, _| v.shown_ways());
        assert!(shown.contains(&target), "{typed}: {shown:?}");
        let highlighted = view.read_with(cx, |v, _| v.picker()).expect("open");
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_keystrokes("enter");
        v.run_until_parked();
        draw(cx, window);
        assert!(
            dialog_open(cx, window),
            "the About stays open (by click: {by_click})"
        );
        assert_eq!(
            view.read_with(cx, |v, _| v.picker()),
            None,
            "the list is closed"
        );
        assert_eq!(
            view.read_with(cx, |v, _| v.way()),
            highlighted,
            "the highlighted colour is applied (by click: {by_click})"
        );
    }
}

/// The About is modal, as the terminal UI's: with the keyboard left outside it (here on the Log behind
/// it), its keys are still its own. `c` opens the colour list, the letters filter it, Enter applies the
/// colour and the About stays open, Esc closes it; nothing reaches the Log.
#[gpui_kit::test]
fn the_about_takes_its_keys_even_when_the_keyboard_is_outside_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let title = center(cx, window, "title-about");
    click(cx, window, title);
    assert!(dialog_open(cx, window));
    let view = about(cx);
    // The keyboard goes to the Log behind the About.
    cx.update_window(window, |_, w, cx| {
        let log = gpui_kit::Focusable::focus_handle(ws.read(cx).log.read(cx), cx);
        log.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let selected = ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row());
    let target = (view.read_with(cx, |v, _| v.way()) + 1) % colors::ways().len();
    let name = colors::name(&colors::ways()[target].slug).to_lowercase();
    let typed: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(4)
        .collect();
    let keys = std::iter::once("c".to_string())
        .chain(typed.chars().map(|c| c.to_string()))
        .collect::<Vec<_>>()
        .join(" ");
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes(&keys);
    v.run_until_parked();
    draw(cx, window);
    assert_eq!(
        view.read_with(cx, |v, _| v.picker_filter().to_string()),
        typed,
        "the list opened and the letters filtered it"
    );
    let highlighted = view
        .read_with(cx, |v, _| v.picker())
        .expect("the list is open");
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("enter");
    v.run_until_parked();
    draw(cx, window);
    assert!(dialog_open(cx, window), "the About stays open");
    assert_eq!(
        view.read_with(cx, |v, _| v.way()),
        highlighted,
        "the colour is applied"
    );
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()),
        selected,
        "nothing reached the Log"
    );
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    assert!(!dialog_open(cx, window), "Esc closes the About");
}

#[gpui_kit::test]
fn the_animation_ends_with_the_window(cx: &mut TestAppContext) {
    let (window, view) = open_about(cx);
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Facts);
    press(cx, window, "q");
    assert!(!dialog_open(cx, window));
    drop(view);
    cx.run_until_parked();
    assert!(
        cx.update(|cx| info::current(cx)).is_none(),
        "the view, and the task that animates it, are gone with the window"
    );
}

/// The colour list (`c`) is as long as the room under the logo allows, as the terminal UI's combobox: all
/// the colorways show without scrolling in a window of the usual size, and the one in force carries the
/// check mark.
#[gpui_kit::test]
fn the_colour_list_shows_every_colorway_and_checks_the_one_in_force(cx: &mut TestAppContext) {
    let (window, view) = open_about(cx);
    press(cx, window, "c");
    assert!(view.read_with(cx, |v, _| v.picker()).is_some());
    draw(cx, window);
    let list = crate::gesture_common::bounds(cx, window, "about-picker");
    let last = colors::ways().len() - 1;
    let row = crate::gesture_common::bounds(cx, window, &format!("about-way-{last}"));
    assert!(
        row.bottom() <= list.bottom() + gpui_kit::px(0.5),
        "the last colorway is shown in the list: {row:?} {list:?}"
    );
    let way = view.read_with(cx, |v, _| v.way());
    let check = crate::gesture_common::bounds(cx, window, "about-way-check");
    let current = crate::gesture_common::bounds(cx, window, &format!("about-way-{way}"));
    assert!(
        check.center().y > current.top() && check.center().y < current.bottom(),
        "the check is on the colorway in force: {check:?} {current:?}"
    );
}
