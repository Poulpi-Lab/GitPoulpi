//! The menu bar is hidden by default: it shows while Alt is held, or once F10 / an Alt mnemonic opens a
//! menu, and hides again after a choice or Esc. `ui.menu_bar = "always"` in `desktop.toml` keeps it
//! visible. The menus themselves (mnemonics, every command reachable from the palette) are unchanged.

use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, edit::Edit};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext};

fn open(
    cx: &mut TestAppContext,
    desktop_toml: Option<&str>,
) -> (
    AnyWindowHandle,
    Entity<Workspace>,
    tempfile::TempDir,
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
    if let Some(text) = desktop_toml {
        std::fs::write(paths.desktop_file(), text).unwrap();
    }
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    (window, ws, dir, repo)
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..2 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bar_shown(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    draw(cx, window);
    gpui_kit::VisualTestContext::from_window(window, cx)
        .debug_bounds("gp-menu-bar")
        .is_some()
}

fn menu_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, cx| ws.menu_bar().read(cx).open_state().is_some())
}

#[gpui_kit::test]
fn the_menu_bar_is_hidden_until_f10_or_alt_and_hides_again(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, None);
    assert!(!bar_shown(cx, window), "hidden by default");

    // F10 shows it with the first menu open; Esc closes the menu and hides the bar again.
    press(cx, window, "f10");
    assert!(bar_shown(cx, window), "F10 shows the bar");
    assert!(menu_open(cx, &ws));
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window), "Esc hides it again");

    // An Alt mnemonic works on the hidden bar.
    press(cx, window, "alt-f");
    assert!(menu_open(cx, &ws));
    assert!(bar_shown(cx, window), "the opened menu is on screen");
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window));

    // Holding Alt shows the bar, releasing it hides it.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::alt());
    v.run_until_parked();
    assert!(bar_shown(cx, window), "Alt held shows the bar");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::default());
    v.run_until_parked();
    assert!(!bar_shown(cx, window), "Alt released hides it");
}

#[gpui_kit::test]
fn a_menu_choice_hides_the_bar_again(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, None);
    press(cx, window, "f10");
    assert!(bar_shown(cx, window));
    // Enter into the first submenu, Enter on its first item runs it and closes the menu.
    press(cx, window, "enter");
    press(cx, window, "enter");
    cx.run_until_parked();
    assert!(!menu_open(cx, &ws), "the choice closed the menu");
    // A command may have opened a dialog or a view; close whatever is over the window.
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window), "hidden after the choice");
}

#[gpui_kit::test]
fn the_always_preference_keeps_the_bar_visible(cx: &mut TestAppContext) {
    let (window, _ws, _dir, _repo) = open(cx, Some("[ui]\nmenu_bar = \"always\"\n"));
    assert!(bar_shown(cx, window), "menu_bar = always keeps it visible");
    press(cx, window, "f10");
    press(cx, window, "escape");
    assert!(bar_shown(cx, window), "and Esc does not hide it");
}

#[gpui_kit::test]
fn the_settings_row_shows_and_hides_the_bar_at_once_and_writes_desktop_toml(
    cx: &mut TestAppContext,
) {
    let (window, _ws, dir, _repo) = open(cx, None);
    let file = ConfigPaths::for_dir(dir.path()).desktop_file();
    assert!(!bar_shown(cx, window), "hidden by default");

    press(cx, window, "ctrl-,");
    let set = |cx: &mut TestAppContext, index: usize| {
        cx.update_window(window, |_, w, cx| {
            let view = settings::current(cx).expect("Settings is open");
            view.update(cx, |v, cx| {
                v.set_page(Page::Appearance, w, cx);
                v.edit("desktop.ui.menu_bar", Edit::Index(index), w, cx);
            })
        })
        .unwrap();
        cx.run_until_parked();
    };

    set(cx, 1);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(text.contains("menu_bar = \"always\""), "written: {text}");
    // Settings covers the window below its title bar (the bar included): it shows once Settings closes.
    cx.update_window(window, |_, w, cx| settings::close(w, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(bar_shown(cx, window), "Always shows the bar at once");
    press(cx, window, "ctrl-,");

    set(cx, 0);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(text.contains("menu_bar = \"auto\""), "written: {text}");
    cx.update_window(window, |_, w, cx| settings::close(w, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(!bar_shown(cx, window), "Auto hides it again");
}
