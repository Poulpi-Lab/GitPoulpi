//! The keys of the Settings screen: the registry's `preferences.*` keys (search, the previous and next
//! page) through the dispatcher, then the cursor keys of the list.

use gitpoulpi_app::keymap::{self, Ctx};
use gitpoulpi_app::settings::Page;
use gpui_kit::{App, KeystrokeEvent, Window};

use super::view::{current, Zone};
use crate::commands::catalog::Command;
use crate::commands::{exec, keys, op_for};

/// A keystroke while Settings has the keyboard (the interceptor of `commands::keys` hands it over).
/// `true` when it was taken.
pub fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    // Any key puts out the flash of a jump.
    view.update(cx, |v, cx| v.clear_flash(cx));
    let Some(chord) = keys::chord_of(&event.keystroke) else {
        return false;
    };
    // A paste into the search line of an open dropdown (control characters dropped, one line).
    if crate::paste::is_paste_key(&event.keystroke)
        && view.read(cx).dropdown().is_some_and(|d| d.searchable())
    {
        if let Some(text) = crate::paste::clipboard_text(cx) {
            let text = crate::paste::clean(&text, crate::paste::Rule::OneLine, 0);
            if !text.is_empty() {
                view.update(cx, |v, cx| v.dropdown_type(&text, cx));
            }
        }
        return true;
    }
    // An open dropdown owns the keyboard: Up and Down move its highlight, Enter keeps it, Esc goes back.
    if view.read(cx).dropdown().is_some() && !event.keystroke.modifiers.modified() {
        // A long list (or an editable one) has a search line: what is typed narrows it.
        let searchable = view.read(cx).dropdown().is_some_and(|d| d.searchable());
        if searchable {
            if event.keystroke.key == "backspace" {
                view.update(cx, |v, cx| v.dropdown_backspace(cx));
                return true;
            }
            let typed = match event.keystroke.key.as_str() {
                "space" => Some(" ".to_string()),
                _ => event.keystroke.key_char.clone().filter(|c| !c.is_empty()),
            };
            if let Some(text) = typed.filter(|t| t.chars().all(|c| !c.is_control())) {
                view.update(cx, |v, cx| v.dropdown_type(&text, cx));
                return true;
            }
        }
        let step = match event.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            "pageup" => -(super::dropdown::VISIBLE_ROWS as isize),
            "pagedown" => super::dropdown::VISIBLE_ROWS as isize,
            "home" => -10_000,
            "end" => 10_000,
            "enter" | "space" => {
                view.update(cx, |v, cx| v.dropdown_commit(window, cx));
                return true;
            }
            "escape" => {
                view.update(cx, |v, cx| v.dropdown_cancel(cx));
                return true;
            }
            _ => return true,
        };
        view.update(cx, |v, cx| v.dropdown_move(step, cx));
        return true;
    }
    let in_field = event.context_stack.iter().any(|c| c.contains("Input"));
    let command_chord = chord.mods.ctrl || chord.mods.alt;
    // The window-level chords that open a popup over Settings, as the terminal UI's: help, the command
    // palette (it greys what would act behind Settings) and the workspace search.
    if command_chord || !in_field {
        let km = keymap::current();
        let global = [
            keymap::Action::GlobalHelp,
            keymap::Action::GlobalPalette,
            keymap::Action::GlobalWorkspaceSearch,
        ]
        .into_iter()
        .find(|a| km.action_exact(Ctx::Global, chord) == Some(*a));
        if let Some(action) = global.filter(|a| op_for(Command::Action(*a)).is_some()) {
            exec::run(Command::Action(action), window, cx);
            return true;
        }
    }
    // The registry's keys of the Settings context: search, the previous and next page, the list
    // commands; on the Integrations page also its own keys (`a`, `e`, `o`, `d`).
    if !in_field || command_chord {
        let km = keymap::current();
        let mut ctxs = vec![Ctx::Preferences];
        if view.read(cx).page() == Page::Integrations && view.read(cx).query().is_empty() {
            ctxs.push(Ctx::Integrations);
        }
        let found = ctxs.into_iter().find_map(|ctx| {
            if command_chord {
                km.action_exact(ctx, chord)
            } else {
                km.action_for(ctx, chord)
            }
        });
        if let Some(action) = found.filter(|a| op_for(Command::Action(*a)).is_some()) {
            exec::run(Command::Action(action), window, cx);
            return true;
        }
    }
    let key = event.keystroke.key.as_str();
    // Esc closes the panel (asking first about unsaved work); in the search field it first clears the
    // search, and the sub-views of a page keep their own Esc.
    if key == "escape" && !event.keystroke.modifiers.modified() {
        // The search popup is modal: Esc closes it, and the box with it.
        if view.read(cx).popup().is_some() {
            view.update(cx, |v, cx| {
                v.close_popup(window, cx);
                v.focus_list(window, cx);
            });
            return true;
        }
        let owned = !in_field && {
            let v = view.read(cx);
            (!v.auth_results().is_empty() && v.page() == Page::RepoAuth)
                || (v.in_steps() && v.page() == Page::Sequences)
                || (v.keys_conflicts_shown() && v.page() == Page::Keybindings)
        };
        if !owned {
            super::view::request_close(window, cx);
            return true;
        }
    }
    if in_field {
        // From the search field, Down goes to the list.
        let in_search = view.read(cx).search_focus(cx).is_focused(window);
        if in_search && view.read(cx).popup().is_some() {
            let step = match key {
                "down" => 1,
                "up" => -1,
                "tab" if event.keystroke.modifiers.shift => -1,
                "tab" => 1,
                "pagedown" => super::search_popup::VISIBLE_ROWS as isize,
                "pageup" => -(super::search_popup::VISIBLE_ROWS as isize),
                _ => return false,
            };
            view.update(cx, |v, cx| v.popup_move(step, cx));
            return true;
        }
        if in_search && key == "down" {
            view.update(cx, |v, cx| v.focus_list(window, cx));
            return true;
        }
        return false;
    }
    if event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
        return false;
    }
    // The popup owns the keys while it is up, wherever the keyboard is.
    if view.read(cx).popup().is_some() {
        let step = match key {
            "down" => 1,
            "up" => -1,
            "tab" if event.keystroke.modifiers.shift => -1,
            "tab" => 1,
            _ => 0,
        };
        if step != 0 {
            view.update(cx, |v, cx| v.popup_move(step, cx));
            return true;
        }
        if key == "enter" {
            view.update(cx, |v, cx| v.popup_commit(window, cx));
            return true;
        }
    }
    let zone = view.read(cx).zone();
    let shift = event.keystroke.modifiers.shift;
    view.update(cx, |v, cx| {
        match key {
            "tab" => v.cycle_zone(shift, cx),
            "q" => {
                super::view::request_close(window, cx);
            }
            "up" | "k" if zone == Zone::Sections => v.step_section(-1, window, cx),
            "down" | "j" if zone == Zone::Sections => v.step_section(1, window, cx),
            "enter" | "space" | "right" | "l" if zone == Zone::Sections => v.enter_rows(cx),
            // On the strip of profile chips Left and Right walk the chips.
            "left" | "h" | "right" | "l"
                if zone == Zone::Rows
                    && v.on_strip()
                    && v.step_profile(if matches!(key, "left" | "h") { -1 } else { 1 }, cx) => {}
            "right" | "l" if zone == Zone::List => v.enter_detail(cx),
            "left" | "h" if zone != Zone::Sections => v.leave_rows(cx),
            "up" | "k" => v.step(-1, cx),
            "down" | "j" => v.step(1, cx),
            "pageup" => v.step(-8, cx),
            "pagedown" => v.step(8, cx),
            "home" => v.step(-10_000, cx),
            "end" => v.step(10_000, cx),
            // Space ticks the checkbox before a number box; Enter types the number.
            "space" if zone == Zone::Rows && v.toggle_number_switch(window, cx) => {}
            "enter" | "space" => v.activate(window, cx),
            // Esc on the steps face of the Sequences page goes back to the sequences.
            "escape" if !v.auth_results().is_empty() && v.page() == Page::RepoAuth => {
                v.close_auth_results(cx)
            }
            "escape" if v.in_steps() && v.page() == Page::Sequences => v.close_steps(cx),
            "escape" if v.page() == Page::Keybindings && v.keys_leave_conflicts(cx) => {}
            // The Keybindings page's own keys: add, remove, unbind, reset, reset all, search, conflicts.
            _ if zone == Zone::Rows && v.keys_key(key, shift, window, cx) => {}
            _ => return false,
        }
        true
    })
}
