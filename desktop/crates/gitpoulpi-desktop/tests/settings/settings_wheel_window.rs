//! The mouse wheel in Settings, as a real wheel sends it (a Wayland or X11 wheel notch arrives as
//! `ScrollDelta::Lines`, a touchpad as `Pixels`), at the pointer over what it should scroll: the page's
//! rows, the search popup's results. A click on a result selects it and a double click jumps to the row,
//! as in the terminal UI (`preferences/search.rs`, `search_mouse`).

use crate::gesture_common::{bounds, click_at, double_click_at, drawn, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext,
};

fn open(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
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
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| settings::open(None, w, cx))
        .unwrap();
    settle(cx, window);
    (window, dir, repo)
}

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx.update(|cx| settings::current(cx)).expect("open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

/// One notch of a mouse wheel turned down (towards the user) at `at`, as the platform layer reports it.
fn wheel_down(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>, notches: f32) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(gpui_kit::point(0.0, -3.0 * notches)),
        ..Default::default()
    });
    v.run_until_parked();
    settle(cx, window);
}

#[gpui_kit::test]
fn the_wheel_over_a_row_of_a_long_page_scrolls_the_page(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    let rows = bounds(cx, window, "settings-rows");
    let first = bounds(cx, window, "set-row-0");
    // The pointer on the third row's label, not at the list's centre: where a hand turns the wheel.
    let at = bounds(cx, window, "set-row-2").center();
    assert!(rows.contains(&at));
    wheel_down(cx, window, at, 2.0);
    let moved = bounds(cx, window, "set-row-0");
    assert!(
        moved.top() < first.top(),
        "two notches down scroll the page: {first:?} -> {moved:?}"
    );
}

#[gpui_kit::test]
fn the_wheel_scrolls_the_search_results_and_a_double_click_on_a_result_jumps_to_it(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    // "o" finds far more rows than the ten the popup shows at once.
    on_view(cx, window, |v, w, cx| v.set_query("o", w, cx));
    assert!(drawn(cx, window, "settings-popup"));
    let hits = on_view(cx, window, |v, _, _| v.popup().map(|p| p.hits.len()));
    assert!(hits.unwrap_or(0) > 12, "more results than fit: {hits:?}");
    let first = bounds(cx, window, "set-popup-row-0");
    wheel_down(cx, window, first.center(), 1.0);
    let moved = bounds(cx, window, "set-popup-row-0");
    assert!(
        moved.top() < first.top(),
        "a notch down scrolls the results: {first:?} -> {moved:?}"
    );
    assert!(drawn(cx, window, "settings-popup"), "the popup stays open");
    // The result now under the pointer: a click selects it, the popup stays; a double click jumps.
    let ix = (0..40)
        .find(|i| {
            drawn(cx, window, &format!("set-popup-row-{i}"))
                && bounds(cx, window, &format!("set-popup-row-{i}")).top() >= first.top()
        })
        .expect("a result under the top of the list");
    let at = bounds(cx, window, &format!("set-popup-row-{ix}")).center();
    let wanted = on_view(cx, window, |v, _, _| v.popup().unwrap().hits[ix].page);
    click_at(cx, window, at, Modifiers::default());
    assert_eq!(
        on_view(cx, window, |v, _, _| v.popup().map(|p| p.selected)),
        Some(ix),
        "a click selects the result under the pointer"
    );
    double_click_at(cx, window, at);
    assert!(
        on_view(cx, window, |v, _, _| v.popup().is_none()),
        "a double click closes the popup"
    );
    assert_eq!(
        on_view(cx, window, |v, _, _| v.page()),
        wanted,
        "and lands on the result's page"
    );
}
