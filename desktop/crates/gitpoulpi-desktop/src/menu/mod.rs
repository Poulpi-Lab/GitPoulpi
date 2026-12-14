//! The application menu bar (File, Edit, View, Repository, Branch, Git, Hosting, Tools, Help),
//! generated from the shared registry: `model` lays the palette catalogue out in menus, `bar` draws it.
//!
//! Reachable by keyboard: F10 opens the first menu, Alt + a heading's mnemonic opens that one (when no
//! action holds the chord), and Alt tapped alone puts the keyboard on the bar ([`alt_tapped`]).
//! With `ui.menu_bar = "never"` none of them does anything: the command palette reaches every command.

pub mod bar;
pub mod cascade;
pub mod look;
pub mod model;

pub use bar::MenuBar;

use gitpoulpi_app::keymap::chord::{Key, KeyChord};
use gitpoulpi_config::MenuBarPref;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Entity, Global, Modifiers, Window};

/// The main window's menu bar, for the keystroke interceptor.
struct MenuHandle(gpui_kit::WeakEntity<MenuBar>);
impl Global for MenuHandle {}

/// Makes `bar` the one F10 and the mnemonics reach.
pub fn register(bar: &Entity<MenuBar>, cx: &mut App) {
    cx.set_global(MenuHandle(bar.downgrade()));
}

fn bar_of(cx: &App) -> Option<Entity<MenuBar>> {
    cx.try_global::<MenuHandle>().and_then(|h| h.0.upgrade())
}

/// What a chord does to the menu bar: F10 opens the first menu, Alt + a mnemonic opens that menu.
/// `true` when the chord was taken.
pub fn handle_chord(chord: KeyChord, window: &mut Window, cx: &mut App) -> bool {
    let Some(bar) = bar_of(cx) else {
        return false;
    };
    if crate::prefs::PrefsStore::get(cx).menu_bar() == MenuBarPref::Never {
        return false;
    }
    let m = chord.mods;
    match chord.key {
        Key::F(10) if !m.ctrl && !m.alt && !m.shift => {
            bar.update(cx, |b, cx| b.open_first(window, cx));
            true
        }
        Key::Char(c) if m.alt && !m.ctrl && !m.shift => {
            bar.update(cx, |b, cx| b.open_mnemonic(c, window, cx))
        }
        _ => false,
    }
}

/// Whether `ks` is Alt tapped alone: the toolkit sends a lone modifier pressed and released with nothing in
/// between as a keystroke of its own (`alt`, no modifiers).
pub fn is_alt_tap(ks: &gpui_kit::Keystroke) -> bool {
    ks.key == "alt" && ks.modifiers == Modifiers::default()
}

/// Alt tapped alone: the menu bar takes the keyboard (or gives it back, [`bar::MenuBar::alt_tapped`]),
/// unless a dialog or Settings covers it. `true` when the bar took the tap.
pub fn alt_tapped(window: &mut Window, cx: &mut App) -> bool {
    let Some(bar) = bar_of(cx) else {
        return false;
    };
    if crate::prefs::PrefsStore::get(cx).menu_bar() == MenuBarPref::Never
        || window.has_active_dialog(cx)
        || crate::settings::current(cx).is_some()
    {
        return false;
    }
    bar.update(cx, |b, cx| b.alt_tapped(window, cx));
    true
}
