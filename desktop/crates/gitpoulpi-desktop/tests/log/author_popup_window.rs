//! The Log's author filter popup, driven with real clicks and keys on the main window: one rounded panel
//! with no frame drawn inside it, a real text field with a thin blinking caret, a checkbox per author,
//! and the keyboard moving between the field and the rows.

use std::time::Duration;

use crate::gesture_common::{border_lines, fills, Painted};
use crate::log_audit_common::{bounds, click_at, on_screen, redraw, Win, NO_MODS};
use gitpoulpi_desktop::app::tabs::shell_of;
use gitpoulpi_desktop::panels::log::AuthorPopupFocus as F;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AppContext as _, Bounds, Pixels, TestAppContext};

/// Alice (3 commits), Bob (2), Chloe (1): the popup lists them in that order.
fn repo() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap();
    for (who, email, message) in [
        ("Alice Martin", "alice@example.org", "one"),
        ("Bob Chen", "bob@example.org", "two"),
        ("Alice Martin", "alice@example.org", "three"),
        ("Chloe Dubois", "chloe@example.org", "four"),
        ("Bob Chen", "bob@example.org", "five"),
        ("Alice Martin", "alice@example.org", "six"),
    ] {
        b = b
            .config("user.name", who)
            .unwrap()
            .config("user.email", email)
            .unwrap()
            .commit(message)
            .unwrap();
    }
    b.build()
}

/// The window on the fixture, the popup opened by a click on the Author header's funnel.
fn opened(cx: &mut TestAppContext) -> Win {
    let mut win = crate::log_audit_common::open_drawn(cx, repo(), 6);
    // The window has the system's keyboard, as a window being used does (a field shows no caret in an
    // inactive window).
    cx.update_window(win.window, |_, w, _| w.activate_window())
        .unwrap();
    redraw(cx, &mut win);
    let funnel = bounds(&mut win, "author-funnel");
    click_at(cx, &mut win, funnel.center(), NO_MODS);
    assert!(is_open(cx, &win), "the funnel opens the popup");
    win
}

fn is_open(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_open())
}

fn focus(cx: &mut TestAppContext, win: &Win) -> Option<F> {
    let ws = win.ws.clone();
    cx.update_window(win.window, |_, w, cx| {
        ws.read(cx).log.read(cx).author_popup_focus(w, cx)
    })
    .unwrap()
}

fn rows(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_rows())
}

fn keys(cx: &mut TestAppContext, win: &mut Win, keys: &str) {
    win.v.simulate_keystrokes(keys);
    redraw(cx, win);
}

/// The thin fills inside the field: a caret is 1 to 2 px wide and about a line tall.
fn carets(cx: &mut TestAppContext, win: &mut Win) -> Vec<Painted> {
    let field = bounds(win, "author-popup-field");
    fills(cx, win.window)
        .into_iter()
        .filter(|f| {
            field.contains(&f.bounds.center())
                && f.bounds.size.width <= px(2.0)
                && f.bounds.size.height >= px(10.0)
        })
        .collect()
}

/// Runs the clock by `d` in small steps, every timer that comes due firing.
fn run_clock(cx: &mut TestAppContext, d: Duration) {
    let step = Duration::from_millis(50);
    let mut gone = Duration::ZERO;
    while gone < d {
        cx.executor().advance_clock(step);
        cx.run_until_parked();
        gone += step;
    }
}

fn frames(cx: &mut TestAppContext) -> u64 {
    cx.update(|cx| shell_of(cx).expect("the window's shell").read(cx).renders())
}

fn blink_every(cx: &mut TestAppContext) -> Duration {
    cx.update(|cx| {
        gpui_kit::component::Theme::global(cx)
            .cursor_blink
            .interval()
            .unwrap_or(Duration::from_millis(500))
    })
}

/// One panel: the popup's own quad is rounded like the menus (4 px) and has an edge; inside it no frame
/// is drawn around the field or the list (no edge longer than a checkbox's), and nothing else fills the
/// field's band (the field sits flat on the panel).
///
/// Falsified: with the old popup's accent frame back round the field, its sides are found inside the
/// panel.
#[gpui_kit::test]
fn the_author_popup_is_one_rounded_panel_with_no_frame_inside(cx: &mut TestAppContext) {
    let mut win = opened(cx);
    let popup = bounds(&mut win, "author-popup");
    let field = bounds(&mut win, "author-popup-field");
    let skin = crate::gesture_common::window_skin(cx);
    let near = |a: Pixels, b: Pixels| (a - b).abs() < px(1.0);
    let own = cx
        .update_window(win.window, |_, w, _| {
            let s = w.scale_factor();
            w.painted_quads().into_iter().find(|q| {
                near(px(q.bounds.origin.x.0 / s), popup.left())
                    && near(px(q.bounds.origin.y.0 / s), popup.top())
                    && near(px(q.bounds.size.width.0 / s), popup.size.width)
                    && q.border_color.a > 0.05
            })
        })
        .unwrap()
        .expect("the popup's own edge");
    let scale = cx
        .update_window(win.window, |_, w, _| w.scale_factor())
        .unwrap();
    let radius = own.corner_radii.top_left.0 / scale;
    assert!(
        (3.0..=6.0).contains(&radius),
        "rounded as the menus: {radius}"
    );
    // A frame has sides: a thin upright line (an edge, or the slice of a fill an edge is painted as)
    // anywhere inside the panel's own edge. The rules between the field, the rows and Clear lie flat.
    let inner = Bounds::new(
        popup.origin + gpui_kit::point(px(1.2), px(1.2)),
        gpui_kit::size(popup.size.width - px(2.4), popup.size.height - px(2.4)),
    );
    let upright = |l: &Painted| {
        inner.contains(&l.bounds.center())
            && l.bounds.size.width <= px(3.0)
            && l.bounds.size.height > px(20.0)
    };
    let frames_inside: Vec<_> = border_lines(cx, win.window)
        .into_iter()
        // The panel's own ground, painted in slices round its corners, is no frame.
        .chain(
            fills(cx, win.window)
                .into_iter()
                .filter(|f| f.color != skin.bg),
        )
        .filter(upright)
        .collect();
    assert!(
        frames_inside.is_empty(),
        "a frame inside the popup: {frames_inside:?} in {popup:?}"
    );
    let field_fill: Vec<_> = fills(cx, win.window)
        .into_iter()
        .filter(|f| {
            f.bounds.size.width >= field.size.width - px(24.0)
                && f.bounds.size.width < popup.size.width - px(4.0)
                && field.contains(&f.bounds.center())
        })
        .collect();
    assert!(
        field_fill.is_empty(),
        "the field has a box of its own: {field_fill:?}"
    );
}

/// The field's caret is a thin line (1 to 2 px) that blinks at the platform's rate while the field has
/// the keyboard; once Down took the keyboard to the rows it is gone and stays gone, and the still window
/// draws no frame (the idle guard of `idle_frames_window.rs`).
///
/// Falsified: with a steady caret (`CursorBlink::steady`) it never goes out; with Down leaving the field
/// focused, the keyboard never reaches the rows.
#[gpui_kit::test]
fn the_field_caret_is_a_thin_line_that_blinks_while_focused_and_stops_when_focus_leaves(
    cx: &mut TestAppContext,
) {
    let mut win = opened(cx);
    assert_eq!(
        focus(cx, &win),
        Some(F::Field),
        "the field has the keyboard"
    );
    win.v.simulate_input("al");
    redraw(cx, &mut win);
    let every = blink_every(cx);
    let lit = carets(cx, &mut win);
    assert_eq!(lit.len(), 1, "one caret: {lit:?}");
    let w = lit[0].bounds.size.width;
    assert!(w >= px(1.0) && w <= px(2.0), "a line 1 to 2 px wide: {w:?}");
    // It blinks: off one interval later, on again the next.
    let mut seen = Vec::new();
    for _ in 0..4 {
        run_clock(cx, every);
        seen.push(!carets(cx, &mut win).is_empty());
    }
    assert!(
        seen.contains(&false) && seen.contains(&true),
        "the caret blinks: {seen:?}"
    );
    // The keyboard leaves the field: no caret, no blink, no frame.
    keys(cx, &mut win, "down");
    assert_eq!(focus(cx, &win), Some(F::Row(0)));
    run_clock(cx, every * 3);
    assert!(carets(cx, &mut win).is_empty(), "no caret off the field");
    run_clock(cx, every * 2);
    let before = frames(cx);
    run_clock(cx, every * 8);
    assert_eq!(frames(cx) - before, 0, "a still window draws nothing");
}

/// Each author row carries a real checkbox, ticked for the authors in the filter; the keyboard: Down from
/// the field to the first row (banded), Up and Down between rows, Space and Enter toggle the focused
/// author and the popup stays, Up on the first row goes back to the field with its text selected, and
/// Enter on Clear drops the filter and closes.
///
/// Falsified: with Space unbound on the rows Bob stays out of the filter; with Up on the first row
/// moving nowhere the field never gets the keyboard back; without the select-all the field's selection
/// is empty.
#[gpui_kit::test]
fn the_keys_move_between_the_field_and_the_rows_and_toggle_the_checkboxes(cx: &mut TestAppContext) {
    let mut win = opened(cx);
    let skin = crate::gesture_common::window_skin(cx);
    let on = |cx: &mut TestAppContext, win: &Win| {
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).author_filter_on())
    };
    let labels = rows(cx, &win);
    assert_eq!(labels.len(), 4, "three authors and Clear: {labels:?}");
    assert!(labels[0].contains("Alice") && labels[1].contains("Bob"));
    assert!(labels[3].contains(gitpoulpi_i18n::msg::author_filter::CLEAR.get()));
    let check_fill = |cx: &mut TestAppContext, win: &mut Win, ix: usize| {
        let b = bounds(win, &format!("author-popup-check-{ix}"));
        fills(cx, win.window)
            .into_iter()
            .rev()
            .find(|f| {
                b.contains(&f.bounds.center())
                    && (f.bounds.size.width - b.size.width).abs() < px(3.0)
                    && (f.bounds.size.height - b.size.height).abs() < px(3.0)
            })
            .map(|f| f.color)
    };
    let unticked = check_fill(cx, &mut win, 1);
    assert!(unticked.is_some(), "a checkbox is drawn on Bob's row");
    assert_ne!(unticked, Some(skin.accent), "unticked");

    keys(cx, &mut win, "down");
    assert_eq!(focus(cx, &win), Some(F::Row(0)), "Down: the first row");
    let banded = bounds(&mut win, "author-popup-row-focused");
    assert_eq!(banded, bounds(&mut win, "author-popup-row-0"));
    keys(cx, &mut win, "down");
    assert_eq!(focus(cx, &win), Some(F::Row(1)));
    assert_eq!(
        bounds(&mut win, "author-popup-row-focused"),
        bounds(&mut win, "author-popup-row-1")
    );
    keys(cx, &mut win, "space");
    assert!(on(cx, &win), "Space put Bob in the filter");
    assert!(rows(cx, &win)[1].starts_with("[x]"), "{:?}", rows(cx, &win));
    assert_eq!(check_fill(cx, &mut win, 1), Some(skin.accent), "ticked");
    assert!(is_open(cx, &win) && focus(cx, &win) == Some(F::Row(1)));
    keys(cx, &mut win, "enter");
    assert!(!on(cx, &win), "Enter took Bob out again");
    assert!(rows(cx, &win)[1].starts_with("[ ]"));
    assert!(is_open(cx, &win), "the popup stays");
    keys(cx, &mut win, "up");
    assert_eq!(focus(cx, &win), Some(F::Row(0)));
    keys(cx, &mut win, "up");
    assert_eq!(focus(cx, &win), Some(F::Field), "Up on the first row");

    // With text typed, Up from the first row selects it all.
    win.v.simulate_input("e");
    redraw(cx, &mut win);
    let query = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_query());
    assert_eq!(query, "e");
    keys(cx, &mut win, "down");
    assert_eq!(focus(cx, &win), Some(F::Row(0)));
    keys(cx, &mut win, "up");
    assert_eq!(focus(cx, &win), Some(F::Field));
    let sel = win.ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).author_popup_field_selection(cx)
    });
    assert_eq!(sel, Some(0..1), "the field's text is selected");
    // Typing replaces the selection, as in any field.
    win.v.simulate_input("bo");
    redraw(cx, &mut win);
    let query = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_query());
    assert_eq!(query, "bo");

    // Enter in the field toggles the first author that matches, as before.
    keys(cx, &mut win, "enter");
    assert!(on(cx, &win), "Enter in the field chose Bob");
    // End reaches Clear; Enter there drops the filter and closes.
    keys(cx, &mut win, "down end");
    let last = rows(cx, &win).len() - 1;
    assert_eq!(focus(cx, &win), Some(F::Row(last)));
    assert!(on_screen(&mut win, "author-popup-clear"));
    keys(cx, &mut win, "enter");
    assert!(
        !on(cx, &win) && !is_open(cx, &win),
        "Clear: no filter, closed"
    );
}

/// A click on a row toggles its checkbox and gives it the keyboard; Esc on a row closes the popup and the
/// filter stays.
#[gpui_kit::test]
fn a_click_toggles_a_row_and_esc_on_a_row_closes(cx: &mut TestAppContext) {
    let mut win = opened(cx);
    let at = bounds(&mut win, "author-popup-row-2").center();
    click_at(cx, &mut win, at, NO_MODS);
    assert!(rows(cx, &win)[2].starts_with("[x]"), "{:?}", rows(cx, &win));
    assert_eq!(focus(cx, &win), Some(F::Row(2)));
    keys(cx, &mut win, "escape");
    assert!(!is_open(cx, &win), "Esc on a row closes");
    let on = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_filter_on());
    assert!(on, "the filter stays");
}
