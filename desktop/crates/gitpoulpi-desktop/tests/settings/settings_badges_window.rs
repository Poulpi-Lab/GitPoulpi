//! `Ctrl+N` over Settings against the terminal UI's Settings badges (`preferences/nav.rs`): the search box,
//! the section list (one badge, on the current section), the page's controls, then the close cross; a badge's
//! key presses its control as a click does; Esc cancels and keeps Settings; nothing is badged while the search
//! field has the keyboard. Real keys on the headless window.

use crate::badges_common::*;
use crate::gesture_common::settle;

use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::dialog_badges;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, VisualTestContext};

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
    roomy(cx, window);
    keys_in(cx, window, "ctrl-,");
    settle(cx, window);
    assert!(
        cx.update(|cx| settings::current(cx)).is_some(),
        "Ctrl+, opened Settings"
    );
    (window, dir, repo)
}

fn armed(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| dialog_badges::armed(cx))
}

/// The selector of the first drawn element named `{prefix}{n}`.
fn first_drawn(cx: &mut TestAppContext, window: AnyWindowHandle, prefix: &str) -> Option<String> {
    (0..80).map(|n| format!("{prefix}{n}")).find(|sel| {
        let leaked: &'static str = Box::leak(sel.clone().into_boxed_str());
        VisualTestContext::from_window(window, cx)
            .debug_bounds(leaked)
            .is_some()
    })
}

/// Every settings file of the config folder, as text.
fn files(dir: &std::path::Path) -> String {
    ["config.toml", "desktop.toml"]
        .iter()
        .map(|f| std::fs::read_to_string(dir.join(f)).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n---\n")
}

#[gpui_kit::test]
fn ctrl_n_over_settings_badges_search_section_controls_and_cross_in_the_terminal_order(
    cx: &mut TestAppContext,
) {
    let (window, _dir, _repo) = open(cx);
    assert!(shown(cx, window).is_empty(), "no badge before Ctrl+N");
    keys_in(cx, window, "ctrl-n");
    assert!(armed(cx), "Ctrl+N armed the Settings badges");
    let badges = shown(cx, window);
    assert!(
        badges.len() >= 4,
        "search, section, controls, cross: {badges:?}"
    );
    // 1 the search box, 2 the current section, the cross last (the terminal UI's order).
    assert_eq!(badge_on(cx, window, "settings-search"), '1');
    let section = (0..40)
        .map(|n| format!("settings-page-{n}"))
        .find(|sel| badge_at(cx, window, sel).is_some())
        .expect("one section row wears a badge");
    assert_eq!(badge_at(cx, window, &section), Some('2'));
    let sections_badged = (0..40)
        .filter(|n| badge_at(cx, window, &format!("settings-page-{n}")).is_some())
        .count();
    assert_eq!(sections_badged, 1, "the section list wears one badge");
    assert_eq!(
        badge_on(cx, window, "settings-close"),
        *badges.last().unwrap(),
        "the close cross comes last"
    );
    // The hint says what the badges answer to, with no arrange key (Settings is no framed dialog).
    let hint = cx.update(|cx| gitpoulpi_desktop::commands::keys::pending_hint(cx));
    assert_eq!(hint, Some(cx.update(|cx| dialog_badges::hint(cx))));
    // Esc cancels: the badges go, Settings stays.
    keys_in(cx, window, "escape");
    assert!(!armed(cx));
    assert!(shown(cx, window).is_empty());
    assert!(cx.update(|cx| settings::current(cx)).is_some());
}

#[gpui_kit::test]
fn ctrl_n_t_over_settings_opens_the_theme_picker_and_a_pane_key_of_the_mode_does_not(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::commands::picker;
    let (window, _dir, _repo) = open(cx);
    // The pane keys of the mode do nothing over Settings (the terminal UI says "close Settings first").
    keys_in(cx, window, "ctrl-n shift-h");
    settle(cx, window);
    assert!(
        cx.update(|cx| picker::current(cx)).is_none(),
        "a pane key opens nothing"
    );
    assert!(cx.update(|cx| settings::current(cx)).is_some());
    // The app-wide keys work: `t` is the theme picker, over Settings.
    keys_in(cx, window, "ctrl-n t");
    settle(cx, window);
    assert!(
        cx.update(|cx| picker::current(cx)).is_some(),
        "Ctrl+N t opened the theme picker over Settings"
    );
    assert!(
        cx.update(|cx| settings::current(cx)).is_some(),
        "Settings stays open under it"
    );
}

#[gpui_kit::test]
fn a_settings_badge_presses_its_control(cx: &mut TestAppContext) {
    let (window, dir, _repo) = open(cx);
    // A check box of the page: its badge ticks it as a click does (the setting is written).
    let toggle = first_drawn(cx, window, "set-toggle-").expect("the page has a check box");
    keys_in(cx, window, "ctrl-n");
    let c = badge_on(cx, window, &toggle);
    let before = files(dir.path());
    press_char(cx, window, c);
    settle(cx, window);
    assert!(!armed(cx), "the press took the badges away");
    assert_ne!(
        files(dir.path()),
        before,
        "the check box's badge wrote its setting"
    );
    // The search box's badge gives it the keyboard; while it has it, Ctrl+N badges nothing (the field
    // keeps its own keys, as the terminal UI's `nav_blocked`).
    keys_in(cx, window, "ctrl-n");
    press_char(cx, window, '1');
    settle(cx, window);
    let in_search = cx
        .update_window(window, |_, w, cx| {
            settings::current(cx).is_some_and(|v| v.read(cx).search_focus(cx).is_focused(w))
        })
        .unwrap();
    assert!(in_search, "the search badge focused the search box");
    keys_in(cx, window, "ctrl-n");
    assert!(
        !armed(cx),
        "no badges while the search field has the keyboard"
    );
}
