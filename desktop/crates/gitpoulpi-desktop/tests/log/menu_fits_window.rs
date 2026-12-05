//! A long menu in a short window: the ref pill's menu stays inside the window and scrolls, so its last
//! rows (Copy, Hide in graph, Solo, Create tag) are reachable, as the terminal UI's fit on screen.

use crate::log_audit_common::*;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{px, size, TestAppContext};

#[gpui_kit::test]
fn the_pill_menu_fits_a_short_window_and_scrolls_to_its_last_row(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let mut win = open_drawn(cx, repo, 2);
    // Wide enough for the Ref column (a narrower Log gives it up, as the terminal UI's), short.
    win.v.simulate_resize(size(px(1600.0), px(420.0)));
    redraw(cx, &mut win);
    let at = bounds(&mut win, "log-pill-0").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    let last = rows.iter().rposition(|r| r != "-").unwrap();
    let height = px(420.0);
    let list = bounds(&mut win, "gp-log-menu-rows");
    assert!(
        list.origin.y + list.size.height <= height,
        "the menu ends inside the window: {list:?}"
    );
    let before = bounds(&mut win, &format!("log-menu-row-{last}"));
    assert!(
        before.origin.y + before.size.height > height,
        "the window is short enough that the last row starts below it: {before:?}"
    );
    // Up from the first row wraps to the last, which scrolls into the window.
    press_key(cx, &mut win, "up");
    let row = bounds(&mut win, &format!("log-menu-row-{last}"));
    assert!(
        row.origin.y >= list.origin.y && row.origin.y + row.size.height <= height + px(1.0),
        "the last row {:?} is shown inside {list:?}",
        row
    );
}

/// The real gesture: the mouse wheel over the menu brings its last row in, and the menu's frame (its bottom
/// border included) stays inside the window at every height, the terminal UI's whole frame on screen.
#[gpui_kit::test]
fn the_wheel_scrolls_the_pill_menu_and_its_frame_stays_inside_the_window(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .build();
    // main with its upstream: the pill's longest menu (pull, push, the remote's delete rows).
    let mut win = open_drawn(cx, repo, 2);
    for h in [900.0, 700.0, 420.0] {
        win.v.simulate_resize(size(px(1400.0), px(h)));
        redraw(cx, &mut win);
        let at = bounds(&mut win, "log-pill-0").center();
        right_click_at(cx, &mut win, at);
        let rows = menu_rows(cx, &win).expect("the pill menu opened");
        let last = rows.iter().rposition(|r| r != "-").unwrap();
        let frame = bounds(&mut win, "gp-log-menu");
        assert!(
            frame.origin.y >= px(0.0) && frame.origin.y + frame.size.height <= px(h),
            "at {h}px the menu's frame {frame:?} is inside the window"
        );
        let list = bounds(&mut win, "gp-log-menu-rows");
        for _ in 0..40 {
            win.v.simulate_event(gpui_kit::ScrollEvent {
                position: list.center(),
                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::Point::new(px(0.0), px(-60.0))),
                ..Default::default()
            });
        }
        redraw(cx, &mut win);
        let row = bounds(&mut win, &format!("log-menu-row-{last}"));
        assert!(
            row.origin.y >= list.origin.y
                && row.origin.y + row.size.height <= list.origin.y + list.size.height + px(1.0),
            "at {h}px the wheel shows the last row {row:?} inside {list:?}"
        );
        press_key(cx, &mut win, "escape");
    }
}
