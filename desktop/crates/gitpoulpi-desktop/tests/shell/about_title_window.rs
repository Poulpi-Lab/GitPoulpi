//! The About window, the Release notes tab and the title bar's elements driven by real clicks and keys, each
//! compared with the terminal UI (`crates/gitpoulpi-tui/src/about.rs`, `updates/notes.rs`,
//! `event_loop/input/mouse_left_menus.rs` for the gear).

use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_app::about::{DOCS_URL, REPOSITORY_URL};
use gitpoulpi_desktop::app::tabs::{model::Which, shell_of};
use gitpoulpi_desktop::info::{self, Mode};
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Point, TestAppContext,
    VisualTestContext,
};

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

fn center(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &'static str,
) -> Point<gpui_kit::Pixels> {
    draw(cx, window);
    VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center()
}

fn button(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    at: Point<gpui_kit::Pixels>,
    button: MouseButton,
) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button,
            click_count: 1,
        },
    );
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    button(cx, window, at, MouseButton::Left);
}

fn about(cx: &mut TestAppContext) -> gpui_kit::Entity<info::AboutView> {
    cx.update(|cx| info::current(cx)).expect("About is open")
}

#[gpui_kit::test]
fn the_about_window_is_the_terminal_uis_with_its_logo_links_keys_and_views(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let log = gitpoulpi_testkit::process_tempdir()
        .unwrap()
        .keep()
        .join("opened.txt");
    std::env::set_var("GITPOULPI_OPEN_LOG", &log);
    let (window, _ws) = open(cx, &repo);

    let at = center(cx, window, "title-about");
    click(cx, window, at);
    assert!(dialog_open(cx, window));
    let view = about(cx);
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Facts);
    // The logo and the five link lines are on screen, in the terminal UI's order (top to bottom).
    let mut ys = Vec::new();
    for id in [
        "about-logo",
        "about-link-i",
        "about-link-s",
        "about-link-d",
        "about-link-l",
        "about-link-t",
    ] {
        ys.push(center(cx, window, id).y.as_f32());
    }
    assert!(
        ys[1] < ys[2] && ys[2] < ys[3] && ys[3] < ys[4] && ys[4] < ys[5],
        "{ys:?}"
    );

    // `s` and `d` open the source and the docs.
    press(cx, window, "s");
    press(cx, window, "d");
    let opened = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(
        opened.contains(REPOSITORY_URL) && opened.contains(DOCS_URL),
        "{opened}"
    );

    // A click on a link line follows it: `l` lists the crates, then the keys move and Esc goes back.
    let at = center(cx, window, "about-link-l");
    click(cx, window, at);
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Crates);
    draw(cx, window);
    assert!(VisualTestContext::from_window(window, cx)
        .debug_bounds("about-crate-0")
        .is_some());
    press(cx, window, "down");
    press(cx, window, "down");
    assert_eq!(view.read_with(cx, |v, _| v.crates_sel()), 2);
    press(cx, window, "end");
    assert_eq!(
        view.read_with(cx, |v, _| v.crates_sel()),
        info::crates().len() - 1
    );
    press(cx, window, "escape");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Facts);
    assert!(dialog_open(cx, window), "Esc went back, it did not close");

    // `t` reads the licenses; the back title and Esc return.
    press(cx, window, "t");
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Licenses);
    let at = center(cx, window, "about-back");
    click(cx, window, at);
    assert_eq!(view.read_with(cx, |v, _| v.mode()), Mode::Facts);

    // Space spins onto the next colorway and saves it when it lands.
    let before = view.read_with(cx, |v, _| v.way());
    press(cx, window, "space");
    assert!(view.read_with(cx, |v, _| v.spinning()));
    std::thread::sleep(std::time::Duration::from_millis(colors::SPIN_MS + 100));
    view.update(cx, |v, cx| v.tick(cx));
    let after = view.read_with(cx, |v, _| v.way());
    assert_eq!(after, (before + 1) % colors::ways().len());
    assert!(!view.read_with(cx, |v, _| v.spinning()));
    let saved = cx.update(|cx| gitpoulpi_desktop::settings::installation_page::logo_color(cx));
    assert_eq!(saved, colors::ways()[after].slug);

    // `c` and a right click on the logo open the color list; a row picks.
    press(cx, window, "c");
    assert_eq!(view.read_with(cx, |v, _| v.picker()), Some(after));
    press(cx, window, "escape");
    assert_eq!(view.read_with(cx, |v, _| v.picker()), None);
    assert!(dialog_open(cx, window), "Esc closed the list only");
    let at = center(cx, window, "about-logo");
    button(cx, window, at, MouseButton::Right);
    assert!(view.read_with(cx, |v, _| v.picker()).is_some());
    let row = center(cx, window, "about-way-0");
    click(cx, window, row);
    assert_eq!(view.read_with(cx, |v, _| v.way()), 0);
    assert_eq!(view.read_with(cx, |v, _| v.picker()), None);

    // A click on the logo spins it.
    let at = center(cx, window, "about-logo");
    click(cx, window, at);
    assert!(view.read_with(cx, |v, _| v.spinning()));

    press(cx, window, "q");
    assert!(!dialog_open(cx, window));
    std::env::remove_var("GITPOULPI_OPEN_LOG");
}

#[gpui_kit::test]
fn the_title_bars_name_is_plain_text_and_the_gear_opens_settings_directly(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);

    let at = center(cx, window, "title-name");
    click(cx, window, at);
    assert!(!dialog_open(cx, window), "the name is not a button");

    let at = center(cx, window, "title-gear");
    click(cx, window, at);
    assert!(
        cx.update(|cx| gitpoulpi_desktop::settings::current(cx))
            .is_some(),
        "the gear opens Settings, no menu"
    );
}

#[gpui_kit::test]
fn the_release_notes_are_a_tab_with_a_cross_and_a_middle_click_closes_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let shell = cx.update(|cx| shell_of(cx)).expect("shell");

    let at = center(cx, window, "title-version");
    click(cx, window, at);
    assert_eq!(shell.read_with(cx, |s, _| s.active_tab()), Which::Notes);
    assert!(!dialog_open(cx, window));
    let _ = center(cx, window, "tab-notes");

    // The cross closes it, back on Home.
    let at = center(cx, window, "tab-notes-close");
    click(cx, window, at);
    assert_eq!(shell.read_with(cx, |s, _| s.active_tab()), Which::Home);
    assert!(VisualTestContext::from_window(window, cx)
        .debug_bounds("tab-notes")
        .is_none());

    // Opened again, a middle click closes it.
    let at = center(cx, window, "title-version");
    click(cx, window, at);
    let at = center(cx, window, "tab-notes");
    button(cx, window, at, MouseButton::Middle);
    assert_eq!(shell.read_with(cx, |s, _| s.active_tab()), Which::Home);
}
