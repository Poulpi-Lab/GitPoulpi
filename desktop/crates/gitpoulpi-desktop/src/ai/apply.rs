//! What a window does with an answer that has no pane of its own: the read-only result popup (an
//! explanation) with its Copy.

use gitpoulpi_i18n::msg;
use gpui_kit::{App, ClipboardItem, Global, Window};

use crate::commands::status;
use crate::dialogs::{self, Choice, Spec};

/// The text of the result popup that is open, for `ai_popup.copy`.
#[derive(Default)]
struct Shown(Option<String>);
impl Global for Shown {}

/// Shows `text` under `title`; answer 1 copies it, answer 2 (or Escape, the close control) closes.
pub fn show_text(title: String, text: String, window: &mut Window, cx: &mut App) {
    cx.set_global(Shown(Some(text.clone())));
    let copied = text.clone();
    dialogs::open(
        window,
        cx,
        Spec {
            title,
            lines: text.lines().map(str::to_string).collect(),
            choices: vec![
                Choice::new(msg::desktop::AI_COPY.get()),
                Choice::new(msg::desktop::AI_CLOSE.get()),
            ],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        },
        move |ix, cx| {
            if ix == 0 {
                copy_text(copied, cx);
            }
        },
        || {},
    );
    // `ai_popup.copy` (`c`): copies and the popup stays open, as the terminal UI's.
    if let (Some(view), Some(key)) = (dialogs::current(cx), copy_key()) {
        view.update(cx, |v, _| v.set_side_key(key, copy_shown));
    }
}

/// The letter `ai_popup.copy` is bound to, when it is a bare one.
fn copy_key() -> Option<char> {
    use gitpoulpi_app::keymap::{chord::Key, Action};
    gitpoulpi_app::keymap::current()
        .chords_of(Action::AiPopupCopy)
        .iter()
        .find_map(|c| match c.key {
            Key::Char(k) if !c.mods.ctrl && !c.mods.alt => Some(k),
            _ => None,
        })
}

/// A one-line echo of what was copied (the terminal UI's clipboard preview).
fn preview(value: &str) -> String {
    const MAX: usize = 40;
    let flat: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= MAX {
        return flat.to_string();
    }
    let cut: String = flat.chars().take(MAX - 1).collect();
    format!("{}\u{2026}", cut.trim_end())
}

fn copy_text(text: String, cx: &mut App) {
    let said = msg::input::copied(msg::input::WHAT_EXPLANATION.get(), preview(&text));
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    status::set(cx, said);
}

/// `ai_popup.copy`: copies the result the popup shows; says why when none is open.
pub fn copy_shown(cx: &mut App) {
    match cx.try_global::<Shown>().and_then(|s| s.0.clone()) {
        Some(text) => copy_text(text, cx),
        None => status::set(cx, msg::desktop::AI_NO_RESULT.get()),
    }
}
