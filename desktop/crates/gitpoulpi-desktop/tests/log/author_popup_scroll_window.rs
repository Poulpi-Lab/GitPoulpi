//! The Log's author filter popup with more authors than it has room for: its list scrolls under the
//! wheel and its scrollbar, the keys keep the selected row in view, and in a short window the popup
//! stays inside the window with a shorter list that still reaches every author.

use crate::log_audit_common::{bounds, click_at, redraw, Win, NO_MODS};
use gitpoulpi_desktop::panels::log::AuthorPopupFocus as F;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AppContext as _, Bounds, Pixels, Point, TestAppContext};

const AUTHORS: usize = 60;

/// One commit by each of 60 authors.
fn many_authors() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap();
    for i in 0..AUTHORS {
        b = b
            .config("user.name", &format!("Author {i:02}"))
            .unwrap()
            .config("user.email", &format!("author{i:02}@example.org"))
            .unwrap()
            .commit(&format!("commit {i}"))
            .unwrap();
    }
    b.build()
}

/// The window on the fixture (resized to `size` first when given), the popup opened by a click on the
/// Author header's funnel.
fn opened(cx: &mut TestAppContext, size: Option<(f32, f32)>) -> Win {
    let mut win = crate::log_audit_common::open_drawn(cx, many_authors(), 6);
    if let Some((w, h)) = size {
        win.v.simulate_resize(gpui_kit::size(px(w), px(h)));
    }
    cx.update_window(win.window, |_, w, _| w.activate_window())
        .unwrap();
    redraw(cx, &mut win);
    wait_authors(cx, &win);
    let funnel = bounds(&mut win, "author-funnel");
    click_at(cx, &mut win, funnel.center(), NO_MODS);
    let rows = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_rows());
    assert_eq!(rows.len(), AUTHORS + 1, "every author and Clear: {rows:?}");
    win
}

/// Every commit is in the Log, so every author is offered.
fn wait_authors(cx: &mut TestAppContext, win: &Win) {
    crate::commit_ops_common::wait_until(cx, "every commit loaded", |cx| {
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= AUTHORS
    });
}

/// The author rows whose whole height lies inside the list's box.
fn visible(win: &mut Win) -> Vec<usize> {
    let list = bounds(win, "author-popup-rows");
    (0..AUTHORS)
        .filter(|ix| {
            let b = bounds(win, &format!("author-popup-row-{ix}"));
            b.top() >= list.top() - px(0.5) && b.bottom() <= list.bottom() + px(0.5)
        })
        .collect()
}

fn wheel(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>, dy: f32) {
    win.v.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: gpui_kit::ScrollDelta::Pixels(Point::new(px(0.0), px(dy))),
        ..Default::default()
    });
    redraw(cx, win);
}

fn keys(cx: &mut TestAppContext, win: &mut Win, keys: &str) {
    win.v.simulate_keystrokes(keys);
    redraw(cx, win);
}

fn focus(cx: &mut TestAppContext, win: &Win) -> Option<F> {
    let ws = win.ws.clone();
    cx.update_window(win.window, |_, w, cx| {
        ws.read(cx).log.read(cx).author_popup_focus(w, cx)
    })
    .unwrap()
}

fn viewport(cx: &mut TestAppContext, win: &Win) -> Bounds<Pixels> {
    let size = cx
        .update_window(win.window, |_, w, _| w.viewport_size())
        .unwrap();
    Bounds::new(Point::new(px(0.0), px(0.0)), size)
}

/// The wheel over the list scrolls it down to the last author and back up to the first; the list shows
/// ten rows at once, and a scrollbar thumb rides its right edge and follows.
///
/// Falsified: with the list cut to the rows of its first screen again (no scroll), the wheel leaves the
/// last author out of reach.
#[gpui_kit::test]
fn the_wheel_scrolls_the_author_list_to_its_end_and_back(cx: &mut TestAppContext) {
    let mut win = opened(cx, None);
    let first = visible(&mut win);
    assert_eq!(first, (0..10).collect::<Vec<_>>(), "ten rows at once");
    let list = bounds(&mut win, "author-popup-rows");
    let skin = crate::gesture_common::window_skin(cx);
    let not = [skin.bg, skin.hover, skin.selection, skin.border];
    let fills = crate::gesture_common::fills(cx, win.window);
    let thumb_top = crate::gesture_common::scroll_thumb(&fills, list, &not);
    for _ in 0..40 {
        wheel(cx, &mut win, list.center(), -600.0);
        if visible(&mut win).contains(&(AUTHORS - 1)) {
            break;
        }
    }
    let end = visible(&mut win);
    assert!(
        end.contains(&(AUTHORS - 1)),
        "the wheel reaches the last author: {end:?}"
    );
    assert_eq!(end.len(), 10, "still ten rows: {end:?}");
    let fills = crate::gesture_common::fills(cx, win.window);
    let thumb_end = crate::gesture_common::scroll_thumb(&fills, list, &not)
        .expect("a scrollbar thumb on the list's right edge");
    if let Some(top) = thumb_top {
        assert!(
            thumb_end.top() > top.top(),
            "the thumb follows: {top:?} -> {thumb_end:?}"
        );
    }
    for _ in 0..40 {
        wheel(cx, &mut win, list.center(), 600.0);
        if visible(&mut win).contains(&0) {
            break;
        }
    }
    assert!(visible(&mut win).contains(&0), "back to the first author");
    // A click on a row the wheel brought into view toggles that author.
    for _ in 0..40 {
        wheel(cx, &mut win, list.center(), -120.0);
        if visible(&mut win).contains(&45) {
            break;
        }
    }
    let at = bounds(&mut win, "author-popup-row-45").center();
    click_at(cx, &mut win, at, NO_MODS);
    let rows = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_rows());
    assert!(rows[45].starts_with("[x]"), "{:?}", rows[45]);
}

/// A drag on the scrollbar's thumb scrolls the list.
#[gpui_kit::test]
fn a_drag_on_the_author_lists_scrollbar_scrolls_it(cx: &mut TestAppContext) {
    let mut win = opened(cx, None);
    let list = bounds(&mut win, "author-popup-rows");
    // The thumb shows under the pointer: hover the list first.
    win.v.simulate_mouse_move(list.center(), None, NO_MODS);
    redraw(cx, &mut win);
    let skin = crate::gesture_common::window_skin(cx);
    let not = [skin.bg, skin.hover, skin.selection, skin.border];
    let fills = crate::gesture_common::fills(cx, win.window);
    let thumb = crate::gesture_common::scroll_thumb(&fills, list, &not)
        .expect("a scrollbar thumb while the list overflows");
    let from = thumb.center();
    let to = Point::new(from.x, list.bottom() - px(2.0));
    win.v.simulate_mouse_move(from, None, NO_MODS);
    win.v
        .simulate_mouse_down(from, gpui_kit::MouseButton::Left, NO_MODS);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = Point::new(from.x, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, gpui_kit::MouseButton::Left, NO_MODS);
    }
    win.v
        .simulate_mouse_up(to, gpui_kit::MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    let shown = visible(&mut win);
    assert!(
        shown.contains(&(AUTHORS - 1)),
        "the drag took the list to its end: {shown:?}"
    );
}

/// Down, PageDown, End and Home keep the row that has the keyboard inside the list on screen.
///
/// Falsified: without the scroll to the selected row, the row the keys reach is below the list.
#[gpui_kit::test]
fn the_keys_keep_the_selected_author_in_view(cx: &mut TestAppContext) {
    let mut win = opened(cx, None);
    keys(cx, &mut win, "down");
    assert_eq!(focus(cx, &win), Some(F::Row(0)));
    for _ in 0..14 {
        keys(cx, &mut win, "down");
    }
    assert_eq!(focus(cx, &win), Some(F::Row(14)));
    assert!(visible(&mut win).contains(&14), "{:?}", visible(&mut win));
    keys(cx, &mut win, "pagedown");
    keys(cx, &mut win, "pagedown");
    assert_eq!(focus(cx, &win), Some(F::Row(34)));
    assert!(visible(&mut win).contains(&34), "{:?}", visible(&mut win));
    keys(cx, &mut win, "end");
    // End is Clear, below the list; the list shows its last authors.
    assert_eq!(focus(cx, &win), Some(F::Row(AUTHORS)));
    keys(cx, &mut win, "up");
    assert!(
        visible(&mut win).contains(&(AUTHORS - 1)),
        "{:?}",
        visible(&mut win)
    );
    keys(cx, &mut win, "home");
    assert_eq!(focus(cx, &win), Some(F::Row(0)));
    assert!(visible(&mut win).contains(&0), "{:?}", visible(&mut win));
}

/// In a short window the popup stays inside it: its list is shorter, still scrolls to the last author,
/// and the Clear row and the hint stay on screen.
///
/// Falsified: with the list always ten rows tall, the popup runs past the window's bottom.
#[gpui_kit::test]
fn in_a_short_window_the_popup_fits_and_its_list_still_scrolls(cx: &mut TestAppContext) {
    let mut win = opened(cx, Some((900.0, 300.0)));
    let view = viewport(cx, &win);
    let popup = bounds(&mut win, "author-popup");
    assert!(
        popup.top() >= view.top() && popup.bottom() <= view.bottom(),
        "the popup {popup:?} fits the window {view:?}"
    );
    for sel in ["author-popup-clear", "author-popup-hint"] {
        let b = bounds(&mut win, sel);
        assert!(b.bottom() <= view.bottom(), "{sel} {b:?} on screen");
    }
    let shown = visible(&mut win);
    assert!(
        !shown.is_empty() && shown.len() < 10,
        "fewer rows: {shown:?}"
    );
    let list = bounds(&mut win, "author-popup-rows");
    for _ in 0..80 {
        wheel(cx, &mut win, list.center(), -600.0);
        if visible(&mut win).contains(&(AUTHORS - 1)) {
            break;
        }
    }
    assert!(
        visible(&mut win).contains(&(AUTHORS - 1)),
        "{:?}",
        visible(&mut win)
    );
}
