//! Alt+K in the command palette: the shortcut form of the highlighted command, written to
//! `[keybindings]` of `desktop.toml`. A command with no key of its own says so instead.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::Page;
use gitpoulpi_config::{ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::{self, picker};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::settings;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn alt_k_in_the_palette_sets_the_shortcut_of_the_highlighted_command(cx: &mut TestAppContext) {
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

    // The palette, on a command that has a key of its own.
    cx.update_window(window, |_, w, cx| commands::run_id("global.palette", w, cx))
        .unwrap();
    cx.run_until_parked();
    let palette = cx.update(|cx| picker::current(cx)).expect("the palette");
    cx.update_window(window, |_, w, cx| {
        palette.update(cx, |p, cx| p.set_query("Fetch All", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert!(palette.read_with(cx, |p, _| p.is_palette()));
    press(cx, window, "alt-k");
    // Settings opens on the Keybindings page with the form of that shortcut.
    let view = cx
        .update(|cx| settings::current(cx))
        .expect("Settings opened");
    assert_eq!(view.read_with(cx, |v, _| v.page()), Page::Keybindings);
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("the shortcut form is open");
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| {
            f.set_text(0, "F7", w, cx);
            f.submit(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    let written = std::fs::read_to_string(paths.desktop_file()).unwrap_or_default();
    assert!(written.contains("F7"), "{written}");
    assert!(DesktopConfig::load(&paths).is_ok());
    assert!(!paths.tui_file().exists(), "tui.toml is never created");
}
