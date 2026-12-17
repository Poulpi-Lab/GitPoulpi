//! The window shell driven by real gestures: the pane splitters (drag, limits, extreme sizes, a tiny
//! window) and the panes' collapse, each ending in what is on screen and in `desktop.toml`.

use gitpoulpi_config::{ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    px, size, AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext,
};

fn open(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    Entity<Workspace>,
    tempfile::TempDir,
    ConfigPaths,
    FixtureRepo,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    (window, ws, dir, paths, repo)
}

fn frames(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn sim<E: gpui_kit::InputEvent>(cx: &mut TestAppContext, window: AnyWindowHandle, event: E) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(event);
    v.run_until_parked();
}

fn sizes(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<f32> {
    ws.read_with(cx, |ws, cx| ws.pane_sizes(cx))
}

/// Drags from `from` to `to` with the left button, in a few moves.
fn drag(cx: &mut TestAppContext, window: AnyWindowHandle, from: Point<Pixels>, to: Point<Pixels>) {
    let none = Modifiers::default();
    sim(
        cx,
        window,
        MouseDownEvent {
            position: from,
            modifiers: none,
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let at = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        sim(
            cx,
            window,
            MouseMoveEvent {
                position: at,
                modifiers: none,
                pressed_button: Some(MouseButton::Left),
            },
        );
    }
    sim(
        cx,
        window,
        MouseUpEvent {
            position: to,
            modifiers: none,
            button: MouseButton::Left,
            click_count: 1,
        },
    );
    frames(cx, window);
}

fn stored(paths: &ConfigPaths) -> (u32, u32) {
    let ui = DesktopConfig::load(paths).unwrap().ui;
    (ui.left_pane_width, ui.right_pane_width)
}

#[gpui_kit::test]
fn dragging_the_left_splitter_resizes_the_refs_pane_inside_its_limits_and_saves(
    cx: &mut TestAppContext,
) {
    let (window, ws, _dir, paths, _repo) = open(cx);
    frames(cx, window);
    let before = sizes(cx, &ws);
    assert_eq!(before.len(), 3, "{before:?}");
    let y = px(400.0);
    let edge = px(before[0]);

    // 60 px to the right: wider by about as much.
    drag(
        cx,
        window,
        Point::new(edge, y),
        Point::new(edge + px(60.0), y),
    );
    let wider = sizes(cx, &ws);
    assert!(
        wider[0] > before[0] + 30.0,
        "the splitter followed the drag: {before:?} -> {wider:?}"
    );
    let (left, _) = stored(&paths);
    assert!(
        (left as f32 - wider[0]).abs() <= 1.0,
        "saved {left} vs {wider:?}"
    );

    // Towards the left short of the collapse zone: the schema's minimum, no panic.
    let edge = px(wider[0]);
    drag(cx, window, Point::new(edge, y), Point::new(px(120.0), y));
    let narrow = sizes(cx, &ws);
    assert!(narrow[0] >= 179.0, "{narrow:?}");
    assert!(stored(&paths).0 >= 180);
    // Past the window's edge the pane collapses (the terminal UI's rule); the stored width stays valid.
    let edge = px(narrow[0]);
    drag(cx, window, Point::new(edge, y), Point::new(px(-3000.0), y));
    assert_eq!(sizes(cx, &ws)[0], 0.0, "collapsed");
    assert!(stored(&paths).0 >= 180);
    ws.update(cx, |ws, cx| ws.toggle_left(cx));
    frames(cx, window);
    let narrow = sizes(cx, &ws);
    assert!(narrow[0] >= 179.0, "{narrow:?}");

    // Far to the right: the schema's maximum, and the centre keeps a width.
    let edge = px(narrow[0]);
    drag(cx, window, Point::new(edge, y), Point::new(px(30000.0), y));
    let wide = sizes(cx, &ws);
    assert!(wide[0] <= 521.0, "{wide:?}");
    assert!(wide[1] > 0.0, "{wide:?}");
    assert!(stored(&paths).0 <= 520);
}

#[gpui_kit::test]
fn dragging_the_right_splitter_resizes_the_status_pane_and_saves(cx: &mut TestAppContext) {
    let (window, ws, _dir, paths, _repo) = open(cx);
    frames(cx, window);
    let before = sizes(cx, &ws);
    assert_eq!(before.len(), 3, "{before:?}");
    let y = px(400.0);
    let edge = px(before[0] + before[1]);
    drag(
        cx,
        window,
        Point::new(edge, y),
        Point::new(edge - px(80.0), y),
    );
    let wider = sizes(cx, &ws);
    assert!(wider[2] > before[2] + 40.0, "{before:?} -> {wider:?}");
    let (_, right) = stored(&paths);
    assert!(
        (right as f32 - wider[2]).abs() <= 1.0,
        "saved {right} vs {wider:?}"
    );

    let edge = px(wider[0] + wider[1]);
    drag(cx, window, Point::new(edge, y), Point::new(px(-3000.0), y));
    assert!(sizes(cx, &ws)[2] <= 761.0);
    let edge = px(sizes(cx, &ws)[0] + sizes(cx, &ws)[1]);
    drag(cx, window, Point::new(edge, y), Point::new(px(90000.0), y));
    assert!(sizes(cx, &ws)[2] >= 279.0, "{:?}", sizes(cx, &ws));
}

#[gpui_kit::test]
fn a_tiny_window_and_toggling_the_panes_never_panic_and_nothing_vanishes(cx: &mut TestAppContext) {
    let (window, ws, _dir, _paths, _repo) = open(cx);
    for (w, h) in [(700.0, 400.0), (300.0, 200.0), (1.0, 1.0), (1500.0, 900.0)] {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(size(px(w), px(h)));
        frames(cx, window);
    }
    // Hide and show each side pane, in every combination, while drawing.
    for _ in 0..2 {
        ws.update(cx, |ws, cx| ws.toggle_left(cx));
        frames(cx, window);
        ws.update(cx, |ws, cx| ws.toggle_right(cx));
        frames(cx, window);
    }
    let all = sizes(cx, &ws);
    assert_eq!(all.len(), 3, "both panes are back: {all:?}");
    assert!(all.iter().all(|s| s.is_finite() && *s >= 0.0), "{all:?}");
}
