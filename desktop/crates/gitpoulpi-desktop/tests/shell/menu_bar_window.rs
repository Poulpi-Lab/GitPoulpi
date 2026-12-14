//! The menu bar answers as a desktop menu bar, driven with real gestures and keys (owner request 88):
//! - a click opens a heading's dropdown and, while one is open, hovering another heading switches to it;
//!   Esc or a click outside closes it;
//! - a group of commands is a submenu with a chevron that cascades beside its row after the pointer rests;
//! - a grayed row keeps its short label and says why in a tooltip, never inline;
//! - the keyboard walks it: Up / Down in a level, Right into a submenu or to the next menu, Left back;
//! - `ui.menu_bar` (Settings > Appearance > Menu bar, and the palette): `always`; `auto`, the default, where
//!   tapping Alt shows the bar with the keyboard on it and Esc or a click elsewhere hides it again; `never`,
//!   where Alt and F10 do nothing and the palette still reaches every command.

use std::time::Duration;

use crate::gesture_common::{bounds, click_at, drawn, hover_at, settle};

use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::menu::model::{Heading, Row};
use gitpoulpi_desktop::menu::MenuBar;
use gitpoulpi_desktop::settings::{self, edit::Edit};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, Point, TestAppContext,
};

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
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1400.0), px(900.0)));
    v.run_until_parked();
    (window, ws, dir, repo)
}

const ALWAYS: Option<&str> = Some("[ui]\nmenu_bar = \"always\"\n");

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

fn bar(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<MenuBar> {
    ws.read_with(cx, |ws, _| ws.menu_bar().clone())
}

fn open_heading(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<usize> {
    let bar = bar(cx, ws);
    bar.read_with(cx, |b, _| b.open_state().map(|o| o.heading))
}

/// Alt pressed and released alone.
fn tap_alt(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::alt());
    v.run_until_parked();
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::default());
    v.run_until_parked();
}

/// Lets `ms` of the clock pass (the hover delay, a tooltip's), then redraws.
fn wait(cx: &mut TestAppContext, window: AnyWindowHandle, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    settle(cx, window);
}

/// The index of `heading` among the bar's headings.
fn heading_ix(cx: &mut TestAppContext, ws: &Entity<Workspace>, heading: Heading) -> usize {
    let bar = bar(cx, ws);
    bar.read_with(cx, |b, _| {
        b.shown_menus().iter().position(|m| m.heading == heading)
    })
    .expect("the heading is on the bar")
}

/// A point of the Log, outside the bar and every menu.
fn away() -> Point<gpui_kit::Pixels> {
    Point::new(px(1100.0), px(700.0))
}

#[gpui_kit::test]
fn a_click_opens_a_menu_and_hovering_another_heading_switches_to_it(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, ALWAYS);
    assert!(bar_shown(cx, window));
    let file = bounds(cx, window, "gp-menu-heading-0");
    click_at(cx, window, file.center(), Modifiers::default());
    assert_eq!(open_heading(cx, &ws), Some(0), "the click opened File");
    assert!(drawn(cx, window, "gp-menu-popup"));
    let none = bar(cx, &ws).read_with(cx, |b, _| b.open_state().unwrap().row);
    assert_eq!(none, None, "the pointer selects nothing yet");
    // Hovering the next heading switches to it, the dropdown under it.
    let edit = bounds(cx, window, "gp-menu-heading-1");
    hover_at(cx, window, edit.center());
    assert_eq!(open_heading(cx, &ws), Some(1), "the hover switched to Edit");
    let popup = bounds(cx, window, "gp-menu-popup");
    assert!(
        (popup.left() - edit.left()).abs() < px(2.0),
        "the dropdown hangs under its heading: {popup:?} / {edit:?}"
    );
    // A second click on the open heading closes it.
    click_at(cx, window, edit.center(), Modifiers::default());
    assert_eq!(open_heading(cx, &ws), None, "a second click closed it");
    // Hovering a heading with no menu open opens nothing.
    hover_at(cx, window, file.center());
    assert_eq!(open_heading(cx, &ws), None);
    // A click outside closes it, and so does Esc.
    click_at(cx, window, file.center(), Modifiers::default());
    assert_eq!(open_heading(cx, &ws), Some(0));
    click_at(cx, window, away(), Modifiers::default());
    assert_eq!(open_heading(cx, &ws), None, "a click outside closed it");
    click_at(cx, window, file.center(), Modifiers::default());
    press(cx, window, "escape");
    assert_eq!(open_heading(cx, &ws), None, "Esc closed it");
}

#[gpui_kit::test]
fn a_submenu_cascades_beside_its_row_on_hover_with_a_chevron(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, ALWAYS);
    let repo_ix = heading_ix(cx, &ws, Heading::Repository);
    let heading = bounds(cx, window, &format!("gp-menu-heading-{repo_ix}"));
    click_at(cx, window, heading.center(), Modifiers::default());
    assert_eq!(open_heading(cx, &ws), Some(repo_ix));
    let bar = bar(cx, &ws);
    let rows = bar.read_with(cx, |b, _| b.current_rows());
    let sub = rows
        .iter()
        .position(|r| matches!(r, Row::Submenu(_)))
        .expect("Repository has a submenu");
    assert!(rows.contains(&Row::Separator), "groups are apart: {rows:?}");
    assert!(
        bar.read_with(cx, |b, _| b.shown_texts())
            .iter()
            .all(|t| !t.contains('>')),
        "no text marker"
    );
    let row = bounds(cx, window, &format!("gp-bar-row-{sub}"));
    hover_at(cx, window, row.center());
    assert!(!drawn(cx, window, "gp-bar-sub"), "it waits for the rest");
    wait(cx, window, 300);
    assert!(drawn(cx, window, "gp-bar-sub"), "the rest opened it");
    let (popup, panel) = (
        bounds(cx, window, "gp-menu-popup"),
        bounds(cx, window, "gp-bar-sub"),
    );
    assert!(
        panel.left() >= popup.right() - px(2.0),
        "beside the dropdown, on its right: {panel:?} / {popup:?}"
    );
    assert!(
        (panel.top() - row.top()).abs() < px(8.0),
        "level with its row: {panel:?} / {row:?}"
    );
    // Into the submenu: it stays, the dropdown too, and its row stays lit.
    let first = bounds(cx, window, "gp-bar-row-1-0");
    hover_at(cx, window, Point::new(first.center().x, row.center().y));
    hover_at(cx, window, first.center());
    wait(cx, window, 300);
    assert!(drawn(cx, window, "gp-bar-sub") && drawn(cx, window, "gp-menu-popup"));
    let o = bar.read_with(cx, |b, _| b.open_state().unwrap());
    assert_eq!((o.row, o.sub.map(|s| s.from)), (Some(sub), Some(sub)));
    // A row without a submenu, rested on, closes it.
    let plain = rows
        .iter()
        .position(|r| matches!(r, Row::Item { .. }))
        .expect("an item of the dropdown itself");
    let plain_row = bounds(cx, window, &format!("gp-bar-row-{plain}"));
    hover_at(cx, window, plain_row.center());
    wait(cx, window, 300);
    assert!(!drawn(cx, window, "gp-bar-sub"), "the other row closed it");
}

#[gpui_kit::test]
fn a_grayed_rows_reason_is_a_tooltip_and_never_inline(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, ALWAYS);
    let bar = bar(cx, &ws);
    // The first grayed command with a reason, and where it sits: a heading, a row and maybe a submenu row.
    let heading = bounds(cx, window, "gp-menu-heading-0");
    click_at(cx, window, heading.center(), Modifiers::default());
    let count = bar.read_with(cx, |b, _| b.shown_menus().len());
    let mut found = None;
    'menus: for h in 0..count {
        let cell = bounds(cx, window, &format!("gp-menu-heading-{h}"));
        hover_at(cx, window, cell.center());
        let rows = bar.read_with(cx, |b, _| b.current_rows());
        let menu = bar.read_with(cx, |b, _| b.shown_menus()[h].clone());
        for (ix, r) in rows.iter().enumerate() {
            match *r {
                Row::Item { .. } => {
                    if let Some(why) = menu.item_of(*r).and_then(|i| i.disabled.clone()) {
                        if !why.is_empty() {
                            found = Some((h, None, ix, why));
                            break 'menus;
                        }
                    }
                }
                Row::Submenu(g) => {
                    if let Some((i, why)) =
                        menu.groups[g].items.iter().enumerate().find_map(|(i, it)| {
                            it.disabled
                                .clone()
                                .filter(|w| !w.is_empty())
                                .map(|w| (i, w))
                        })
                    {
                        found = Some((h, Some(ix), i, why));
                        break 'menus;
                    }
                }
                Row::Separator => {}
            }
        }
    }
    let (h, via, ix, why) = found.expect("a grayed command with a reason");
    assert_eq!(open_heading(cx, &ws), Some(h));
    let sel = match via {
        Some(sub) => {
            let row = bounds(cx, window, &format!("gp-bar-row-{sub}"));
            click_at(cx, window, row.center(), Modifiers::default());
            assert!(
                drawn(cx, window, "gp-bar-sub"),
                "the click opened the submenu"
            );
            format!("gp-bar-row-1-{ix}")
        }
        None => format!("gp-bar-row-{ix}"),
    };
    // No row says why inline.
    let texts = bar.read_with(cx, |b, _| b.shown_texts());
    assert!(
        texts.iter().all(|t| !t.contains(&why)),
        "no row text holds the reason {why:?}: {texts:?}"
    );
    assert!(!drawn(cx, window, "gp-menu-tip"));
    // Resting on the grayed row shows the reason in a tooltip.
    let row = bounds(cx, window, &sel);
    hover_at(cx, window, row.center());
    for _ in 0..2 {
        wait(cx, window, 900);
    }
    assert!(drawn(cx, window, "gp-menu-tip"), "the tooltip says why");
    let tip = bounds(cx, window, "gp-menu-tip");
    assert!(tip.size.width > px(20.0));
    // Clicking it runs nothing and keeps the menu open, the reason in the status line.
    click_at(cx, window, row.center(), Modifiers::default());
    assert_eq!(
        open_heading(cx, &ws),
        Some(h),
        "a grayed row does not close the menu"
    );
}

#[gpui_kit::test]
fn the_keyboard_walks_the_menus_and_their_submenus(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, None);
    let bar = bar(cx, &ws);
    let state = |cx: &mut TestAppContext| bar.read_with(cx, |b, _| b.open_state());
    press(cx, window, "f10");
    let o = state(cx).expect("F10 opened a menu");
    assert_eq!((o.heading, o.row), (0, Some(0)), "the first row of File");
    // Down never stops on a separator, and wraps.
    let rows = bar.read_with(cx, |b, _| b.current_rows());
    for _ in 0..rows.len() + 1 {
        press(cx, window, "down");
        let at = state(cx).unwrap().row.unwrap();
        assert_ne!(rows[at], Row::Separator, "Down stopped on a line");
    }
    press(cx, window, "home");
    assert_eq!(state(cx).unwrap().row, Some(0));
    press(cx, window, "up");
    let last = (0..rows.len()).rev().find(|&i| rows[i] != Row::Separator);
    assert_eq!(
        state(cx).unwrap().row,
        last,
        "Up from the first wraps to the last"
    );
    // Right on a submenu row opens it with its first row selected; Left closes it.
    let repo_ix = heading_ix(cx, &ws, Heading::Repository);
    press(cx, window, "escape");
    press(cx, window, "f10");
    for _ in 0..repo_ix {
        press(cx, window, "right");
        // A submenu row under the keyboard: Right opened it, Right again goes on.
        if state(cx).unwrap().sub.is_some() {
            press(cx, window, "right");
        }
    }
    assert_eq!(state(cx).unwrap().heading, repo_ix);
    let rows = bar.read_with(cx, |b, _| b.current_rows());
    let sub = rows
        .iter()
        .position(|r| matches!(r, Row::Submenu(_)))
        .unwrap();
    while state(cx).unwrap().row != Some(sub) {
        press(cx, window, "down");
    }
    press(cx, window, "right");
    let o = state(cx).unwrap();
    assert_eq!(o.sub.map(|s| (s.from, s.item)), Some((sub, Some(0))));
    assert!(drawn(cx, window, "gp-bar-sub"));
    press(cx, window, "down");
    assert_eq!(
        state(cx).unwrap().sub.unwrap().item,
        Some(1),
        "Down moves in the submenu"
    );
    press(cx, window, "left");
    let o = state(cx).unwrap();
    assert_eq!(
        (o.heading, o.row, o.sub),
        (repo_ix, Some(sub), None),
        "Left closed it"
    );
    press(cx, window, "right");
    press(cx, window, "escape");
    let o = state(cx).unwrap();
    assert_eq!(
        (o.heading, o.sub),
        (repo_ix, None),
        "Esc closes the submenu first"
    );
    // Right inside a submenu goes to the next menu; Left on a dropdown row to the previous one.
    press(cx, window, "right");
    press(cx, window, "right");
    assert_eq!(state(cx).unwrap().heading, repo_ix + 1);
    press(cx, window, "left");
    assert_eq!(state(cx).unwrap().heading, repo_ix);
    press(cx, window, "escape");
    assert_eq!(state(cx), None, "Esc closed the menu");
    // Alt + a mnemonic opens its menu.
    press(cx, window, "alt-f");
    assert_eq!(state(cx).map(|o| o.heading), Some(0));
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn when_alt_is_pressed_a_tap_shows_the_bar_with_the_keyboard_and_esc_or_a_click_hides_it(
    cx: &mut TestAppContext,
) {
    let (window, ws, _dir, _repo) = open(cx, None);
    let bar = bar(cx, &ws);
    let lit = |cx: &mut TestAppContext| bar.read_with(cx, |b, _| b.focused_heading());
    assert!(!bar_shown(cx, window), "hidden by default (`auto`)");
    // A tap: the bar shows with its first heading lit and the keyboard, no dropdown.
    tap_alt(cx, window);
    assert!(bar_shown(cx, window), "the tap showed it");
    assert_eq!(lit(cx), Some(0));
    assert_eq!(open_heading(cx, &ws), None, "no dropdown yet");
    let focused = cx
        .update_window(window, |_, w, cx| {
            gpui_kit::Focusable::focus_handle(bar.read(cx), cx).is_focused(w)
        })
        .unwrap();
    assert!(focused, "the bar has the keyboard");
    press(cx, window, "right");
    assert_eq!(lit(cx), Some(1), "Right lights the next heading");
    press(cx, window, "down");
    assert_eq!(open_heading(cx, &ws), Some(1), "Down opens it");
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window), "Esc hid it again");
    // Esc on the lit bar hides it too.
    tap_alt(cx, window);
    assert!(bar_shown(cx, window));
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window), "Esc on the lit bar hid it");
    // A click elsewhere hides it.
    tap_alt(cx, window);
    assert!(bar_shown(cx, window));
    click_at(cx, window, away(), Modifiers::default());
    assert!(!bar_shown(cx, window), "a click elsewhere hid it");
    // A second tap hides it.
    tap_alt(cx, window);
    tap_alt(cx, window);
    assert!(!bar_shown(cx, window), "a second tap hid it");
    // Alt held shows it; Alt used for a chord is no tap.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::alt());
    v.run_until_parked();
    assert!(bar_shown(cx, window), "Alt held shows the bar");
    press(cx, window, "alt-9");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::default());
    v.run_until_parked();
    assert_eq!(lit(cx), None, "Alt+key then release is no tap");
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window));
    // F10 and the mnemonics still open a menu on the hidden bar.
    press(cx, window, "f10");
    assert!(bar_shown(cx, window) && open_heading(cx, &ws) == Some(0));
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window), "Esc hides it again");
    press(cx, window, "alt-f");
    assert!(bar_shown(cx, window) && open_heading(cx, &ws) == Some(0));
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn a_menu_choice_hides_the_bar_again(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, None);
    press(cx, window, "f10");
    assert!(bar_shown(cx, window));
    // Down to the first row that runs something (not a submenu), Enter runs it and closes the menu.
    let bar = bar(cx, &ws);
    for _ in 0..40 {
        let runs = bar.read_with(cx, |b, _| {
            let o = b.open_state().unwrap();
            matches!(b.current_rows()[o.row.unwrap()], Row::Item { .. })
                && b.selected_item().is_some_and(|i| i.disabled.is_none())
        });
        if runs {
            break;
        }
        press(cx, window, "down");
    }
    press(cx, window, "enter");
    cx.run_until_parked();
    assert_eq!(open_heading(cx, &ws), None, "the choice closed the menu");
    // A command may have opened a dialog or a view; close whatever is over the window.
    press(cx, window, "escape");
    assert!(!bar_shown(cx, window), "hidden after the choice");
}

#[gpui_kit::test]
fn the_always_preference_keeps_the_bar_visible(cx: &mut TestAppContext) {
    let (window, ws, _dir, _repo) = open(cx, ALWAYS);
    assert!(bar_shown(cx, window), "menu_bar = always keeps it visible");
    press(cx, window, "f10");
    press(cx, window, "escape");
    assert!(bar_shown(cx, window), "and Esc does not hide it");
    tap_alt(cx, window);
    let bar = bar(cx, &ws);
    assert_eq!(
        bar.read_with(cx, |b, _| b.focused_heading()),
        Some(0),
        "a tap puts the keyboard on it"
    );
    press(cx, window, "escape");
    assert!(bar_shown(cx, window));
}

#[gpui_kit::test]
fn the_never_preference_leaves_alt_and_f10_alone_and_the_palette_brings_it_back(
    cx: &mut TestAppContext,
) {
    let (window, ws, dir, _repo) = open(cx, Some("[ui]\nmenu_bar = \"never\"\n"));
    assert!(!bar_shown(cx, window), "never shown");
    tap_alt(cx, window);
    assert!(!bar_shown(cx, window), "a tap does nothing");
    let bar = bar(cx, &ws);
    assert_eq!(bar.read_with(cx, |b, _| b.focused_heading()), None);
    press(cx, window, "f10");
    assert_eq!(open_heading(cx, &ws), None, "F10 does nothing");
    press(cx, window, "alt-f");
    assert_eq!(open_heading(cx, &ws), None, "a mnemonic does nothing");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::alt());
    v.run_until_parked();
    assert!(!bar_shown(cx, window), "Alt held shows nothing");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_modifiers_change(Modifiers::default());
    v.run_until_parked();
    // The palette lists the setting's three choices; Always brings the bar back.
    let always = gitpoulpi_i18n::msg::settings_value::MENU_BAR_ALWAYS.get();
    let never = gitpoulpi_i18n::msg::settings_value::MENU_BAR_NEVER.get();
    let rows = cx.update(|_| {
        gitpoulpi_desktop::commands::palette::rows(
            "menu bar",
            gitpoulpi_app::palette::PaletteContext::default(),
        )
    });
    let labels: Vec<String> = rows.iter().map(|r| r.label.to_string()).collect();
    assert!(
        labels.iter().any(|l| l.contains(never)),
        "the palette lists Never: {labels:?}"
    );
    let row = rows
        .iter()
        .find(|r| r.label.contains(always))
        .unwrap_or_else(|| panic!("the palette lists Always: {labels:?}"))
        .clone();
    cx.update_window(window, |_, w, cx| (row.run)(w, cx))
        .unwrap();
    cx.run_until_parked();
    let text = std::fs::read_to_string(ConfigPaths::for_dir(dir.path()).desktop_file()).unwrap();
    assert!(text.contains("menu_bar = \"always\""), "written: {text}");
    assert!(bar_shown(cx, window), "the palette's Always showed the bar");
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
    let close = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| settings::close(w, cx))
            .unwrap();
        cx.run_until_parked();
    };

    // Always / When Alt is pressed / Never, in that order.
    set(cx, 0);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(text.contains("menu_bar = \"always\""), "written: {text}");
    // Settings covers the window below its title bar (the bar included): it shows once Settings closes.
    close(cx);
    assert!(bar_shown(cx, window), "Always shows the bar at once");
    press(cx, window, "ctrl-,");

    set(cx, 2);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(text.contains("menu_bar = \"never\""), "written: {text}");
    close(cx);
    assert!(!bar_shown(cx, window), "Never hides it");
    press(cx, window, "ctrl-,");

    set(cx, 1);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(text.contains("menu_bar = \"auto\""), "written: {text}");
    close(cx);
    assert!(
        !bar_shown(cx, window),
        "When Alt is pressed hides it until Alt"
    );
    tap_alt(cx, window);
    assert!(bar_shown(cx, window), "and Alt shows it");
}

/// One key chord or a sequence of them (`Ctrl+G d`), alternatives joined by ` / ` (`/ / Ctrl+F`): modifiers,
/// then one key (a single character or a named key). Never words, never a context in parentheses.
fn is_chord_cell(cell: &str) -> bool {
    const MODS: [&str; 6] = ["Ctrl+", "Alt+", "Shift+", "Cmd+", "Super+", "Meta+"];
    const NAMED: [&str; 17] = [
        "Enter",
        "Esc",
        "Tab",
        "BackTab",
        "Space",
        "Backspace",
        "Delete",
        "Insert",
        "Home",
        "End",
        "PageUp",
        "PageDown",
        "Up",
        "Down",
        "Left",
        "Right",
        "Plus",
    ];
    let chord = |c: &str| {
        let mut rest = c;
        while let Some(m) = MODS
            .iter()
            .find(|m| rest.starts_with(**m) && rest.len() > m.len())
        {
            rest = &rest[m.len()..];
        }
        let function = rest
            .strip_prefix('F')
            .is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)));
        (rest.chars().count() == 1 && !rest.contains(['(', ')']))
            || NAMED.contains(&rest)
            || function
    };
    cell.is_empty()
        || cell
            .split(" / ")
            .all(|alt| !alt.is_empty() && alt.split(' ').all(chord))
}

#[gpui_kit::test]
fn every_menu_shortcut_cell_is_a_key_chord_and_a_context_is_said_in_the_tooltip(
    cx: &mut TestAppContext,
) {
    assert!(is_chord_cell("Ctrl+G d") && is_chord_cell("/ / Ctrl+F") && is_chord_cell("Ctrl++"));
    assert!(!is_chord_cell("b (management tab)") && !is_chord_cell("double-click"));
    let (window, ws, _dir, _repo) = open(cx, ALWAYS);
    let bar = bar(cx, &ws);
    let heading = bounds(cx, window, "gp-menu-heading-0");
    click_at(cx, window, heading.center(), Modifiers::default());
    let count = bar.read_with(cx, |b, _| b.shown_menus().len());
    let mut cells: Vec<String> = Vec::new();
    let mut hinted: Option<(usize, Option<usize>, usize)> = None;
    for h in 0..count {
        // Every menu, opened by the pointer, and every submenu of it, opened by a click on its row.
        let cell = bounds(cx, window, &format!("gp-menu-heading-{h}"));
        hover_at(cx, window, cell.center());
        assert_eq!(open_heading(cx, &ws), Some(h));
        let rows = bar.read_with(cx, |b, _| b.current_rows());
        let menu = bar.read_with(cx, |b, _| b.shown_menus()[h].clone());
        cells.extend(bar.read_with(cx, |b, _| b.shown_texts()));
        for (ix, r) in rows.iter().enumerate() {
            match *r {
                Row::Submenu(g) => {
                    let row = bounds(cx, window, &format!("gp-bar-row-{ix}"));
                    click_at(cx, window, row.center(), Modifiers::default());
                    assert!(drawn(cx, window, "gp-bar-sub"), "the submenu opened");
                    cells.extend(bar.read_with(cx, |b, _| b.shown_texts()));
                    if hinted.is_none() {
                        hinted = menu.groups[g]
                            .items
                            .iter()
                            .position(|i| i.hint.is_some() && i.disabled.is_none())
                            .map(|i| (h, Some(ix), i));
                    }
                }
                Row::Item { .. } if hinted.is_none() => {
                    let item = menu.item_of(*r).expect("an item");
                    if item.hint.is_some() && item.disabled.is_none() {
                        hinted = Some((h, None, ix));
                    }
                }
                _ => {}
            }
        }
    }
    let bad: Vec<&String> = cells
        .iter()
        .filter_map(|t| t.split_once('\t').map(|(_, key)| (t, key)))
        .filter(|(_, key)| key.contains('(') || !is_chord_cell(key))
        .map(|(t, _)| t)
        .collect();
    assert!(
        bad.is_empty(),
        "shortcut cells that are not a key chord: {bad:?}"
    );
    let browse = gitpoulpi_i18n::msg::palette::SHORTCUT_B_MANAGEMENT_TAB.get();
    assert!(
        cells.iter().all(|t| !t.contains(browse)),
        "`{browse}` is no longer in a shortcut cell"
    );
    // A command reached in one place only says where in its tooltip, its row live.
    let (h, via, ix) = hinted.expect("a live command whose key is a context");
    let cell = bounds(cx, window, &format!("gp-menu-heading-{h}"));
    hover_at(cx, window, cell.center());
    let sel = match via {
        Some(sub) => {
            let row = bounds(cx, window, &format!("gp-bar-row-{sub}"));
            click_at(cx, window, row.center(), Modifiers::default());
            format!("gp-bar-row-1-{ix}")
        }
        None => format!("gp-bar-row-{ix}"),
    };
    assert!(!drawn(cx, window, "gp-menu-tip"));
    let row = bounds(cx, window, &sel);
    hover_at(cx, window, row.center());
    for _ in 0..2 {
        wait(cx, window, 900);
    }
    assert!(drawn(cx, window, "gp-menu-tip"), "the tooltip says where");
}
