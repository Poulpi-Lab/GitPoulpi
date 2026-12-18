//! The title bar's "Open in" button driven by real presses: every press on it is spent by the button (on
//! Windows a press the bar receives is the system caption's, whose move loop swallows the release, so the
//! list never opened), the pointing hand covers it, a press while the list is open closes it, and a long list
//! has the terminal UI's search line.

use crate::gesture_common::{bounds, click_at, drawn, settle, wide_for};
use crate::refs_ops_common::press;
use crate::tabs_common::*;
use gpui_kit::AppContext as _;

use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput,
    Point, TestAppContext, VisualTestContext,
};

/// The window on a repository, with `config` as its `config.toml`, wide enough for the button.
fn with_config(cx: &mut TestAppContext, config: &str) -> Win {
    let repo = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("config.toml"), config).unwrap();
    // Room for the whole path and the button, however long the temp folder makes the fixture's path.
    let width = wide_for(repo.root(), 1600.0);
    let w = open_on_in(cx, repo.root(), dir).keeping(repo);
    let v = VisualTestContext::from_window(w.window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(900.0)));
    v.run_until_parked();
    settle(cx, w.window);
    w
}

/// `n` entries that never run (the tests pick Configure or close the list).
fn entries(n: usize) -> String {
    (0..n)
        .map(|i| {
            format!("[[ui.open_in]]\nlabel = \"Tool {i}\"\ncommand = \"tool-{i} ${{cwd}}\"\n\n")
        })
        .collect()
}

fn list_open(cx: &mut TestAppContext, w: &Win) -> bool {
    w.shell.read_with(cx, |s, _| s.open_in_combo().is_some())
}

/// A left press at `at` sent through the window as the platform sends it: whether a handler took it (the
/// Windows platform hands a press nobody took on the caption to the system, which starts moving the window).
fn press_taken(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) -> bool {
    let mut taken = false;
    cx.update_window(window, |_, w, cx| {
        let result = w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        taken = !result.propagate;
    })
    .unwrap();
    cx.run_until_parked();
    taken
}

fn release(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: at,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, window);
}

#[gpui_kit::test]
fn every_press_on_the_open_in_button_is_the_buttons_and_opens_the_list(cx: &mut TestAppContext) {
    let w = with_config(cx, &entries(3));
    let button = bounds(cx, w.window, "title-open-in");
    // Its left padding, its label, its arrow: wherever the pointer is on it.
    for x in [
        button.left() + gpui_kit::px(3.0),
        button.center().x,
        button.right() - gpui_kit::px(3.0),
    ] {
        let at = Point::new(x, button.center().y);
        assert!(!list_open(cx, &w), "closed before the press");
        assert!(
            press_taken(cx, w.window, at),
            "the press at {at:?} is taken by the button, not left to the bar (the window's caption)"
        );
        release(cx, w.window, at);
        assert!(list_open(cx, &w), "the press at {at:?} opened the list");
        assert!(drawn(cx, w.window, "open-in-list"));
        press(cx, w.window, "escape");
        settle(cx, w.window);
    }
}

#[gpui_kit::test]
fn the_pointing_hand_covers_the_open_in_button(cx: &mut TestAppContext) {
    let w = with_config(cx, &entries(3));
    let button = bounds(cx, w.window, "title-open-in");
    let hand = bounds(cx, w.window, "title-open-in-hand");
    let inner = gpui_kit::Bounds::new(
        button.origin + Point::new(gpui_kit::px(2.0), gpui_kit::px(2.0)),
        gpui_kit::size(
            button.size.width - gpui_kit::px(4.0),
            button.size.height - gpui_kit::px(4.0),
        ),
    );
    assert!(
        hand.contains(&inner.origin) && hand.contains(&inner.bottom_right()),
        "the hand's layer {hand:?} covers the button {button:?}"
    );
}

#[gpui_kit::test]
fn a_press_on_the_button_while_the_list_is_open_closes_it(cx: &mut TestAppContext) {
    let w = with_config(cx, &entries(3));
    let at = crate::gesture_common::centre(cx, w.window, "title-open-in");
    click_at(cx, w.window, at, Modifiers::default());
    settle(cx, w.window);
    assert!(list_open(cx, &w));
    click_at(cx, w.window, at, Modifiers::default());
    settle(cx, w.window);
    assert!(
        !list_open(cx, &w),
        "the second press closed the list and did not open it again"
    );
}

#[gpui_kit::test]
fn a_long_open_in_list_has_a_search_line_that_typing_narrows(cx: &mut TestAppContext) {
    // Nine entries and Configure: longer than the combobox's seven rows, so searchable (the terminal UI's
    // `Combo::searchable`).
    let w = with_config(cx, &entries(9));
    let at = crate::gesture_common::centre(cx, w.window, "title-open-in");
    click_at(cx, w.window, at, Modifiers::default());
    settle(cx, w.window);
    let list = w
        .shell
        .read_with(cx, |s, _| s.open_in_combo().cloned())
        .expect("the list is open");
    assert!(list.read_with(cx, |l, _| l.searchable()), "a search line");
    for key in ["c", "o", "n", "f"] {
        press(cx, w.window, key);
    }
    settle(cx, w.window);
    assert!(drawn(cx, w.window, "open-in-row-0"));
    assert!(
        !drawn(cx, w.window, "open-in-row-1"),
        "only Configure is left"
    );
    press(cx, w.window, "enter");
    settle(cx, w.window);
    let page = cx
        .update(|cx| gitpoulpi_desktop::settings::current(cx))
        .map(|v| v.read_with(cx, |v, _| v.page()));
    assert_eq!(page, Some(gitpoulpi_app::settings::Page::OpenIn));
}

#[gpui_kit::test]
fn a_short_open_in_list_has_no_search_line(cx: &mut TestAppContext) {
    let w = with_config(cx, &entries(3));
    let at = crate::gesture_common::centre(cx, w.window, "title-open-in");
    click_at(cx, w.window, at, Modifiers::default());
    settle(cx, w.window);
    let list = w
        .shell
        .read_with(cx, |s, _| s.open_in_combo().cloned())
        .expect("the list is open");
    assert!(!list.read_with(cx, |l, _| l.searchable()));
}

/// The list keeps the menus' room under its last row (`MENU_PAD_Y`, as the ref and commit menus' `py`):
/// the last row does not touch the list's bottom edge.
///
/// Falsified: without `with_menu_pad` the last row ends one border width above the list's edge.
#[gpui_kit::test]
fn the_open_in_list_keeps_the_menus_room_under_its_last_row(cx: &mut TestAppContext) {
    let w = with_config(cx, &entries(3));
    let at = crate::gesture_common::centre(cx, w.window, "title-open-in");
    click_at(cx, w.window, at, Modifiers::default());
    settle(cx, w.window);
    let last = (0..)
        .take_while(|n| drawn(cx, w.window, &format!("open-in-row-{n}")))
        .last()
        .expect("the list has rows");
    let row = bounds(cx, w.window, &format!("open-in-row-{last}"));
    let list = bounds(cx, w.window, "open-in-list");
    let room = list.bottom() - row.bottom();
    let want = gpui_kit::px(gitpoulpi_desktop::combo_popup::MENU_PAD_Y);
    assert!(
        room >= want,
        "{room:?} under the last row, the menus keep {want:?}"
    );
}
