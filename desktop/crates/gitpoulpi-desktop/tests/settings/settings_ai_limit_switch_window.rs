//! The checkbox before each number box of Settings > AI > Limits, through the real window with real
//! gestures: it sits just before its box on the same line, Space and a click tick and untick it, unticked
//! the box is greyed out (its fill is the disabled one) and neither a click nor Enter types in it, and the
//! number is kept in `config.toml` and in the box for when it is ticked again.

#![cfg(feature = "ai")]

use crate::gesture_common::{bounds, click_at, fills, reveal, settle, window_skin};
use gitpoulpi_config::{AiLimits, Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Focusable as _, Hsla, Modifiers, TestAppContext,
};

const KEY: &str = "ai.limits.diff_bytes";

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

/// The fill painted inside the number box (the box's own background).
fn box_fill(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Hsla> {
    let b = bounds(cx, window, &format!("set-number-{KEY}"));
    fills(cx, window)
        .into_iter()
        .filter(|p| p.bounds == b)
        .map(|p| p.color)
        .collect()
}

fn box_focused(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    let view = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    cx.update_window(window, |_, w, cx| {
        let input = view.read(cx).input_of(KEY).expect("the box").clone();
        input.read(cx).focus_handle(cx).is_focused(w)
    })
    .unwrap()
}

fn box_text(cx: &mut TestAppContext) -> String {
    let view = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    cx.update(|cx| {
        let input = view.read(cx).input_of(KEY).expect("the box").clone();
        input.read(cx).value().to_string()
    })
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    reveal(cx, window, sel);
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
}

#[gpui_kit::test]
fn the_limit_checkbox_toggles_by_space_and_click_and_greys_the_box_keeping_the_number(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(
        paths.config_file(),
        "[ai]\nenabled = true\n[ai.limits]\ndiff_bytes = 90000\n",
    )
    .unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    // Ctrl+, opens Settings, as a person does; then the row, as "Open setting" lands on it.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("ctrl-,");
    v.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        assert!(settings::open_key(KEY, w, cx), "the row");
    })
    .unwrap();
    settle(cx, window);
    let skin = window_skin(cx);

    // Every limit has its checkbox, ticked; this one sits just before its box, on the same line.
    for key in AiLimits::KEYS {
        assert!(config(&paths).ai.limits.is_enabled(key), "{key}");
    }
    let check_sel = format!("set-switch-{KEY}");
    reveal(cx, window, &check_sel);
    let check = bounds(cx, window, &check_sel);
    let number = bounds(cx, window, &format!("set-number-{KEY}"));
    assert!(
        check.right() <= number.left(),
        "{check:?} before {number:?}"
    );
    assert!(
        number.left() - check.right() < gpui_kit::px(24.0),
        "just before: {check:?} {number:?}"
    );
    assert!(
        (check.center().y - number.center().y).abs() < gpui_kit::px(4.0),
        "on one line"
    );
    assert_eq!(box_fill(cx, window), vec![skin.input_bg], "an open box");
    assert_eq!(box_text(cx), "90000");

    // The keyboard: Space unticks it. The number stays in the file and in the box, which greys out.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("space");
    v.run_until_parked();
    settle(cx, window);
    let l = config(&paths).ai.limits;
    assert!(!l.diff_bytes_enabled, "Space unticked it");
    assert_eq!(l.diff_bytes, 90_000, "the number is kept");
    assert_eq!(l.diff_bytes_in_force(), usize::MAX, "no limit");
    let raw = std::fs::read_to_string(paths.config_file()).unwrap();
    assert!(raw.contains("diff_bytes_enabled = false"), "{raw}");
    assert_eq!(box_fill(cx, window), vec![skin.tb_disabled_bg], "greyed");
    assert_ne!(skin.tb_disabled_bg, skin.input_bg);
    assert_eq!(box_text(cx), "90000", "the box keeps the number");

    // A greyed box takes no typing: neither Enter nor a click opens it.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("enter");
    v.run_until_parked();
    assert!(
        !box_focused(cx, window),
        "Enter does not type in a greyed box"
    );
    click(cx, window, &format!("set-number-{KEY}"));
    assert!(
        !box_focused(cx, window),
        "a click does not type in a greyed box"
    );

    // The mouse: a click on the checkbox ticks it again, with the same number, and the box opens.
    click(cx, window, &check_sel);
    let l = config(&paths).ai.limits;
    assert!(l.diff_bytes_enabled, "the click ticked it");
    assert_eq!(l.diff_bytes_in_force(), 90_000);
    assert_eq!(box_fill(cx, window), vec![skin.input_bg]);
    assert_eq!(box_text(cx), "90000");
    click(cx, window, &format!("set-number-{KEY}"));
    assert!(box_focused(cx, window), "an open box is typed in");

    // And a click unticks it as well.
    click(cx, window, &check_sel);
    assert!(
        !config(&paths).ai.limits.diff_bytes_enabled,
        "a click unticks it"
    );
}
