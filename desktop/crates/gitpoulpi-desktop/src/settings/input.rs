//! The keys of the Settings screen: the registry's `preferences.*` keys (search, the previous and next
//! page) through the dispatcher, then the cursor keys of the list.

use gitpoulpi_app::keymap::{self, Ctx};
use gpui_kit::{App, KeystrokeEvent, Window};

use super::view::current;
use crate::commands::catalog::Command;
use crate::commands::{exec, keys, op_for};

/// A keystroke while Settings has the keyboard (the interceptor of `commands::keys` hands it over).
/// `true` when it was taken.
pub fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    let Some(chord) = keys::chord_of(&event.keystroke) else {
        return false;
    };
    let in_field = event.context_stack.iter().any(|c| c.contains("Input"));
    let command_chord = chord.mods.ctrl || chord.mods.alt;
    // The registry's keys of the Settings context: search, the previous and next page.
    if !in_field || command_chord {
        let km = keymap::current();
        let found = if command_chord {
            km.action_exact(Ctx::Preferences, chord)
        } else {
            km.action_for(Ctx::Preferences, chord)
        };
        if let Some(action) = found.filter(|a| op_for(Command::Action(*a)).is_some()) {
            exec::run(Command::Action(action), window, cx);
            return true;
        }
    }
    let key = event.keystroke.key.as_str();
    if in_field {
        // From the search field, Down goes to the list.
        let in_search = view.read(cx).search_focus(cx).is_focused(window);
        if in_search && key == "down" {
            view.update(cx, |v, cx| v.focus_list(window, cx));
            return true;
        }
        return false;
    }
    if event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
        return false;
    }
    view.update(cx, |v, cx| {
        match key {
            "up" => v.step(-1, cx),
            "down" => v.step(1, cx),
            "pageup" => v.step(-8, cx),
            "pagedown" => v.step(8, cx),
            "home" => v.step(-10_000, cx),
            "end" => v.step(10_000, cx),
            "enter" | "space" => v.activate(window, cx),
            "delete" => v.reset_selected_binding(window, cx),
            _ => return false,
        }
        true
    })
}
