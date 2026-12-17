//! `Ctrl+V` and `Shift+Insert` into every text input, with the terminal UI's per-field rules
//! (`crates/gitpoulpi-tui/src/paste_key.rs` and the `paste` of each input).
//!
//! The toolkit's inputs paste on `Ctrl+V` by themselves but keep control characters, have no
//! `Shift+Insert`, and know nothing of a field's rules. One interceptor (`commands::keys`) therefore
//! answers both chords for whichever registered input has the keyboard: the clipboard's text is cleaned by
//! the field's [`Rule`] and inserted as one edit. A text typed to a list that filters (the Radar's
//! comboboxes, a Settings dropdown, the About colour list) takes the same cleaned text.
//!
//! Nothing here logs or shows the text: it can be a secret.

use std::collections::HashMap;

use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::{App, Entity, EntityId, Focusable as _, Global, Keystroke, WeakEntity, Window};

/// What a field keeps of a pasted text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// A single line: every control character (a newline included) is dropped.
    OneLine,
    /// A token or a password: as a single line, then trimmed (a pasted token with a trailing newline
    /// stays one clean line).
    Token,
    /// Several lines: line breaks are kept (`\r\n` and `\r` become `\n`), other control characters go.
    Lines,
    /// A number: only its digits, at most this many in all (the Blame "Go to line" prompt).
    Digits(usize),
}

/// `text` as `rule` keeps it. `already` is how many characters the field holds (for `Digits`).
pub fn clean(text: &str, rule: Rule, already: usize) -> String {
    match rule {
        Rule::OneLine => text.chars().filter(|c| !c.is_control()).collect(),
        Rule::Token => text
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .to_string(),
        Rule::Lines => text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect(),
        Rule::Digits(max) => text
            .chars()
            .filter(char::is_ascii_digit)
            .take(max.saturating_sub(already))
            .collect(),
    }
}

/// Whether `ks` is a paste chord: `Ctrl+V` (or `Cmd+V` on macOS) or `Shift+Insert`.
pub fn is_paste_key(ks: &Keystroke) -> bool {
    let m = &ks.modifiers;
    match ks.key.as_str() {
        "v" => {
            let command = if cfg!(target_os = "macos") {
                m.platform && !m.control
            } else {
                m.control && !m.platform
            };
            command && !m.alt && !m.shift
        }
        "insert" => m.shift && !m.control && !m.alt && !m.platform,
        _ => false,
    }
}

/// The clipboard's text, when it has some.
pub fn clipboard_text(cx: &App) -> Option<String> {
    cx.read_from_clipboard()
        .and_then(|c| c.text())
        .filter(|t| !t.is_empty())
}

enum Field {
    Line(WeakEntity<InputState>),
    Area(WeakEntity<TextareaState>),
}

#[derive(Default)]
struct Fields {
    list: Vec<Field>,
    /// The fields that follow a rule of their own.
    rules: HashMap<EntityId, Rule>,
}
impl Global for Fields {}

/// Starts to know every text input of the application (call once, before the first window).
pub fn install(cx: &mut App) {
    cx.set_global(Fields::default());
    cx.observe_new(|_: &mut InputState, _, cx| {
        let me = cx.weak_entity();
        cx.global_mut::<Fields>().list.push(Field::Line(me));
    })
    .detach();
    cx.observe_new(|_: &mut TextareaState, _, cx| {
        let me = cx.weak_entity();
        cx.global_mut::<Fields>().list.push(Field::Area(me));
    })
    .detach();
}

/// Gives `input` a rule of its own (a secret takes [`Rule::Token`], the go-to-line prompt
/// [`Rule::Digits`]).
pub fn set_rule(input: &Entity<InputState>, rule: Rule, cx: &mut App) {
    cx.global_mut::<Fields>()
        .rules
        .insert(input.entity_id(), rule);
}

/// Pastes the clipboard into the registered input that has the keyboard. `true` when there is one (the
/// key is then taken, whatever the clipboard holds), `false` when no such input has the focus.
pub fn paste_into_focused(window: &mut Window, cx: &mut App) -> bool {
    // Forget the inputs that are gone, and find the focused one.
    let fields = cx.global_mut::<Fields>();
    fields.list.retain(|f| match f {
        Field::Line(w) => w.upgrade().is_some(),
        Field::Area(w) => w.upgrade().is_some(),
    });
    let mut focused: Option<Field> = None;
    for field in &cx.global::<Fields>().list {
        let on = match field {
            Field::Line(w) => w
                .upgrade()
                .is_some_and(|e| e.focus_handle(cx).is_focused(window)),
            Field::Area(w) => w
                .upgrade()
                .is_some_and(|e| e.focus_handle(cx).is_focused(window)),
        };
        if on {
            focused = Some(match field {
                Field::Line(w) => Field::Line(w.clone()),
                Field::Area(w) => Field::Area(w.clone()),
            });
            break;
        }
    }
    let Some(field) = focused else {
        return false;
    };
    let Some(text) = clipboard_text(cx) else {
        return true;
    };
    match field {
        Field::Line(w) => {
            let Some(input) = w.upgrade() else {
                return true;
            };
            let rule = cx
                .global::<Fields>()
                .rules
                .get(&input.entity_id())
                .copied()
                .unwrap_or(Rule::OneLine);
            // What stays after the paste: the text without the selection it replaces.
            let held = {
                let state = input.read(cx);
                let all = state.value().chars().count();
                all.saturating_sub(state.selected_value().chars().count())
            };
            let text = clean(&text, rule, held);
            input.update(cx, |s, cx| {
                if s.is_editable() && !text.is_empty() {
                    s.replace(text, window, cx);
                }
            });
        }
        Field::Area(w) => {
            let Some(input) = w.upgrade() else {
                return true;
            };
            let text = clean(&text, Rule::Lines, 0);
            input.update(cx, |s, cx| {
                if s.is_editable() && !text.is_empty() {
                    s.replace(text, window, cx);
                }
            });
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_line_drops_every_control_character() {
        assert_eq!(clean("ab\r\ncd\u{7}\te", Rule::OneLine, 0), "abcde");
    }

    #[test]
    fn a_token_is_one_trimmed_line() {
        assert_eq!(clean("  ghp_abc\n", Rule::Token, 0), "ghp_abc");
    }

    #[test]
    fn lines_keep_their_breaks() {
        assert_eq!(clean("a\r\nb\rc\u{7}", Rule::Lines, 0), "a\nb\nc");
    }

    #[test]
    fn digits_stop_at_the_limit() {
        assert_eq!(clean("l1n3 45", Rule::Digits(4), 1), "134");
    }

    #[test]
    fn the_paste_chords() {
        let key = |s: &'static str| is_paste_key(&Keystroke::parse(s).unwrap());
        assert!(key("shift-insert"));
        assert!(key(if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        }));
        assert!(!key("v"));
        assert!(!key("ctrl-shift-v"));
        assert!(!key("insert"));
    }
}
