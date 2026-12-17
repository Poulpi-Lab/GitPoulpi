//! The number boxes of Settings > AI > Limits through the real window: every limit row's box is as wide as
//! the others and shows a value like 50000000 whole, the input's own padding included (the boxes were 10
//! cells wide and cut the last digit off).

#![cfg(feature = "ai")]

use gitpoulpi_config::{AiLimits, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// The biggest value a byte limit takes (`MAX_LIMIT_BYTES`, `MAX_CONFLICT_BYTES`).
const BIG: &str = "50000000";

/// Left and right padding of a single-line input of the default size (the toolkit's `input_px`).
const INPUT_PADDING: f32 = 2.0 * 10.0;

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

#[gpui_kit::test]
fn every_ai_limit_box_shows_a_big_value_whole_and_all_have_one_width(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let mut config = String::from("[ai]\nenabled = true\n[ai.limits]\n");
    for key in AiLimits::KEYS {
        let name = key.trim_start_matches("ai.limits.");
        if name.ends_with("_bytes") {
            config.push_str(&format!("{name} = {BIG}\n"));
        }
    }
    std::fs::write(paths.config_file(), config).unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    // Ctrl+, opens Settings, as a person does.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("ctrl-,");
    v.run_until_parked();
    frames(cx, window);
    assert!(
        cx.update(|cx| settings::current(cx)).is_some(),
        "Settings is open"
    );

    // How wide the big value is in the text of an input (`text_sm`, 0.875 rem).
    let text_width = cx
        .update_window(window, |_, w, _| {
            let style = w.text_style();
            let size = w.rem_size() * 0.875;
            w.text_system()
                .shape_line(BIG.into(), size, &[style.to_run(BIG.len())], None)
                .width
        })
        .unwrap();

    let mut widths = Vec::new();
    for key in AiLimits::KEYS {
        // Each row in turn, as "Open setting" lands on one.
        cx.update_window(window, |_, w, cx| {
            assert!(settings::open_key(key, w, cx), "{key} has a row");
        })
        .unwrap();
        frames(cx, window);
        let selector: &'static str = Box::leak(format!("set-number-{key}").into_boxed_str());
        let bounds = gpui_kit::VisualTestContext::from_window(window, cx)
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{key}: no number box drawn"));
        let room = bounds.size.width.as_f32() - INPUT_PADDING;
        assert!(
            room >= text_width.as_f32(),
            "{key}: {BIG} needs {} px, the box leaves {room} px",
            text_width.as_f32()
        );
        widths.push(bounds.size.width);
    }
    assert!(
        widths.iter().all(|w| *w == widths[0]),
        "one width for every limit: {widths:?}"
    );
}
