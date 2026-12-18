//! The conflict popup against the terminal UI's: ten file rows at most, the last visible one ending in `...`
//! while more follow, Up / Down / PageUp / PageDown / Home / End scrolling the list, and a scrollbar on its
//! right edge that a drag on its thumb moves. Driven by real keys and mouse events on the headless window.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::dialogs::{self, Choice, Spec};
use gitpoulpi_i18n::msg::conflict_prevention as t;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};

fn linear() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .build()
}

const FILES: usize = 25;

/// The popup of `conflicts.rs` with `FILES` conflicted files.
fn open_popup(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) {
    let mut lines = vec![t::popup_intro("origin/main")];
    lines.extend((0..FILES).map(|i| format!("src/file-{i:02}.rs")));
    cx.update_window(window, |_, w, cx| {
        dialogs::open_buttons_scrolling(
            w,
            cx,
            Spec {
                title: t::POPUP_TITLE.get().to_string(),
                lines,
                choices: vec![
                    Choice::new(t::POPUP_MERGE.get()),
                    Choice::new(t::POPUP_REBASE.get()),
                    Choice::new(t::POPUP_CLOSE.get()),
                ],
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            0,
            10,
            |_, _| {},
            || {},
        );
    })
    .unwrap();
    cx.run_until_parked();
}

fn top(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| dialogs::current(cx))
        .expect("the popup is open")
        .read_with(cx, |d, _| d.scroll_top().expect("a scrolling popup"))
}

/// How many rows the first row has been scrolled up by, read from where it is drawn.
fn scrolled_rows(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> f32 {
    let rows = bounds(cx, window, "choice-rows");
    let first = bounds(cx, window, "choice-row-0");
    (rows.top() - first.top()).as_f32() / gpui_kit::px(20.0).as_f32()
}

#[gpui_kit::test]
fn the_popup_shows_ten_rows_the_last_one_says_more_follow_and_the_keys_scroll_it(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 2);
    open_popup(cx, window);
    // Ten rows tall, whatever the number of files; the last visible one carries the `...` marker.
    let rows = bounds(cx, window, "choice-rows");
    assert_eq!(rows.size.height, gpui_kit::px(200.0));
    assert!(drawn(cx, window, "choice-more"));
    assert_eq!(top(cx), 0);
    // The first button has the focus (Merge), as in the terminal UI.
    let down = |cx: &mut TestAppContext, key: &'static str| press(cx, window, key);
    down(cx, "down");
    down(cx, "down");
    down(cx, "down");
    assert_eq!(top(cx), 3);
    assert_eq!(scrolled_rows(cx, window).round(), 3.0);
    down(cx, "pagedown");
    assert_eq!(top(cx), 13);
    down(cx, "end");
    assert_eq!(top(cx), FILES - 10, "End is the last page");
    assert!(
        !drawn(cx, window, "choice-more"),
        "nothing follows the last page"
    );
    down(cx, "up");
    assert_eq!(top(cx), FILES - 11);
    down(cx, "pageup");
    assert_eq!(top(cx), FILES - 21);
    down(cx, "home");
    assert_eq!(top(cx), 0);
    assert!(drawn(cx, window, "choice-more"));
}

#[gpui_kit::test]
fn a_drag_on_the_scrollbar_thumb_scrolls_the_list_like_the_terminal_uis_bar(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 2);
    open_popup(cx, window);
    let rows = bounds(cx, window, "choice-rows");
    // The bar shows once the list has been scrolled (the wheel here, as under a real mouse); it rides the
    // list's right edge and its thumb starts near the top.
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_event(gpui_kit::ScrollEvent {
            position: rows.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::Point::new(
                gpui_kit::px(0.0),
                gpui_kit::px(-5.0),
            )),
            ..Default::default()
        });
        v.run_until_parked();
    }
    settle(cx, window);
    let before = top(cx);
    let wheel = scrolled_rows(cx, window);
    assert!(wheel > 0.0, "the wheel scrolled the list ({wheel} rows)");
    let thumb = gpui_kit::Point::new(
        rows.right() - gpui_kit::px(10.0),
        rows.top() + gpui_kit::px(30.0),
    );
    let to = gpui_kit::Point::new(thumb.x, rows.bottom() - gpui_kit::px(5.0));
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(thumb, None, gpui_kit::Modifiers::default());
    }
    settle(cx, window);
    let m = gpui_kit::Modifiers::default();
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_down(thumb, gpui_kit::MouseButton::Left, m);
    }
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = gpui_kit::Point::new(thumb.x, thumb.y + (to.y - thumb.y) * t);
        {
            let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
            v.simulate_mouse_move(p, gpui_kit::MouseButton::Left, m);
        }
    }
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_up(to, gpui_kit::MouseButton::Left, m);
    }
    cx.run_until_parked();
    assert!(
        top(cx) > before + 3,
        "dragging the thumb down scrolled the list (top {} from {before}, {} rows)",
        top(cx),
        scrolled_rows(cx, window)
    );
}

#[gpui_kit::test]
fn a_short_list_has_no_scrolling_and_no_marker(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 2);
    cx.update_window(window, |_, w, cx| {
        dialogs::open_buttons_scrolling(
            w,
            cx,
            Spec {
                title: t::POPUP_TITLE.get().to_string(),
                lines: vec![
                    t::popup_intro("origin/main"),
                    "a.txt".to_string(),
                    "b.txt".to_string(),
                ],
                choices: vec![Choice::new(t::POPUP_CLOSE.get())],
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            0,
            10,
            |_, _| {},
            || {},
        );
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        bounds(cx, window, "choice-rows").size.height,
        gpui_kit::px(40.0),
        "as tall as its rows"
    );
    assert!(!drawn(cx, window, "choice-more"));
    press(cx, window, "down");
    assert_eq!(top(cx), 0);
}

#[gpui_kit::test]
fn dragging_the_title_bar_moves_the_popup_like_the_terminal_uis_movable_window(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{px, Point};
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 2);
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
        v.run_until_parked();
    }
    open_popup(cx, window);
    crate::gesture_common::let_transition_end(cx, window);
    let before = bounds(cx, window, "dialog-0");
    let bar = bounds(cx, window, "dialog-bar-conflict_popup");
    // The strip lies inside the popup's one pixel border, along its top.
    assert!((bar.left() - before.left()).abs() <= gpui_kit::px(2.0));
    assert!((bar.top() - before.top()).abs() <= gpui_kit::px(2.0));
    let from = Point::new(bar.left() + px(60.0), bar.top() + px(12.0));
    let to = Point::new(from.x - px(140.0), from.y + px(90.0));
    drag(cx, window, from, to);
    let after = bounds(cx, window, "dialog-0");
    assert_eq!(after.size, before.size, "moving never resizes");
    assert_eq!(after.left(), before.left() - px(140.0));
    assert_eq!(after.top(), before.top() + px(90.0));
    // The popup still works where it was put: the keys scroll it.
    press(cx, window, "down");
    assert_eq!(top(cx), 1);
    // A press outside the title bar (a row) moves nothing.
    let rows = bounds(cx, window, "choice-rows");
    drag(
        cx,
        window,
        rows.center(),
        Point::new(rows.center().x + px(50.0), rows.center().y + px(50.0)),
    );
    assert_eq!(bounds(cx, window, "dialog-0").origin, after.origin);
    // A drag that ends outside the window keeps the popup inside it.
    let bar = bounds(cx, window, "dialog-bar-conflict_popup");
    drag(
        cx,
        window,
        Point::new(bar.left() + px(60.0), bar.top() + px(12.0)),
        Point::new(px(-900.0), px(-900.0)),
    );
    let corner = bounds(cx, window, "dialog-0");
    assert!(
        corner.left() >= px(0.0) && corner.top() >= px(0.0),
        "{corner:?} {after:?}"
    );
}
