//! Ctrl+Plus / Ctrl+Minus / Ctrl+0 zoom the window: the rem the text is sized by and the toolkit's base
//! font follow, the level is kept in `desktop.toml`, and the View menu and the palette list the three rows.

use gitpoulpi_config::{ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::zoom;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::component::Theme;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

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

/// (live zoom, window rem, toolkit base font, zoom stored in desktop.toml)
fn state(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    paths: &ConfigPaths,
) -> (u32, f32, f32, u32) {
    draw(cx, window);
    let (rem, font) = cx
        .update_window(window, |_, w, cx| {
            (
                f32::from(w.rem_size()),
                f32::from(Theme::global(cx).font_size),
            )
        })
        .unwrap();
    let stored = DesktopConfig::load(paths).unwrap().ui.zoom_percent;
    let live = cx.update(|cx| zoom::percent(cx));
    (live, rem, font, stored)
}

#[gpui_kit::test]
fn ctrl_plus_minus_zero_zoom_the_window_and_persist(cx: &mut TestAppContext) {
    let (window, _ws, _dir, paths, _repo) = open(cx);
    assert_eq!(state(cx, window, &paths).0, 100);

    // Ctrl+Shift+= is Ctrl+Plus on a layout where plus needs Shift.
    press(cx, window, "ctrl-shift-=");
    let (live, rem, font, stored) = state(cx, window, &paths);
    assert_eq!((live, stored), (110, 110));
    assert!(
        (rem - 17.6).abs() < 0.01 && (font - 14.3).abs() < 0.01,
        "{rem} {font}"
    );

    // Ctrl+= and the keypad plus do the same; the keypad minus and the main minus zoom out.
    press(cx, window, "ctrl-=");
    assert_eq!(state(cx, window, &paths).0, 120);
    press(cx, window, "ctrl-+");
    assert_eq!(state(cx, window, &paths).0, 130);
    press(cx, window, "ctrl-kp_add");
    assert_eq!(state(cx, window, &paths).0, 140);
    press(cx, window, "ctrl--");
    assert_eq!(state(cx, window, &paths).0, 130);
    press(cx, window, "ctrl-kp_subtract");
    assert_eq!(state(cx, window, &paths).0, 120);

    press(cx, window, "ctrl-0");
    let (live, rem, font, stored) = state(cx, window, &paths);
    assert_eq!((live, stored), (100, 100));
    assert!((rem - 16.0).abs() < 0.01 && (font - 13.0).abs() < 0.01);

    press(cx, window, "ctrl-kp_0");
    assert_eq!(state(cx, window, &paths).0, 100);
}

#[gpui_kit::test]
fn the_zoom_stays_inside_its_range(cx: &mut TestAppContext) {
    let (window, _ws, _dir, paths, _repo) = open(cx);
    for _ in 0..40 {
        press(cx, window, "ctrl-=");
    }
    assert_eq!(state(cx, window, &paths).0, 300);
    assert_eq!(state(cx, window, &paths).3, 300);
    for _ in 0..40 {
        press(cx, window, "ctrl--");
    }
    assert_eq!(state(cx, window, &paths).0, 50);
}

#[gpui_kit::test]
fn the_view_menu_and_the_palette_offer_the_zoom(cx: &mut TestAppContext) {
    let (window, _ws, _dir, paths, _repo) = open(cx);
    // The View menu lists the three rows with their shortcuts.
    let menus = gitpoulpi_desktop::menu::model::build(
        Default::default(),
        &gitpoulpi_app::keymap::Keymap::defaults(),
        &[],
    );
    let view = menus
        .iter()
        .find(|m| m.heading == gitpoulpi_desktop::menu::model::Heading::View)
        .unwrap();
    let zoom_items: Vec<_> = view
        .items()
        .filter(|i| matches!(i.action, gitpoulpi_desktop::menu::model::Action::Zoom(_)))
        .collect();
    assert_eq!(zoom_items.len(), 3);
    assert_eq!(zoom_items[0].shortcut, "Ctrl++");
    assert_eq!(zoom_items[1].shortcut, "Ctrl+-");
    assert_eq!(zoom_items[2].shortcut, "Ctrl+0");

    // The palette lists them and running a row zooms.
    let rows = gitpoulpi_desktop::commands::palette::rows("zoom in", Default::default());
    let row = rows
        .iter()
        .find(|r| r.label.as_ref() == "View: Zoom In")
        .expect("the palette offers Zoom In");
    assert_eq!(row.shortcut.as_ref(), "Ctrl++");
    let run = row.run.clone();
    cx.update_window(window, |_, w, cx| run(w, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(state(cx, window, &paths).0, 110);
}

#[gpui_kit::test]
fn a_hand_edited_zoom_is_pulled_into_range(_cx: &mut TestAppContext) {
    isolate_process_env();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.desktop_file(), "[ui]\nzoom_percent = 9000\n").unwrap();
    assert_eq!(DesktopConfig::load(&paths).unwrap().ui.zoom_percent, 300);
    std::fs::write(paths.desktop_file(), "[ui]\nzoom_percent = 3\n").unwrap();
    assert_eq!(DesktopConfig::load(&paths).unwrap().ui.zoom_percent, 50);
}
