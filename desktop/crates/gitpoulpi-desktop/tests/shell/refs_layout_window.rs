//! The Refs pane's stacked sections: draggable splitters between them, and a small window where the
//! last section is still reachable (the stack scrolls, and the keyboard brings a section into view).

use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gpui_kit::AppContext as _;
use gpui_kit::{
    point, px, size, AnyWindowHandle, Bounds, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext,
};

fn crowded() -> gitpoulpi_testkit::FixtureRepo {
    let repo = repo();
    for i in 0..8 {
        repo.git(&["branch", &format!("b{i}")]);
        repo.git(&["tag", &format!("t{i}")]);
    }
    dirty(&repo);
    repo.git(&["stash"]);
    repo
}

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

fn bounds(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &'static str,
) -> Option<Bounds<Pixels>> {
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn headers(cx: &mut TestAppContext, window: AnyWindowHandle) -> usize {
    (0..8)
        .take_while(|i| {
            let id: &'static str = Box::leak(format!("sec-head-{i}").into_boxed_str());
            bounds(cx, window, id).is_some()
        })
        .count()
}

fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.top() >= outer.top() - px(0.5) && inner.bottom() <= outer.bottom() + px(0.5)
}

#[gpui_kit::test]
fn in_a_small_window_the_stack_scrolls_and_the_last_section_is_reachable(cx: &mut TestAppContext) {
    let repo = crowded();
    let (window, ws) = open(cx, &repo);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(380.0)));
    draw(cx, window);
    let n = headers(cx, window);
    assert!(n >= 4, "the sections are drawn: {n}");
    let stack = bounds(cx, window, "refs-sections").expect("the stack is drawn");
    let last: &'static str = Box::leak(format!("sec-head-{}", n - 1).into_boxed_str());
    let first = bounds(cx, window, last).unwrap();
    assert!(
        !inside(first, stack),
        "the last section starts below the visible area: {first:?} in {stack:?}"
    );

    // The wheel over the stack scrolls it.
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(ScrollEvent {
        position: stack.center(),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-2000.0))),
        ..Default::default()
    });
    draw(cx, window);
    let after = bounds(cx, window, last).unwrap();
    assert!(
        after.top() < first.top() - px(50.0),
        "the wheel scrolled the stack: {first:?} -> {after:?}"
    );

    // The keyboard: from the top again, Next section cycles to the last section and shows it.
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(ScrollEvent {
        position: stack.center(),
        delta: ScrollDelta::Pixels(point(px(0.0), px(5000.0))),
        ..Default::default()
    });
    draw(cx, window);
    assert!(!inside(bounds(cx, window, last).unwrap(), stack));
    ws.update(cx, |ws, cx| {
        ws.refs
            .update(cx, |r, cx| r.focus_section(SectionKind::Tags, cx))
    });
    draw(cx, window);
    let stashes = ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_target());
    assert!(stashes.is_some(), "a tag row is selected");
    let head = bounds(cx, window, last).unwrap();
    assert!(
        inside(head, stack) || head.top() < stack.bottom(),
        "the keyboard scrolled the pane to the stash section: {head:?} in {stack:?}"
    );
}

#[gpui_kit::test]
fn dragging_a_splitter_resizes_the_section_above_it_a_row_at_a_time(cx: &mut TestAppContext) {
    let repo = crowded();
    let (window, ws) = open(cx, &repo);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(900.0)));
    draw(cx, window);
    let before = ws.read_with(cx, |ws, cx| {
        ws.refs.read(cx).section_rows_shown(SectionKind::Local)
    });
    let split = bounds(cx, window, "sec-split-0").expect("a splitter under the first section");
    let from = split.center();
    let none = Modifiers::default();
    let sim = |cx: &mut TestAppContext, e: &dyn Fn() -> Box<dyn FnOnce(&mut VisualTestContext)>| {
        let mut v = VisualTestContext::from_window(window, cx);
        e()(&mut v);
        v.run_until_parked();
    };
    let _ = sim;
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(MouseDownEvent {
        position: from,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    for dy in [10.0, 30.0, 48.0] {
        v.simulate_event(MouseMoveEvent {
            position: Point::new(from.x, from.y + px(dy)),
            modifiers: none,
            pressed_button: Some(MouseButton::Left),
        });
    }
    v.simulate_event(MouseUpEvent {
        position: Point::new(from.x, from.y + px(48.0)),
        modifiers: none,
        button: MouseButton::Left,
        click_count: 1,
    });
    draw(cx, window);
    let grown = ws.read_with(cx, |ws, cx| {
        ws.refs.read(cx).section_rows_shown(SectionKind::Local)
    });
    assert_eq!(grown, before + 2, "48 px is two rows: {before} -> {grown}");
    assert!(!ws.read_with(cx, |ws, cx| ws.refs.read(cx).is_splitting()));

    // Dragged far up: one row at least, no panic.
    let split = bounds(cx, window, "sec-split-0").unwrap();
    let top = bounds(cx, window, "refs-sections").unwrap().top();
    let from = split.center();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(MouseDownEvent {
        position: from,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    v.simulate_event(MouseMoveEvent {
        position: Point::new(from.x, top),
        modifiers: none,
        pressed_button: Some(MouseButton::Left),
    });
    v.simulate_event(MouseUpEvent {
        position: Point::new(from.x, top),
        modifiers: none,
        button: MouseButton::Left,
        click_count: 1,
    });
    draw(cx, window);
    let least = ws.read_with(cx, |ws, cx| {
        ws.refs.read(cx).section_rows_shown(SectionKind::Local)
    });
    assert_eq!(least, 1);
}

/// da9260755: the keyboard section resize starts from the height the section is drawn at, so `Ctrl+N -`
/// and `Ctrl+N +` move it by one row whether the hint is waited for or not, and nothing jumps once the
/// hint is gone. A section with far more rows than it shows (its automatic height is capped) used to start
/// from its row count and jump to it.
#[gpui_kit::test]
fn ctrl_n_minus_and_plus_move_a_capped_section_by_one_drawn_row(cx: &mut TestAppContext) {
    let repo = repo();
    for i in 0..30 {
        repo.git(&["branch", &format!("feature-{i:02}")]);
    }
    let (window, ws) = open(cx, &repo);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1920.0), px(1200.0)));
    draw(cx, window);
    run(cx, window, "palette.focus_refs_section_local");
    draw(cx, window);
    let shown = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).section_rows_shown(SectionKind::Local)
        })
    };
    let rows_drawn = |cx: &mut TestAppContext| {
        // The whole rows of the list, which fills the body (the sizes keep an 8 px strip under them).
        let list = bounds(cx, window, "sec-list-0").expect("the Local list is drawn");
        (((list.size.height.as_f32() - 8.0) / 24.0) + 1e-3).floor() as u16
    };
    let start = shown(cx);
    assert!(start >= 5, "{start}");
    // Hint waited for (drawn), then `-`.
    press(cx, window, "ctrl-n");
    draw(cx, window);
    press(cx, window, "-");
    draw(cx, window);
    assert_eq!(shown(cx), start - 1, "one row less from the drawn height");
    assert_eq!(rows_drawn(cx), start - 1, "and drawn so");
    // Straight after the prefix (no frame between), `+` gives the row back.
    press(cx, window, "ctrl-n +");
    draw(cx, window);
    assert_eq!(shown(cx), start);
    assert_eq!(rows_drawn(cx), start);
}

/// A drag with the real mouse on the line under section `i`, by `dy` pixels, in a few steps.
fn drag_line(cx: &mut TestAppContext, window: AnyWindowHandle, i: usize, dy: f32) {
    let id: &'static str = Box::leak(format!("sec-split-{i}").into_boxed_str());
    let from = bounds(cx, window, id).expect("a splitter").center();
    let none = Modifiers::default();
    let to = Point::new(from.x, from.y + px(dy));
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(MouseMoveEvent {
        position: from,
        modifiers: none,
        pressed_button: None,
    });
    v.simulate_event(MouseDownEvent {
        position: from,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    for step in 1..=5 {
        let t = step as f32 / 5.0;
        v.simulate_event(MouseMoveEvent {
            position: Point::new(from.x, from.y + px(dy * t)),
            modifiers: none,
            pressed_button: Some(MouseButton::Left),
        });
        v.run_until_parked();
    }
    v.simulate_event(MouseUpEvent {
        position: to,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 1,
    });
    v.run_until_parked();
    draw(cx, window);
}

/// LOCAL (shortened: it holds more rows than it shows) uses its whole body for rows: its list fills the
/// body to its bottom edge and a row is drawn there, with no blank band under the rows.
fn assert_local_fills(cx: &mut TestAppContext, window: AnyWindowHandle, what: &str) {
    let body = bounds(cx, window, "sec-body-0").expect("LOCAL's body");
    let list = bounds(cx, window, "sec-list-0").expect("LOCAL's list");
    assert!(
        (list.bottom() - body.bottom()).abs() <= px(0.5)
            && (list.top() - body.top()).abs() <= px(0.5),
        "{what}: the list fills the body: {list:?} in {body:?}"
    );
    let rows: Vec<Bounds<Pixels>> = (0..16)
        .filter_map(|ix| {
            let id: &'static str =
                Box::leak(format!("ref-row-{}", 1_000_000 + ix).into_boxed_str());
            bounds(cx, window, id)
        })
        .collect();
    assert!(rows.len() >= 2, "{what}: LOCAL draws rows: {}", rows.len());
    let lowest = rows
        .iter()
        .map(|r| r.bottom())
        .fold(px(f32::MIN), |a, b| a.max(b));
    assert!(
        lowest >= body.bottom() - px(0.5),
        "{what}: rows reach the body's bottom edge, no blank band: lowest row ends at {lowest:?}, \
         body {body:?}"
    );
}

/// A shortened section fills its whole height with rows at any size: at 960 x 700, after drags of the lines
/// under it and under the next section to sizes that are not whole rows, and after the window is resized.
/// The rows used to be cut to whole rows of the height measured on the frame before, over a bottom strip:
/// a blank band (and a sliver of the next row in that strip) stayed under them.
///
/// Falsified: the list cut back to whole rows of the measured body (`rows.rs`) leaves a band under the rows
/// after the 37 px drag (red).
#[gpui_kit::test]
fn a_shortened_section_fills_its_whole_height_with_rows(cx: &mut TestAppContext) {
    let repo = crowded();
    let (window, ws) = open(cx, &repo);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(960.0), px(700.0)));
    draw(cx, window);
    draw(cx, window);
    let total = ws.read_with(cx, |ws, cx| {
        ws.refs.read(cx).row_labels(SectionKind::Local).len()
    });
    assert!(
        ws.read_with(cx, |ws, cx| ws
            .refs
            .read(cx)
            .section_rows_shown(SectionKind::Local))
            < total as u16,
        "LOCAL is shortened"
    );
    assert_local_fills(cx, window, "at 960 x 700");
    drag_line(cx, window, 0, -37.0);
    assert_local_fills(cx, window, "after a 37 px drag up");
    drag_line(cx, window, 0, 13.0);
    assert_local_fills(cx, window, "after a 13 px drag down");
    if bounds(cx, window, "sec-split-1").is_some() {
        drag_line(cx, window, 1, 29.0);
        assert_local_fills(cx, window, "after a drag of the next line");
    }
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(960.0), px(661.0)));
    draw(cx, window);
    assert_local_fills(cx, window, "after the window is resized to 661");
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(960.0), px(733.0)));
    draw(cx, window);
    assert_local_fills(cx, window, "after the window is resized to 733");
}
