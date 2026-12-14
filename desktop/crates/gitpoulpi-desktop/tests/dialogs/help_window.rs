//! The help overlay driven by real keys and clicks: `?` opens the terminal UI's help (same size ratio,
//! tabs, sections, filter, docs link), the tabs switch by key and by click, the filter narrows, Esc clears
//! then closes.

use std::path::Path;

use gitpoulpi_app::help_text::{help_rows, HelpRow};
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::help::{self, Line};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyWindowHandle, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    TestAppContext, VisualTestContext,
};

fn open(cx: &mut TestAppContext, repo: &Path, dir: &Path) -> AnyWindowHandle {
    let backend = Backend::start(repo).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(dir)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let (window, _) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    window
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn dialog_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

fn tab(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| help::current(cx).expect("help is open").read(cx).tab())
}

fn lines(cx: &mut TestAppContext) -> Vec<Line> {
    cx.update(|cx| help::current(cx).unwrap().read(cx).lines().to_vec())
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    draw(cx, window);
    let at = VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(MouseDownEvent {
        position: at,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    v.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    cx.run_until_parked();
}

fn setup(cx: &mut TestAppContext) -> (AnyWindowHandle, tempfile::TempDir, FixtureRepo) {
    isolate_process_env();
    help::set_tab(0);
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let window = open(cx, repo.root(), dir.path());
    (window, dir, repo)
}

#[gpui_kit::test]
fn the_help_key_opens_the_terminal_uis_help_and_the_key_closes_it(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "?");
    assert!(dialog_open(cx, window), "? opens the help");
    let shown = lines(cx);
    // The same entries the terminal UI lays out: its first section, then its key rows.
    let rows = help_rows(&gitpoulpi_app::keymap::current(), "");
    assert_eq!(shown.len(), rows.len());
    assert_eq!(
        shown.first(),
        Some(&Line::Section(
            gitpoulpi_i18n::msg::help_section::GLOBAL.get().to_string()
        ))
    );
    assert!(shown
        .iter()
        .any(|l| matches!(l, Line::Item { keys, .. } if keys == "Ctrl+P")));
    assert!(rows.iter().any(|r| matches!(r, HelpRow::Lead(_))));
    // The popup takes the terminal UI's 70% x 80% of the window.
    draw(cx, window);
    let popup = VisualTestContext::from_window(window, cx)
        .debug_bounds("help-popup")
        .expect("the popup is drawn");
    let viewport = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    let w = f32::from(popup.size.width) / f32::from(viewport.width);
    let h = f32::from(popup.size.height) / f32::from(viewport.height);
    assert!((w - 0.70).abs() < 0.02, "width ratio {w}");
    assert!((h - 0.80).abs() < 0.02, "height ratio {h}");
    // The title names the keys, as in the terminal UI.
    assert!(VisualTestContext::from_window(window, cx)
        .debug_bounds("help-title")
        .is_some());
    // On the search box's top border, in a notch of the line (no line through the text).
    // Past the dialog's opening fade, so its frame is painted.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    draw(cx, window);
    crate::gesture_common::assert_title_notched(cx, window, "help-title");
    press(cx, window, "?");
    assert!(
        !dialog_open(cx, window),
        "? closes it, even with the filter focused"
    );
}

#[gpui_kit::test]
fn tabs_switch_by_click_tab_arrows_and_alt_digits(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "?");
    assert_eq!(tab(cx), 0);
    click(cx, window, "help-tab-3");
    assert_eq!(tab(cx), 3, "a click on the tab header");
    let first = lines(cx).first().cloned();
    assert!(matches!(first, Some(Line::GuideTitle(_))), "{first:?}");
    press(cx, window, "tab");
    assert_eq!(tab(cx), 4);
    press(cx, window, "shift-tab");
    assert_eq!(tab(cx), 3);
    press(cx, window, "right");
    assert_eq!(tab(cx), 4);
    press(cx, window, "left");
    press(cx, window, "left");
    assert_eq!(tab(cx), 2);
    press(cx, window, "alt-1");
    assert_eq!(tab(cx), 0, "Alt+1 is the key table");
    press(cx, window, "alt-8");
    assert_eq!(tab(cx), 7);
    press(cx, window, "tab");
    assert_eq!(tab(cx), 0, "the tabs wrap round");
}

/// The help's title is the title alone: the keys the terminal UI writes after its dash are the tooltip of
/// an info icon right after it, the filtered title's keys too.
///
/// Falsified: with the whole terminal title drawn and no icon, `help-title-info` is not drawn.
#[gpui_kit::test]
fn the_help_titles_keys_are_an_info_icons_tooltip(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::help_page as m;
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "?");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    draw(cx, window);
    let keys = m::TITLE.get().split_once(" - ").unwrap().1;
    assert_eq!(
        crate::gesture_common::rest_tooltip(cx, window, "help-title-info").as_deref(),
        Some(keys)
    );
    cx.simulate_input(window, "palette");
    cx.run_until_parked();
    draw(cx, window);
    let filtered = help::title_for(0, "palette", &lines(cx));
    let keys = filtered.rsplit_once("- ").unwrap().1;
    assert_eq!(
        crate::gesture_common::rest_tooltip(cx, window, "help-title-info").as_deref(),
        Some(keys)
    );
}

#[gpui_kit::test]
fn the_filter_narrows_the_body_and_escape_clears_then_closes(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "?");
    let all = lines(cx).len();
    cx.simulate_input(window, "palette");
    cx.run_until_parked();
    let narrowed = lines(cx).len();
    let typed = cx.update(|cx| help::current(cx).unwrap().read(cx).filter(cx));
    assert!(
        narrowed > 0 && narrowed < all,
        "{narrowed} of {all}, filter {typed:?}"
    );
    press(cx, window, "escape");
    assert!(
        dialog_open(cx, window),
        "the first Esc only clears the filter"
    );
    assert_eq!(lines(cx).len(), all);
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "the second Esc closes");
}

#[gpui_kit::test]
fn the_body_scrolls_with_the_keys(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "?");
    draw(cx, window);
    let at = |cx: &mut TestAppContext| -> f32 {
        cx.update(|cx| f32::from(help::current(cx).unwrap().read(cx).scrolled()))
    };
    assert_eq!(at(cx), 0.0);
    press(cx, window, "pagedown");
    draw(cx, window);
    assert!(at(cx) > 100.0, "PgDn scrolls by a page");
    press(cx, window, "pageup");
    assert_eq!(at(cx), 0.0, "PgUp comes back");
}

/// `Ctrl+N` over the help: badges on its cross, filter, tabs, body and link (the terminal's
/// `offer_list_popup` plus the tabs and the link); a tab's badge selects that tab.
#[gpui_kit::test]
fn ctrl_n_badges_the_helps_tabs_and_a_badge_selects_one(cx: &mut TestAppContext) {
    use crate::badges_common::{badge_at, badge_on, keys_in, press_char, shown};
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "?");
    assert_eq!(tab(cx), 0);
    keys_in(cx, window, "ctrl-n");
    // The cross, the filter, the eight tabs, the body, the link.
    assert_eq!(shown(cx, window).len(), 12, "{:?}", shown(cx, window));
    assert!(badge_at(cx, window, "help-link").is_some());
    assert!(badge_at(cx, window, "help-body").is_some());
    let third = badge_on(cx, window, "help-tab-3");
    press_char(cx, window, third);
    assert_eq!(tab(cx), 3, "the tab's badge selected it");
    assert!(dialog_open(cx, window), "the help stays");
}
