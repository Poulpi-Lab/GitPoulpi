//! What an empty typed row of Settings says, and the Workflow page's Hooks block, through the real window:
//! "(not set)" stands over the empty field in the accent colour as the terminal UI draws every value
//! (`crates/gitpoulpi-tui/src/preferences/field_layout.rs`), not as a grey placeholder; the line under the
//! Hooks heading stays blank as the terminal UI's page shows it.

use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_i18n::msg::settings_workflow as t;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn frames(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &'static str,
) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    frames(cx, window);
    gpui_kit::VisualTestContext::from_window(window, cx).debug_bounds(sel)
}

fn click_at(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    at: gpui_kit::Point<gpui_kit::Pixels>,
) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let m = gpui_kit::Modifiers::default();
    v.simulate_mouse_move(at, None, m);
    v.simulate_event(gpui_kit::MouseDownEvent {
        position: at,
        modifiers: m,
        button: gpui_kit::MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    v.simulate_event(gpui_kit::MouseUpEvent {
        position: at,
        modifiers: m,
        button: gpui_kit::MouseButton::Left,
        click_count: 1,
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn an_empty_field_says_not_set_over_it_and_the_hooks_line_stays_blank(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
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
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Workflow), w, cx);
    })
    .unwrap();
    frames(cx, window);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Workflow);

    // The Hooks heading is followed by a blank line, not the warning sentence.
    let lines: Vec<String> = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| match &it.row.control {
                    Control::Info(text) => Some(text.clone()),
                    _ => None,
                }),
                _ => None,
            })
            .collect()
    });
    assert!(
        !lines.iter().any(|l| l == t::HOOKS_WARNING.get()),
        "{lines:?}"
    );

    // The empty Issue title field: "(not set)" is drawn over it while it does not have the keyboard.
    // Scrolled into view first: under the hooks it can sit behind the pinned save bar.
    for _ in 0..20 {
        let field = bounds_of(cx, window, "set-blank").expect("an empty field");
        let bar = bounds_of(cx, window, "settings-pinned").expect("the save bar");
        if field.bottom() <= bar.top() {
            break;
        }
        let rows = bounds_of(cx, window, "settings-rows").expect("the rows");
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_event(gpui_kit::ScrollEvent {
            position: rows.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                gpui_kit::px(0.0),
                gpui_kit::px(-120.0),
            )),
            ..Default::default()
        });
        v.run_until_parked();
    }
    let blank = bounds_of(cx, window, "set-blank").expect("an empty field says (not set)");
    // A click in the field gives it the keyboard: the words go, the caret is in an empty field.
    click_at(cx, window, blank.center());
    let after = bounds_of(cx, window, "set-blank");
    assert_ne!(
        after.map(|b| b.origin),
        Some(blank.origin),
        "the field that has the keyboard no longer says (not set)"
    );
}

/// A typed Settings field keeps its text in the middle of its box (the owner saw "C:\Projets" sit low, its
/// descender out of the box): the input's frame is as tall as the box, so the line it centres (its text
/// element, one line tall) has its middle on the box's middle, within 1 px.
/// Before the fix the frame kept the component's own 32 px row in the 22 px box and the line sat 5 px low.
#[gpui_kit::test]
fn the_text_of_a_typed_field_sits_in_the_middle_of_its_box(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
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
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Workflow), w, cx);
    })
    .unwrap();
    frames(cx, window);
    for _ in 0..20 {
        let field = bounds_of(cx, window, "set-blank").expect("an empty field");
        let bar = bounds_of(cx, window, "settings-pinned").expect("the save bar");
        if field.bottom() <= bar.top() {
            break;
        }
        let rows = bounds_of(cx, window, "settings-rows").expect("the rows");
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_event(gpui_kit::ScrollEvent {
            position: rows.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                gpui_kit::px(0.0),
                gpui_kit::px(-120.0),
            )),
            ..Default::default()
        });
        v.run_until_parked();
    }
    // The empty field's line (the input's own text element, one line tall) against its box (the field's
    // input-coloured fill, 22 px): the middles agree within 1 px.
    let field = bounds_of(cx, window, "set-blank").expect("an empty field");
    let keys: Vec<String> = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| match &it.row.control {
                    Control::Text(_) => it.key.clone(),
                    _ => None,
                }),
                _ => None,
            })
            .collect()
    });
    let line = keys
        .iter()
        .find_map(|k| {
            on_view(cx, window, |v, _, cx| {
                v.input_of(k).and_then(|i| i.read(cx).text_bounds())
            })
            .filter(|b| (b.top() - field.top()).as_f32().abs() < 30.0)
        })
        .expect("the empty field's text line");
    let boxed = crate::gesture_common::fills(cx, window)
        .into_iter()
        .rev()
        .find(|p| {
            p.bounds.left() <= line.left()
                && p.bounds.right() >= line.left()
                && p.bounds.top() <= field.top() + gpui_kit::px(1.0)
                && p.bounds.bottom() >= field.bottom() - gpui_kit::px(1.0)
                && p.bounds.size.height <= gpui_kit::px(23.0)
        })
        .expect("the field's box");
    let off = (line.center().y - boxed.bounds.center().y).as_f32();
    assert!(
        off.abs() <= 1.0,
        "the text line sits {off:.1} px off the middle of its box (line {line:?}, box {:?})",
        boxed.bounds
    );
}
