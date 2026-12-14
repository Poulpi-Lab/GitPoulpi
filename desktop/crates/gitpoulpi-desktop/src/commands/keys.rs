//! Key bindings: GPUI keystrokes become `KeyChord`s, are resolved with the shared keymap in the key
//! context of the focused pane (then `global`), and run through the one dispatcher.
//!
//! The keymap is the terminal UI's: `[keybindings]` of `config.toml` overrides it the same way. One
//! interceptor sees every keystroke before GPUI's own bindings:
//!
//! - while a dialog, a menu or a picker is open it stays out of the way (the popup owns the keyboard);
//! - in a text field it only takes chords that cannot be typing (Ctrl / Alt / function keys), and
//!   leaves the field's own editing keys alone;
//! - a command that the desktop does not implement yet answers "not available yet" when its chord
//!   carries Ctrl or Alt (or is a function key); a bare key bound to such a command is left to the
//!   panel under the pointer, which handles its own navigation keys.

use gitpoulpi_app::keymap::chord::{Key, KeyChord, Mods};
use gitpoulpi_app::keymap::conflict::{install_transport, KeyTransport};
use gitpoulpi_app::keymap::{self, Action, Ctx, Keymap, KeymapIssue};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Global, Keystroke, KeystrokeEvent, Window};

use super::catalog::Command;
use super::context::window_state;
use super::exec;
use super::ops::op_for;
use super::picker;
use super::status;

/// The chord a keystroke spells, normalized like the terminal's. `None` for a key with no chord form
/// (a bare modifier, the Super key off macOS, an AltGr character).
pub fn chord_of(ks: &Keystroke) -> Option<KeyChord> {
    let m = &ks.modifiers;
    if m.platform && !cfg!(target_os = "macos") {
        return None;
    }
    let mut mods = Mods {
        ctrl: m.control || (cfg!(target_os = "macos") && m.platform),
        alt: m.alt,
        shift: m.shift,
    };
    let typed = !mods.ctrl && !mods.alt;
    let key = match ks.key.as_str() {
        "enter" => Key::Enter,
        "escape" => Key::Esc,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "insert" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "space" => Key::Space,
        "menu" => Key::Menu,
        name => {
            if let Some(n) = name
                .strip_prefix('f')
                .and_then(|n| n.parse::<u8>().ok())
                .filter(|n| (1..=24).contains(n))
            {
                Key::F(n)
            } else {
                // What the key types wins when the user is typing (`?` is Shift+/), else the key itself.
                let text = if typed { ks.key_char.as_deref() } else { None };
                let mut chars = text.unwrap_or(name).chars();
                let (Some(c), None) = (chars.next(), chars.next()) else {
                    return None;
                };
                if c.is_alphabetic() {
                    if c.is_uppercase() {
                        mods.shift = true;
                    }
                    Key::Char(c.to_lowercase().next().unwrap_or(c))
                } else {
                    // A symbol carries its own shift; Ctrl+Alt+symbol is how AltGr arrives.
                    mods.shift = false;
                    if mods.ctrl && mods.alt {
                        return None;
                    }
                    Key::Char(c)
                }
            }
        }
    };
    Some(KeyChord::new(mods, key).class())
}

/// A chord that can only be a command, never text: Ctrl or Alt held, or a function key.
fn is_command_chord(chord: KeyChord) -> bool {
    chord.mods.ctrl || chord.mods.alt || matches!(chord.key, Key::F(_))
}

/// The editing keys a text field handles itself: a command bound to one is left to the field.
fn is_field_editing(chord: KeyChord) -> bool {
    match chord.key {
        Key::Char(c) if chord.mods.ctrl && !chord.mods.alt => "acvxzy".contains(c),
        Key::Char(_) | Key::Space => false,
        Key::F(_) => false,
        // Alt+Enter is a send key (`md_editor.submit`, `composer.commit`, `compose.apply`), not editing.
        Key::Enter if chord.mods.alt => false,
        _ => true,
    }
}

/// The first key of a two-key chord was pressed: the next key is looked up in this context.
#[derive(Default)]
struct PendingPrefix(Option<Ctx>);
impl Global for PendingPrefix {}

/// Starts a two-key chord in `ctx` (`Ctx::GitPrefix` or `Ctx::NavPrefix`).
pub fn begin_prefix(ctx: Ctx, cx: &mut App) {
    cx.set_global(PendingPrefix(Some(ctx)));
    // The hint is the status line's own while the prefix waits (`pending_hint`): drop whatever it said.
    status::clear(cx);
    cx.refresh_windows();
}

/// The hint strip of the pending prefix chord: the terminal UI's own list, every key of the mode with what
/// it does and Esc to cancel. `None` while no prefix waits.
pub fn pending_hint(cx: &App) -> Option<String> {
    if super::dialog_badges::armed(cx) {
        return Some(super::dialog_badges::hint(cx));
    }
    let ctx = cx.try_global::<PendingPrefix>().and_then(|p| p.0)?;
    #[cfg(feature = "ai")]
    let ai_on = crate::ai::enabled();
    #[cfg(not(feature = "ai"))]
    let ai_on = false;
    Some(super::prefix_hint::prefix_hint(
        &keymap::current(),
        ctx,
        ai_on,
    ))
}

/// The pending hint as the terminal UI's footer rows: wrapped to `cols` columns, at most four, a `Ctrl+N` line
/// that left keys out closing with `?=all keys`. `None` while no prefix waits.
pub fn pending_hint_rows(cols: usize, cx: &App) -> Option<Vec<String>> {
    if super::dialog_badges::armed(cx) {
        return Some(super::prefix_hint::wrap_hint(
            &super::dialog_badges::hint(cx),
            cols.max(1),
        ));
    }
    let ctx = cx.try_global::<PendingPrefix>().and_then(|p| p.0)?;
    #[cfg(feature = "ai")]
    let ai_on = crate::ai::enabled();
    #[cfg(not(feature = "ai"))]
    let ai_on = false;
    Some(super::prefix_hint::prefix_hint_rows(
        &keymap::current(),
        ctx,
        ai_on,
        cols,
    ))
}

fn take_prefix(cx: &mut App) -> Option<Ctx> {
    let pending = cx.try_global::<PendingPrefix>().and_then(|p| p.0)?;
    cx.set_global(PendingPrefix(None));
    // The hint and the badges go with the prefix.
    cx.refresh_windows();
    Some(pending)
}

/// Whether the navigation prefix (`Ctrl+N`) waits for its second key: the panes wear their badges.
pub fn nav_pending(cx: &App) -> bool {
    cx.try_global::<PendingPrefix>()
        .and_then(|p| p.0)
        .is_some_and(|c| c == Ctx::NavPrefix)
}

/// What a keystroke resolves to.
#[derive(Debug, PartialEq)]
pub enum Resolved {
    /// A command to run.
    Command(Action),
    /// Nothing is bound.
    Nothing,
}

/// The action `chord` triggers, the pane's own context before `global`. A chord with Ctrl or Alt held
/// needs an exact binding (the keymap's lenient matching would take `Alt+F` for the bare `f`, and
/// `Ctrl+N` for the Log's `n`), except that an extra Shift is tolerated (`Ctrl+Shift+P` fires a
/// `Ctrl+P` binding unless it has its own). Any other chord is matched as the terminal UI does:
/// exact bindings first, then the keymap's lenient match.
pub fn resolve(km: &Keymap, pane: Ctx, chord: KeyChord) -> Resolved {
    let mut contexts = vec![pane];
    // The merge view's A / B / Base panes and cards also take the view's own chords (F7, Alt+S, ...).
    if matches!(pane, Ctx::MergeSides | Ctx::MergeCard) {
        contexts.push(Ctx::Merge);
    }
    // Picking a column leaves the rest of the Log's keys where they were.
    if pane == Ctx::LogColumns {
        contexts.push(Ctx::Log);
    }
    if pane != Ctx::Global {
        contexts.push(Ctx::Global);
    }
    // The column mode spells its previous-column key `Shift+BackTab`; a window sends `Shift+Tab`.
    let chord = if pane == Ctx::LogColumns && chord.key == Key::Tab && chord.mods.shift {
        KeyChord::new(chord.mods, Key::BackTab)
    } else {
        chord
    };
    let exact = |c: KeyChord| contexts.iter().find_map(|ctx| km.action_exact(*ctx, c));
    let found = if is_command_chord(chord) {
        exact(chord)
            .or_else(|| {
                chord
                    .mods
                    .shift
                    .then(|| {
                        exact(KeyChord::new(
                            Mods {
                                shift: false,
                                ..chord.mods
                            },
                            chord.key,
                        ))
                    })
                    .flatten()
            })
            // A Ctrl or Alt chord of a key that is not a letter (Space, Enter, an arrow) that nothing holds
            // exactly falls to the focused pane's binding of the bare key, as the terminal UI's lenient match
            // does: `Ctrl+Space` in the diff stages the hunk (`diff.stage_hunk`, Space). Letters stay exact
            // (`Ctrl+N` is not the Log's `n`).
            .or_else(|| {
                (!matches!(chord.key, Key::Char(_)) && pane != Ctx::Global)
                    .then(|| km.action_for(pane, chord))
                    .flatten()
            })
    } else {
        exact(chord).or_else(|| contexts.iter().find_map(|ctx| km.action_for(*ctx, chord)))
    };
    // Alt+G arranges the dialog on top from anywhere, as the terminal's frame takes it whenever a dialog is up
    // (the palette's other keys belong to the palette).
    let found = found.or_else(|| {
        (km.action_exact(Ctx::Palette, chord) == Some(Action::PaletteArrange))
            .then_some(Action::PaletteArrange)
    });
    // The terminal UI tests the Undo history's chord before the undo offer's, leniently
    // (`event_loop/input/keys_normal.rs`, `km.is(GlobalUndoHistory)` first): `Alt+Z` is a subset of
    // `Alt+Shift+Z`, so the offer's own chord opens the history there. The key does the same here; the
    // palette's `Undo: Restore the Branch...` row still asks for the offer.
    let found = match found {
        Some(Action::GlobalUndoOffer) if km.chord_is(Action::GlobalUndoHistory, chord) => {
            Some(Action::GlobalUndoHistory)
        }
        other => other,
    };
    found.map_or(Resolved::Nothing, Resolved::Command)
}

fn in_popup(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    window.has_active_dialog(cx)
        || event
            .context_stack
            .iter()
            .any(|c| c.contains("GpPicker") || c.contains("GpMenu") || c.contains("PopupMenu"))
}

/// The keyboard twin of the dialog frame (the terminal's `dialog_frame_key`), before any dialog or picker
/// reads the key: `Alt+G` (`palette.arrange`) arranges the dialog on top; `Ctrl+N` over a dialog puts a
/// badge on each of its controls (`dialog_badges`), and the key after it presses that control, `m`
/// (`nav_prefix.arrange_dialog`) arranges the dialog, anything else (Esc included) cancels.
fn dialog_frame_key(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    use super::dialog_badges;
    use gitpoulpi_i18n::msg::dialog_frame as frame;
    use gitpoulpi_i18n::msg::input as input_msg;
    let ks = &event.keystroke;
    let framed = crate::movable::any_live(cx);
    if !framed && !settings_badges(event, cx) {
        dialog_badges::disarm(window, cx);
        return false;
    }
    let Some(chord) = chord_of(ks) else {
        return false;
    };
    let km = keymap::current();
    if framed && km.action_exact(Ctx::Palette, chord) == Some(Action::PaletteArrange) {
        dialog_badges::disarm(window, cx);
        crate::movable::arrange_top(window, cx);
        status::set(cx, frame::ARRANGING.get());
        return true;
    }
    if dialog_badges::armed(cx) {
        dialog_badges::disarm(window, cx);
        status::clear(cx);
        match km.action_for(Ctx::NavPrefix, chord) {
            Some(Action::NavArrangeDialog) if framed => {
                status::set(cx, frame::ARRANGING.get());
                crate::movable::arrange_top(window, cx);
            }
            // Settings covers the window: only the app-wide keys of the mode work over it (the terminal
            // UI's `navigation`: theme, language, graph colours and tints, About, help); the others say
            // why they do nothing.
            Some(
                action @ (Action::NavChangeTheme
                | Action::NavChangeLanguage
                | Action::NavChangeGraphColorTheme
                | Action::NavToggleGraphRowTints
                | Action::NavOpenAbout
                | Action::NavToggleHelp),
            ) if !framed => {
                exec::run(Command::Action(action), window, cx);
            }
            Some(_) if !framed => status::set(
                cx,
                gitpoulpi_i18n::msg::palette::WHY_CLOSE_SETTINGS_FIRST.get(),
            ),
            // Another key of the mode means nothing over a dialog.
            Some(_) => status::set(cx, input_msg::CANCELED.get()),
            None => match chord.key {
                Key::Char(c) if !chord.mods.alt => {
                    if !dialog_badges::press(c, window, cx) {
                        status::set(cx, input_msg::NAVIGATION_CANCELED.get());
                    }
                }
                _ => status::set(cx, input_msg::CANCELED.get()),
            },
        }
        cx.refresh_windows();
        return true;
    }
    if km.action_exact(Ctx::Global, chord) == Some(Action::GlobalNavPrefix) {
        status::clear(cx);
        dialog_badges::arm(window, cx);
        cx.refresh_windows();
        return true;
    }
    false
}

/// Whether `Ctrl+N` badges the Settings screen's controls (the terminal UI's Settings `nav_targets`):
/// Settings is open with the keyboard and none of its own surfaces owns the keys (a field being typed into,
/// an open dropdown, the search popup, a form or the shortcut capture keep their own `Ctrl+N`, as the
/// terminal's `nav_blocked`). While the badges are up the next key is theirs, wherever it lands.
fn settings_badges(event: &KeystrokeEvent, cx: &mut App) -> bool {
    let Some(view) = crate::settings::current(cx) else {
        return false;
    };
    if super::dialog_badges::armed(cx) {
        return true;
    }
    let stack = &event.context_stack;
    let v = view.read(cx);
    stack.iter().any(|c| c.contains(crate::settings::CONTEXT))
        && !stack.iter().any(|c| {
            c.contains("Input")
                || c.contains("GpForm")
                || c.contains("GpMenu")
                || c.contains(crate::settings::capture::CONTEXT)
        })
        && v.dropdown().is_none()
        && v.popup().is_none()
}

fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    // Alt tapped alone: the menu bar takes the keyboard (`ui.menu_bar`).
    if crate::menu::is_alt_tap(&event.keystroke) && crate::menu::alt_tapped(window, cx) {
        cx.stop_propagation();
        return;
    }
    // Ctrl+V and Shift+Insert paste into the text input that has the keyboard, with that field's rules (a
    // Settings dropdown has its own search line: it takes the key itself).
    if crate::paste::is_paste_key(&event.keystroke)
        && !crate::settings::current(cx).is_some_and(|v| v.read(cx).dropdown().is_some())
        && crate::paste::paste_into_focused(window, cx)
    {
        cx.stop_propagation();
        return;
    }
    // Text dragged in a read-only view: Ctrl+C copies it, Esc drops it first (the terminal UI's
    // `screen_text`), wherever the keyboard is.
    if crate::util::select_text::on_key(event, window, cx) {
        cx.stop_propagation();
        return;
    }
    // The dialog frame's arrange mode takes every key (the terminal's `frame::on_key`).
    if crate::movable::on_key(&event.keystroke, window, cx) {
        cx.stop_propagation();
        return;
    }
    // Alt+G and `Ctrl+N m` arrange the dialog on top, the palette and the pickers included.
    if dialog_frame_key(event, window, cx) {
        cx.stop_propagation();
        return;
    }
    // The About is modal: its keys are its own while it is open, even when the keyboard is not inside it.
    if let Some(about) = crate::info::current(cx) {
        let ks = &event.keystroke;
        let plain = !(ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform)
            || crate::paste::is_paste_key(ks);
        if plain && window.has_active_dialog(cx) && about.read(cx).takes_window_keys(window, cx) {
            let ks = ks.clone();
            about.update(cx, |v, cx| v.take_key(&ks, window, cx));
            cx.stop_propagation();
            return;
        }
    }
    // Ctrl+Plus / Ctrl+Minus / Ctrl+0 zoom the window wherever the focus is (a dialog, the palette,
    // Settings, a text field).
    if let Some(step) = crate::zoom::step_of(&event.keystroke) {
        cx.stop_propagation();
        crate::zoom::run(step, cx);
        return;
    }
    // The rewrite workbench's script editor owns its keys (Tab, F5, Esc, the text): the terminal UI's
    // `on_script_key` sees every key before the keymap.
    #[cfg(feature = "history-rewrite")]
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::history::rewrite::script_editor::CONTEXT))
    {
        return;
    }
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::help::CONTEXT))
    {
        // The help overlay: the terminal UI's keys (tabs, scroll, the filter's Esc, the help key).
        if crate::help::on_keystroke(event, window, cx) {
            cx.stop_propagation();
        }
        return;
    }
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(picker::CONTEXT))
    {
        let ks = &event.keystroke;
        // Alt+K in the command palette: the shortcut of the highlighted command.
        if let Some(chord) = chord_of(ks) {
            let in_palette = picker::current(cx).is_some_and(|p| p.read(cx).is_palette());
            if in_palette
                && keymap::current().action_exact(Ctx::Palette, chord)
                    == Some(Action::PaletteConfigureShortcut)
            {
                cx.stop_propagation();
                exec::run(
                    Command::Action(Action::PaletteConfigureShortcut),
                    window,
                    cx,
                );
                return;
            }
        }
        if !ks.modifiers.control
            && picker::segment_key(&ks.key, ks.modifiers.alt, ks.modifiers.shift, cx)
        {
            cx.stop_propagation();
            return;
        }
        if !ks.modifiers.control && picker::reorder_key(&ks.key, ks.modifiers.alt, window, cx) {
            cx.stop_propagation();
            return;
        }
        if picker::navigate(&ks.key, ks.modifiers.control && !ks.modifiers.alt, cx) {
            cx.stop_propagation();
        }
        return;
    }
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::panels::workspaces::search::CONTEXT))
    {
        // The workspace search: Up / Down move, Alt+1 to Alt+8 toggle the kinds.
        let ks = &event.keystroke;
        if crate::panels::workspaces::search::navigate(
            &ks.key,
            ks.modifiers.control && !ks.modifiers.alt,
            ks.modifiers.alt && !ks.modifiers.control,
            cx,
        ) {
            cx.stop_propagation();
        }
        return;
    }
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::meta::view::CONTEXT))
    {
        // The metadata picker: the filter has the focus first, Down enters the list (Space toggles only
        // there), Tab steps filter, list and buttons.
        let ks = &event.keystroke;
        if crate::meta::view::navigate(
            &ks.key,
            ks.modifiers.control,
            ks.modifiers.shift,
            window,
            cx,
        ) {
            cx.stop_propagation();
        }
        return;
    }
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::settings::capture::CONTEXT))
    {
        // The shortcut capture takes every key, Esc included.
        if crate::settings::capture::on_keystroke(event, window, cx) {
            cx.stop_propagation();
        }
        return;
    }
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::settings::CONTEXT))
    {
        // Settings is open: its own keys (the page, the rows, the search field). A form drawn inside a
        // page (the Integrations page's connect form) keeps its keys.
        if event.context_stack.iter().any(|c| c.contains("GpForm")) {
            return;
        }
        if crate::settings::on_keystroke(event, window, cx) {
            cx.stop_propagation();
        }
        return;
    }
    if event.context_stack.iter().any(crate::history::owns_context) {
        // The reword and rebase popups: their own keys, resolved in the `reword` / `rebase` contexts.
        if crate::history::on_keystroke(event, window, cx) {
            cx.stop_propagation();
        }
        return;
    }
    #[cfg(feature = "ai")]
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::ai::compose::CONTEXT))
    {
        // The commit composer's review owns its keys (and swallows the other plain ones); a command chord it
        // does not use (Ctrl+P ...) goes on to the window.
        if let Some(chord) = chord_of(&event.keystroke) {
            if crate::ai::compose::on_keystroke(chord, window, cx) {
                cx.stop_propagation();
                return;
            }
        }
    }
    // Escape in a form's "Write with AI" panel belongs to the panel, not to the dialog around it.
    if event.keystroke.key == "escape"
        && !event.keystroke.modifiers.modified()
        && window.has_active_dialog(cx)
        && (crate::form_dialog::ai::escape(window, cx)
            || crate::form_dialog::escape_box(window, cx))
    {
        cx.stop_propagation();
        return;
    }
    // An open list hanging from its field takes its keys before any pane binding.
    if crate::combo_popup::on_keystroke(event, cx) {
        cx.stop_propagation();
        return;
    }
    if in_popup(event, window, cx) {
        super::count::clear(cx);
        return;
    }

    let Some(chord) = chord_of(&event.keystroke) else {
        return;
    };
    // A digit in a list pane starts or extends a vim count (`3j`); any other key spends it (the key after
    // a `Ctrl+G` / `Ctrl+N` prefix is the prefix's, it carries none).
    if cx.try_global::<PendingPrefix>().and_then(|p| p.0).is_some() {
        super::count::clear(cx);
    } else if super::count::on_key(event, cx) {
        cx.stop_propagation();
        return;
    }
    // Esc stops a running AI request ("Esc cancels" in its status line).
    #[cfg(feature = "ai")]
    if chord.key == Key::Esc && !chord.mods.ctrl && !chord.mods.alt && crate::ai::cancel() {
        cx.stop_propagation();
        return;
    }
    // The Radar's own letters (`r`, `o`, `p`, ...) are its keys, not the global ones; the key after a
    // `Ctrl+G` / `Ctrl+N` prefix is the prefix's, as in the terminal UI's Radar.
    if !is_command_chord(chord)
        && cx.try_global::<PendingPrefix>().and_then(|p| p.0).is_none()
        && event
            .context_stack
            .iter()
            .any(|c| c.contains(crate::panels::radar::CONTEXT))
    {
        return;
    }
    let in_field = event.context_stack.iter().any(|c| c.contains("Input"));

    // The second key of a Ctrl+G / Ctrl+N chord.
    if let Some(prefix) = take_prefix(cx) {
        cx.stop_propagation();
        status::clear(cx);
        if chord.key == Key::Esc {
            return;
        }
        if let Some(action) = keymap::current().action_for(prefix, chord) {
            exec::run(Command::Action(action), window, cx);
            return;
        }
        // Not a key of the mode: a badge the panes wore focuses its pane.
        if prefix == Ctx::NavPrefix {
            if let Key::Char(c) = chord.key {
                // The Radar's own parts wear the badges while it is the tab on screen.
                if let Some(radar) = crate::app::tabs::shell_of(cx).and_then(|s| {
                    let s = s.read(cx);
                    (s.active_tab() == crate::app::tabs::model::Which::Radar)
                        .then(|| s.radar().cloned())
                        .flatten()
                }) {
                    // Not one of its letters: the tab strip's badges below still answer.
                    if radar.update(cx, |r, cx| r.nav_press(c, window, cx)) {
                        return;
                    }
                }
                if let Some(target) = super::nav_badges::target_of(c, cx) {
                    if let Some(ws) = crate::app::workspace_of(cx) {
                        ws.update(cx, |ws, cx| ws.focus_nav_target(target, window, cx));
                    }
                }
            }
        }
        return;
    }

    if in_field && (!is_command_chord(chord) || is_field_editing(chord)) {
        return;
    }
    // The conversation and review views have bare keys of their own (`r` replies, `m` loads older,
    // `f` finishes the review ...) that the global keys would shadow: they go to the view, the commands
    // that carry Ctrl, Alt or a function key stay with the dispatcher.
    if !is_command_chord(chord)
        && event.context_stack.iter().any(|c| {
            [
                crate::panels::item::CONTEXT,
                crate::panels::review::CONTEXT,
                crate::panels::board::CONTEXT,
            ]
            .iter()
            .any(|k| c.contains(k))
        })
    {
        return;
    }

    let km = keymap::current();
    let state = window_state(window, cx);
    let pane = state.pane;
    // `Esc` and `Enter` end the Log's column mode (the keys the terminal UI's mode takes first).
    if pane == Ctx::LogColumns
        && matches!(chord.key, Key::Esc | Key::Enter)
        && !chord.mods.ctrl
        && !chord.mods.alt
    {
        cx.stop_propagation();
        super::log_ops::leave_column_pick(window, cx);
        return;
    }
    // Enter or `l` in the Log on a commit: into its changed files (the terminal UI's "Enter to browse",
    // `keys_normal_nav.rs`), unless a binding holds the key.
    if pane == Ctx::Log
        && chord.mods == Mods::NONE
        && matches!(chord.key, Key::Enter | Key::Char('l'))
        && km.action_exact(Ctx::Log, chord).is_none()
        && km.action_exact(Ctx::Global, chord).is_none()
        // Only the list itself: a menu, popup or dialog over it (its own Enter runs the row) keeps the key.
        && !window.has_active_dialog(cx)
        && crate::app::workspace_of(cx).is_some_and(|ws| {
            gpui_kit::Focusable::focus_handle(ws.read(cx).log.read(cx), cx).is_focused(window)
                && ws.read(cx).log.read(cx).ref_popup().is_none()
                && ws.update(cx, |ws, cx| ws.browse_commit_files(window, cx))
        })
    {
        cx.stop_propagation();
        return;
    }
    // `c` in the Log: the WIP row's field takes the keyboard (the terminal UI's key, `keys_normal.rs`), unless
    // a binding holds the key. The palette's "Edit WIP commit message in the Log" is its twin.
    if pane == Ctx::Log
        && chord.mods == Mods::NONE
        && chord.key == Key::Char('c')
        && km.action_exact(Ctx::Log, chord).is_none()
        && km.action_exact(Ctx::Global, chord).is_none()
        && !window.has_active_dialog(cx)
        && crate::app::workspace_of(cx).is_some_and(|ws| {
            let log = ws.read(cx).log.read(cx);
            gpui_kit::Focusable::focus_handle(log, cx).is_focused(window)
                && log.ref_popup().is_none()
                && log.has_wip_row()
        })
    {
        cx.stop_propagation();
        if let Some(ws) = crate::app::workspace_of(cx) {
            ws.update(cx, |ws, cx| ws.edit_wip_message(window, cx));
        }
        return;
    }
    // A maximized Refs section: `Esc` in the pane puts the sections back (the terminal UI's key).
    if pane == Ctx::Refs
        && chord.key == Key::Esc
        && !chord.mods.ctrl
        && !chord.mods.alt
        && crate::app::workspace_of(cx).is_some_and(|ws| {
            ws.update(cx, |ws, cx| {
                ws.refs.update(cx, |r, cx| r.restore_sections(cx))
            })
        })
    {
        cx.stop_propagation();
        return;
    }
    // `Esc` in the Refs pane clears an applied filter (the terminal UI's key).
    if pane == Ctx::Refs
        && chord.key == Key::Esc
        && !chord.mods.ctrl
        && !chord.mods.alt
        && crate::app::workspace_of(cx).is_some_and(|ws| {
            ws.update(cx, |ws, cx| {
                ws.refs.update(cx, |r, cx| {
                    let filtered = !r.query().is_empty();
                    if filtered {
                        r.clear_filter(window, cx);
                    }
                    filtered
                })
            })
        })
    {
        cx.stop_propagation();
        return;
    }
    // `Esc` with the keyboard in the Refs pane or the Log while a diff fills the centre goes straight back to
    // the main view (the terminal UI's key), not to the diff first.
    if matches!(pane, Ctx::Refs | Ctx::Log)
        && chord.key == Key::Esc
        && !chord.mods.ctrl
        && !chord.mods.alt
        && !window.has_active_dialog(cx)
        && crate::app::workspace_of(cx).is_some_and(|ws| {
            ws.update(cx, |ws, cx| {
                let open = ws.diff_is_open();
                if open {
                    ws.close_diff(window, cx);
                }
                open
            })
        })
    {
        cx.stop_propagation();
        return;
    }
    // The Log's `+N` popup: the Refs keys that mark a drop source and drop the marked ref act on its
    // selected row (`m` is the Log's own file-mode key otherwise). Only a pinned popup, whose row is
    // highlighted: one the pointer opened must not steal `m` (the terminal UI's rule).
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(crate::panels::log::POPUP_CONTEXT))
        && crate::app::workspace_of(cx)
            .is_some_and(|ws| ws.read(cx).log.read(cx).popup_from_keyboard())
    {
        if let Some(action @ (Action::RefsMarkDrop | Action::RefsDropMarked)) =
            km.action_exact(Ctx::Refs, chord)
        {
            cx.stop_propagation();
            exec::run(Command::Action(action), window, cx);
            return;
        }
    }
    // `/` in the Log (its own keys hold nothing on it): the Refs filter, as `/` is in the Refs pane. The Log's
    // own search stays on `f`.
    if pane == Ctx::Log
        && km.action_exact(Ctx::Log, chord).is_none()
        && km.action_exact(Ctx::Refs, chord) == Some(Action::RefsFilter)
    {
        cx.stop_propagation();
        exec::run(Command::Action(Action::RefsFilter), window, cx);
        return;
    }
    let mut found = resolve(&km, pane, chord);
    // The File History's list: the terminal UI's generic File View keys come after the History's own and
    // before the window's (`q` closes the History, it does not quit).
    if pane == Ctx::History {
        if let Some(a) = km.action_for(Ctx::FileInsight, chord).filter(|a| {
            matches!(
                a,
                Action::FileInsightClose
                    | Action::FileInsightEdit
                    | Action::FileInsightCopy
                    | Action::FileInsightLastRow
            )
        }) {
            // A Ctrl chord is not the History's bare letter (`Ctrl+C` is not `c`, compare).
            let history_holds = km.action_exact(Ctx::History, chord).is_some()
                || (!is_command_chord(chord) && km.action_for(Ctx::History, chord).is_some());
            if !history_holds {
                found = Resolved::Command(a);
            }
        }
    }
    // A commit's changed files: the terminal UI keeps the Log focused while they are browsed, so the
    // Log's file-list keys still work there (`m` Path / Tree, `a` View all files, `o` LFS only).
    if found == Resolved::Nothing && pane == Ctx::LogFiles {
        if let Some(a) = km.action_for(Ctx::Log, chord).filter(|a| {
            matches!(
                a,
                Action::LogToggleFileMode | Action::LogViewAllFiles | Action::LogLfsOnly
            )
        }) {
            found = Resolved::Command(a);
        }
    }
    // The File History's right half: Tab and the splitter keys still belong to the History.
    if found == Resolved::Nothing && pane == Ctx::Diff && state.files.history {
        found = super::view_ops::from_right_half(&km, chord)
            .map_or(Resolved::Nothing, Resolved::Command);
    }
    // A working-tree diff opened from the Status pane: the terminal UI keeps the Status pane focused and
    // the diff only takes its own keys (`diff_owns_keys`), so a key the diff does not hold is the Status
    // pane's (`a` views all files, `c` goes to the message, `z` folds...).
    if found == Resolved::Nothing && pane == Ctx::Diff && state.stageable_diff {
        found = km
            .action_exact(Ctx::Status, chord)
            .or_else(|| {
                km.action_for(Ctx::Status, chord)
                    .filter(|_| !is_command_chord(chord))
            })
            .map_or(Resolved::Nothing, Resolved::Command);
    }
    // F10 and Alt+<letter> reach the menu bar when no action holds the chord.
    let Resolved::Command(action) = found else {
        // The review's comment box is the Markdown editor too: its "Write with AI" key (`Alt+E` unless
        // rebound) is not the Edit menu's mnemonic there.
        if event
            .context_stack
            .iter()
            .any(|c| c.contains(crate::panels::review::COMPOSE_CONTEXT))
            && km.action_exact(Ctx::MdEditor, chord) == Some(Action::MdEditorAi)
        {
            cx.stop_propagation();
            exec::run(Command::Action(Action::MdEditorAi), window, cx);
            return;
        }
        if crate::menu::handle_chord(chord, window, cx) {
            cx.stop_propagation();
        }
        return;
    };
    // `Find Next (Shift: Previous)`: the terminal UI's editor reads the Shift of its find key itself.
    if action == Action::EditorFindNext && chord.mods.shift {
        cx.stop_propagation();
        super::editor_ops::run(super::editor_ops::EditorOp::FindPrev, window, cx);
        return;
    }
    let implemented = op_for(Command::Action(action)).is_some();
    if implemented || is_command_chord(chord) {
        cx.stop_propagation();
        exec::run(Command::Action(action), window, cx);
    }
}

/// The installation id the desktop's own sequences are filed under (`installation` scope).
pub const INSTALL_ID: &str = "gitpoulpi-desktop";

/// Builds the keymap from `config` (the common config with the desktop's own `[keybindings]`, see
/// `PrefsStore::keymap_config`) and installs it. The entries that could not be honoured come back.
pub fn install_keymap(config: &gitpoulpi_config::Config) -> Vec<KeymapIssue> {
    keymap::install_from_config_with(
        config,
        INSTALL_ID,
        crate::sequence_run::repo::trusted_defs(),
    )
}

/// Installs the keymap, how keys reach this frontend and the keystroke interceptor. The keymap itself
/// is built from the settings (`PrefsStore::install`), which also reports what it could not honour.
pub fn install(issues: &[KeymapIssue], cx: &mut App) {
    install_transport(|| KeyTransport::Desktop);
    if let Some(text) = keymap::issues_message(issues) {
        status::set(cx, text);
    }
    cx.set_global(PendingPrefix(None));
    cx.intercept_keystrokes(on_keystroke).detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(text: &'static str) -> Option<KeyChord> {
        chord_of(&Keystroke::parse(text).unwrap())
    }

    fn want(text: &str) -> KeyChord {
        KeyChord::parse(text).unwrap().class()
    }

    #[test]
    fn keystrokes_spell_the_terminal_chords() {
        assert_eq!(chord("ctrl-p"), Some(want("Ctrl+P")));
        assert_eq!(chord("ctrl-shift-p"), Some(want("Ctrl+Shift+P")));
        assert_eq!(chord("alt-t"), Some(want("Alt+T")));
        assert_eq!(chord("f5"), Some(want("F5")));
        assert_eq!(chord("shift-f10"), Some(want("Shift+F10")));
        assert_eq!(chord("pagedown"), Some(want("PageDown")));
        assert_eq!(chord("ctrl-,"), Some(want("Ctrl+,")));
        assert_eq!(chord("q"), Some(want("q")));
        assert_eq!(chord("shift-h"), Some(want("Shift+H")));
        assert_eq!(chord("shift-tab"), Some(want("Shift+Tab")));
        assert_eq!(chord("?"), Some(want("?")));
        assert_eq!(chord("space"), Some(want("Space")));
    }

    #[test]
    fn typed_characters_win_over_the_key() {
        let mut ks = Keystroke::parse("shift-/").unwrap();
        ks.key_char = Some("?".into());
        assert_eq!(chord_of(&ks), Some(want("?")));
    }

    #[test]
    fn a_bare_modifier_is_no_chord() {
        assert_eq!(chord("shift"), None);
    }

    #[test]
    fn resolution_looks_in_the_pane_then_global() {
        let km = Keymap::defaults();
        assert_eq!(
            resolve(&km, Ctx::Log, want("Ctrl+P")),
            Resolved::Command(Action::GlobalPalette)
        );
        assert_eq!(
            resolve(&km, Ctx::Global, want("Ctrl+P")),
            Resolved::Command(Action::GlobalPalette)
        );
        assert_eq!(
            resolve(&km, Ctx::Global, want("Ctrl+Alt+Shift+F9")),
            Resolved::Nothing
        );
    }

    #[test]
    fn the_second_key_of_a_prefix_keeps_its_shift() {
        let km = Keymap::defaults();
        assert_eq!(
            km.action_for(Ctx::NavPrefix, want("Shift+H")),
            Some(Action::NavCollapseLeft)
        );
        assert_eq!(
            km.action_for(Ctx::NavPrefix, want("t")),
            Some(Action::NavChangeTheme)
        );
        // Ctrl held through the second key still works for a plain key.
        assert_eq!(
            km.action_for(Ctx::NavPrefix, want("Ctrl+T")),
            Some(Action::NavChangeTheme)
        );
        assert_eq!(km.action_for(Ctx::NavPrefix, want("Ctrl+Alt+Q")), None);
    }

    #[test]
    fn a_pane_letter_does_not_shadow_a_ctrl_chord() {
        let km = Keymap::defaults();
        // `n` is bound in the Log (next compared row); Ctrl+N is the navigation prefix.
        assert_eq!(
            resolve(&km, Ctx::Log, want("Ctrl+N")),
            Resolved::Command(Action::GlobalNavPrefix)
        );
    }

    #[test]
    fn an_alt_letter_is_not_a_bare_letter() {
        let km = Keymap::defaults();
        // `f` searches the Log; Alt+F is free for the File menu.
        assert_eq!(
            resolve(&km, Ctx::Global, want("f")),
            Resolved::Command(Action::GlobalFindInLog)
        );
        assert_eq!(resolve(&km, Ctx::Global, want("Alt+F")), Resolved::Nothing);
        // An extra Shift is tolerated on a Ctrl chord.
        assert_eq!(
            resolve(&km, Ctx::Global, want("Ctrl+Shift+P")),
            Resolved::Command(Action::GlobalPalette)
        );
    }

    #[test]
    fn the_undo_offer_chord_opens_the_history_as_in_the_terminal_ui() {
        let km = Keymap::defaults();
        // `Alt+Z` (the history) is matched leniently before `Alt+Shift+Z` (the offer), as in the
        // terminal's `keys_normal.rs`.
        assert_eq!(
            resolve(&km, Ctx::Log, want("Alt+Shift+Z")),
            Resolved::Command(Action::GlobalUndoHistory)
        );
        assert_eq!(
            resolve(&km, Ctx::Log, want("Alt+Z")),
            Resolved::Command(Action::GlobalUndoHistory)
        );
        // Rebound away from Alt+Z, the offer's own chord asks for the offer.
        let km = keymap::test_keymap(&[("global", "undo_history", &["F9"])]);
        assert_eq!(
            resolve(&km, Ctx::Log, want("Alt+Shift+Z")),
            Resolved::Command(Action::GlobalUndoOffer)
        );
    }

    #[test]
    fn a_remapped_key_follows_the_config() {
        let km = keymap::test_keymap(&[("global", "quit", &["Ctrl+Q"])]);
        assert_eq!(
            resolve(&km, Ctx::Global, want("Ctrl+Q")),
            Resolved::Command(Action::GlobalQuit)
        );
        assert_eq!(resolve(&km, Ctx::Global, want("q")), Resolved::Nothing);
    }

    #[test]
    fn a_field_keeps_its_editing_keys() {
        assert!(is_field_editing(want("Ctrl+A")));
        assert!(is_field_editing(want("Backspace")));
        assert!(is_field_editing(want("Left")));
        assert!(!is_field_editing(want("Ctrl+P")));
        assert!(!is_field_editing(want("F5")));
        assert!(is_command_chord(want("Ctrl+P")));
        assert!(!is_command_chord(want("q")));
    }
}
