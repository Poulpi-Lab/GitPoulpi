//! Long messages in the Activity Log, with real keys and a real wheel, at 100 % and 200 % zoom: an open
//! entry's details wrap over as many lines as they need inside the list (a word longer than the list breaks
//! at its edge), a collapsed row stays one line ending in an ellipsis and scrolls sideways (Left / Right, a
//! sideways wheel, Shift + the wheel, a touchpad swipe) up to where its end shows, on both tabs, and the
//! list scrolls vertically to an open entry's Copy button. Fixture repositories, fixture messages and a
//! temporary config directory.

use crate::activity_common::*;
use crate::commit_ops_common::press;
use crate::gesture_common::{bounds, drawn, hover_at, settle, windows_side_wheel};
use crate::refs_ops_common::{open_in, repo, run, wait_until};

use gitpoulpi_desktop::panels::activity::log_model::LogTab;
use gitpoulpi_desktop::panels::activity::ActivityView;
use gitpoulpi_desktop::util::select_text::{forget_painted, painted, Painted};
use gitpoulpi_log::Level;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{
    point, px, size, AnyWindowHandle, Bounds, Entity, Modifiers, Pixels, Point, ScrollDelta,
    TestAppContext, VisualTestContext,
};

const TITLE: &str = "AI request failed";

/// A token with nowhere to break, longer than the list is wide at any zoom.
fn fingerprint() -> String {
    "0123456789abcdef".repeat(12)
}

/// A several-hundred-character failure message: words, a long unbreakable token and a long path.
fn long_message() -> String {
    format!(
        "The provider refused the request after 3 attempts: it answered 400 Bad Request because the \
         prompt was larger than the context window allows for this model; the request id was \
         req-example-0001 and the key fingerprint is {} while the diff came from \
         /work/example/src/some/deeply/nested/module/file_with_a_rather_long_name.rs, so nothing was \
         kept. Try a smaller selection, or pick another model.",
        fingerprint()
    )
}

/// A fixture window at `zoom` percent, 1280 x `height` logical pixels, with the long failure in the feed
/// (and in the application log) and the Activity Log open on the Git operations tab. Returns the
/// failure's index in the list too.
fn setup(
    cx: &mut TestAppContext,
    zoom: u32,
    height: f32,
    fillers: usize,
) -> (AnyWindowHandle, Entity<ActivityView>, usize, FixtureRepo) {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let logger = gitpoulpi_log::init(gitpoulpi_log::Options {
        dir: Some(dir.path().to_path_buf()),
        level: Level::Trace,
        retention_days: 3,
        max_file_bytes: 1 << 20,
        process: "desktop",
    });
    std::mem::forget(dir);
    logger.set_level(Level::Trace);
    let repo = repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nfetch_on_tab_open = false\n",
    )
    .unwrap();
    std::fs::write(
        prefs.path().join("desktop.toml"),
        format!("[ui]\nzoom_percent = {zoom}\n"),
    )
    .unwrap();
    let (window, ws) = open_in(cx, &repo, prefs.path());
    std::mem::forget(prefs);
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(size(px(1280.0), px(height)));
    v.run_until_parked();
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::zoom::percent(cx)),
        zoom,
        "the fixture's zoom"
    );
    let host = ws.read_with(cx, |ws, _| ws.backend().host());
    host.note_problem(TITLE.to_string(), long_message(), repo.root());
    for n in 0..fillers {
        host.note_warning(format!("fixture warning {n}"), repo.root());
    }
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    settle(cx, window);
    let i = view
        .read_with(cx, |v, _| v.git.iter().position(|e| e.title == TITLE))
        .expect("the long failure is listed");
    (window, view, i, repo)
}

/// Moves the selection to entry `i` with the Down key, from the top.
fn select_with_keys(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    view: &Entity<ActivityView>,
    i: usize,
) {
    press(cx, window, "home");
    for _ in 0..i {
        press(cx, window, "down");
    }
    assert_eq!(view.read_with(cx, |v, _| v.selected), i);
}

/// The id of the selectable run of list row `row`.
fn text_id(row: usize) -> String {
    format!("activity-text-{row}")
}

fn list_bounds(cx: &mut TestAppContext, window: AnyWindowHandle) -> Bounds<Pixels> {
    bounds(cx, window, "activity-lines")
}

/// The run of list row `row` as painted by a fresh frame.
fn row_run(cx: &mut TestAppContext, window: AnyWindowHandle, row: usize) -> Option<Painted> {
    forget_painted();
    settle(cx, window);
    painted(&text_id(row))
}

fn hscroll(cx: &mut TestAppContext, view: &Entity<ActivityView>) -> f32 {
    view.read_with(cx, |v, _| v.hscroll)
}

fn hmax(cx: &mut TestAppContext, view: &Entity<ActivityView>) -> f32 {
    view.read_with(cx, |v, _| v.hscroll_max())
}

/// A touchpad's sideways swipe: precise pixels, `dx` > 0 going right.
fn swipe(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>, dx: f32) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(-dx), px(0.0))),
        modifiers: Modifiers::default(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    v.run_until_parked();
    settle(cx, window);
}

/// The plain vertical wheel, `notches` > 0 going down.
fn wheel_down(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>, notches: f32) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, -3.0 * notches)),
        modifiers: Modifiers::default(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    v.run_until_parked();
    settle(cx, window);
}

fn inside(b: &Bounds<Pixels>, outer: &Bounds<Pixels>) -> bool {
    b.left() >= outer.left() - px(0.5)
        && b.right() <= outer.right() + px(0.5)
        && b.top() >= outer.top() - px(0.5)
        && b.bottom() <= outer.bottom() + px(0.5)
}

fn the_details_wrap_inside_the_list(cx: &mut TestAppContext, zoom: u32) {
    let (window, view, i, _repo) = setup(cx, zoom, 900.0, 0);
    select_with_keys(cx, window, &view, i);
    press(cx, window, "enter");
    let id = view.read_with(cx, |v, _| v.git[i].id);
    assert!(
        view.read_with(cx, |v, _| v.expanded.contains(&id)),
        "Enter opens the entry"
    );
    let head = view.read_with(cx, |v, _| v.header_row(i).unwrap());
    let run = row_run(cx, window, head + 1).expect("the detail line is painted");
    let message = long_message();
    assert_eq!(run.text, message);
    assert_eq!(run.shown(), message, "the whole message, nothing cut");
    assert!(
        run.visual_lines() >= 3,
        "it wraps: {} lines",
        run.visual_lines()
    );
    let list = list_bounds(cx, window);
    for (ix, _) in message.char_indices() {
        let at = run.point_at(ix).unwrap();
        assert!(
            at.x >= list.left() && at.x < list.right(),
            "byte {ix} of the message is inside the list: {at:?} in {list:?}"
        );
    }
    // The token with nowhere to break is broken at the edge.
    let fp = message.find(&fingerprint()).unwrap();
    let start = run.point_at(fp).unwrap();
    let end = run.point_at(fp + fingerprint().len() - 1).unwrap();
    assert!(end.y > start.y, "the long token goes on to the next line");
    // The Copy button stays, under the message (the wheel brings it in when the message is taller than the
    // list).
    let copy_id = format!("activity-copy-{i}");
    for _ in 0..20 {
        if drawn(cx, window, &copy_id) {
            break;
        }
        wheel_down(cx, window, list.center(), 1.0);
    }
    assert!(drawn(cx, window, &copy_id), "the Copy button");
    let run = row_run(cx, window, head + 1).expect("the detail line is painted");
    let copy = bounds(cx, window, &format!("activity-copy-{i}"));
    assert!(copy.top() >= run.bounds().bottom() - px(0.5));
}

/// An open entry's details wrap over as many lines as they need inside the list, at 100 %. Falsified: with
/// the detail line kept on one line (`whitespace_nowrap`) the message ran past the list's right edge.
#[gpui_kit::test]
fn an_open_entrys_long_message_wraps_inside_the_list(cx: &mut TestAppContext) {
    the_details_wrap_inside_the_list(cx, 100);
}

/// The same at 200 % zoom.
#[gpui_kit::test]
fn an_open_entrys_long_message_wraps_inside_the_list_at_200_percent(cx: &mut TestAppContext) {
    the_details_wrap_inside_the_list(cx, 200);
}

fn collapsed_rows_end_in_an_ellipsis_and_scroll_sideways(cx: &mut TestAppContext, zoom: u32) {
    let (window, view, i, _repo) = setup(cx, zoom, 900.0, 0);
    for tab in [LogTab::Git, LogTab::App] {
        if view.read_with(cx, |v, _| v.tab) != tab {
            press(cx, window, "tab");
            settle(cx, window);
        }
        // The row of the long failure: its header, or its line in the application log (selected, so it is
        // in view among the start-up lines).
        let row = match tab {
            LogTab::Git => view.read_with(cx, |v, _| v.header_row(i).unwrap()),
            LogTab::App => {
                // The log is the process's, shared with the other tests (one may clear it): the line is
                // written again until the tab has read it.
                let find = |cx: &mut TestAppContext| {
                    view.read_with(cx, |v, _| {
                        v.app
                            .iter()
                            .position(|r| r.message.contains(&fingerprint()))
                    })
                };
                wait_until(cx, "the failure's application log line", |cx| {
                    if find(cx).is_some() {
                        return true;
                    }
                    let logger = gitpoulpi_log::global().expect("the test's logger");
                    logger.emit(
                        Level::Warn,
                        "desktop",
                        &format!("{TITLE}: {}", long_message()),
                    );
                    logger.flush();
                    view.update(cx, |v, cx| v.read_app(cx));
                    false
                });
                let at = find(cx).unwrap();
                view.update(cx, |v, cx| v.select(at, cx));
                // The list scrolls to the selected line over the next frames (a frame per screenful of
                // rows never laid out, and the other tests' lines make the log long): it is painted, with
                // no other input, within the wait. The tab reads the growing log again meanwhile, so the
                // line is found again each time (and selected again if new lines moved it).
                let mut row = 0;
                wait_until(cx, "the selected line painted", |cx| {
                    let Some(at) = find(cx) else {
                        return false;
                    };
                    if view.read_with(cx, |v, _| v.selected) != at {
                        view.update(cx, |v, cx| v.select(at, cx));
                    }
                    row = view.read_with(cx, |v, _| v.app_row(at));
                    row_run(cx, window, row).is_some()
                });
                row
            }
        };
        let list = list_bounds(cx, window);
        let run = row_run(cx, window, row).expect("the row is painted");
        assert_eq!(run.visual_lines(), 1, "{tab:?}: one line");
        let ellipsis = format!("activity-ellipsis-{row}");
        assert!(
            drawn(cx, window, &ellipsis),
            "{tab:?}: the row ends in an ellipsis"
        );
        let e = bounds(cx, window, &ellipsis);
        assert!(
            (f32::from(e.right() - list.right())).abs() < 1.0,
            "{tab:?}: the ellipsis at the list's right edge: {e:?} in {list:?}"
        );
        let x0 = run.point_at(0).unwrap().x;

        // Right scrolls, the words move left; at the end the line's end shows and Right stops there.
        press(cx, window, "right");
        let one = hscroll(cx, &view);
        assert!(one > 0.0, "{tab:?}: Right scrolls");
        let moved = row_run(cx, window, row).unwrap().point_at(0).unwrap().x;
        assert!(
            (f32::from(x0 - moved) - one).abs() < 1.0,
            "{tab:?}: the words moved by the scroll: {x0:?} -> {moved:?}, {one}"
        );
        // One Left / Right press moves 64 pixels.
        let presses = (hmax(cx, &view) / 64.0).ceil() as usize + 2;
        for _ in 0..presses {
            press(cx, window, "right");
        }
        let max = hmax(cx, &view);
        assert!(
            max > 0.0 && hscroll(cx, &view) == max,
            "{tab:?}: Right stops at the end"
        );
        let end = row_run(cx, window, row).unwrap();
        let last = end.point_at(end.text.len()).unwrap();
        assert!(last.x <= list.right(), "{tab:?}: its end inside the list");
        assert!(
            !drawn(cx, window, &ellipsis),
            "{tab:?}: its end shows, no ellipsis"
        );
        for _ in 0..presses {
            press(cx, window, "left");
        }
        assert_eq!(
            hscroll(cx, &view),
            0.0,
            "{tab:?}: Left goes back to the start"
        );

        // The wheel: a sideways wheel, Shift + the wheel and a touchpad swipe, after a key press and
        // without moving the pointer (what Windows sends); never past either end.
        let over = gpui_kit::point(list.center().x, list.top() + px(8.0));
        hover_at(cx, window, over);
        press(cx, window, "down");
        press(cx, window, "up");
        windows_side_wheel(cx, window, over, 1.0, false);
        let a = hscroll(cx, &view);
        assert!(a > 0.0, "{tab:?}: the sideways wheel scrolls");
        windows_side_wheel(cx, window, over, 1.0, true);
        let b = hscroll(cx, &view);
        assert!(b > a, "{tab:?}: Shift + the wheel scrolls on");
        swipe(cx, window, over, 40.0);
        assert!(
            hscroll(cx, &view) > b,
            "{tab:?}: a touchpad swipe scrolls on"
        );
        windows_side_wheel(cx, window, over, 500.0, false);
        assert_eq!(
            hscroll(cx, &view),
            hmax(cx, &view),
            "{tab:?}: never past the end"
        );
        windows_side_wheel(cx, window, over, -500.0, false);
        assert_eq!(hscroll(cx, &view), 0.0, "{tab:?}: never before the start");
    }
}

/// A collapsed row stays one line ending in an ellipsis, and Left / Right, the sideways wheel, Shift + the
/// wheel and a touchpad swipe scroll it up to where its end shows, on both tabs. Falsified: without the
/// ellipsis the line ran off the edge with nothing to say so; without the bound Right scrolled into blank
/// space; without the wheel catcher the wheel did nothing.
#[gpui_kit::test]
fn collapsed_rows_end_in_an_ellipsis_and_scroll_sideways_by_keys_and_wheel(
    cx: &mut TestAppContext,
) {
    collapsed_rows_end_in_an_ellipsis_and_scroll_sideways(cx, 100);
}

/// The same at 200 % zoom.
#[gpui_kit::test]
fn collapsed_rows_end_in_an_ellipsis_and_scroll_sideways_at_200_percent(cx: &mut TestAppContext) {
    collapsed_rows_end_in_an_ellipsis_and_scroll_sideways(cx, 200);
}

/// Opening an entry low in the list with Enter brings its header to the top with its message under it, and
/// the wheel scrolls the list down to its Copy button when the wrapped message is taller than the window.
/// Falsified: without the scroll on opening, the header stayed at the bottom with its message out of view.
#[gpui_kit::test]
fn opening_an_entry_shows_it_and_the_list_scrolls_to_its_copy_button(cx: &mut TestAppContext) {
    let (window, view, i, _repo) = setup(cx, 200, 600.0, 30);
    assert!(i >= 30, "the long failure is low in the list");
    select_with_keys(cx, window, &view, i);
    let list = list_bounds(cx, window);
    let header = format!("activity-header-{i}");
    assert!(
        inside(&bounds(cx, window, &header), &list),
        "the selection is shown"
    );
    press(cx, window, "enter");
    settle(cx, window);
    let list = list_bounds(cx, window);
    let head = bounds(cx, window, &header);
    assert!(inside(&head, &list), "the opened header stays in view");
    let row = view.read_with(cx, |v, _| v.header_row(i).unwrap()) + 1;
    let detail = format!("activity-detail-{row}");
    assert!(drawn(cx, window, &detail), "the message is drawn");
    let d = bounds(cx, window, &detail);
    assert!(
        d.top() >= list.top() - px(0.5) && d.top() < list.bottom() - px(20.0),
        "the message shows under the header: {d:?} in {list:?}"
    );
    let copy = format!("activity-copy-{i}");
    let over = list.center();
    let mut reached = false;
    for _ in 0..40 {
        if drawn(cx, window, &copy) && inside(&bounds(cx, window, &copy), &list) {
            reached = true;
            break;
        }
        wheel_down(cx, window, over, 1.0);
    }
    assert!(reached, "the wheel scrolls down to the Copy button");
}
