//! What a window does with an answer that has no pane of its own: the read-only result popup (an
//! explanation) and its copy key.

use gitpoulpi_i18n::msg;
use gpui_kit::{App, ClipboardItem, Global, Window};

use crate::commands::status;
use crate::dialogs;

/// The text of the result popup that is open, for `ai_popup.copy`.
#[derive(Default)]
struct Shown(Option<String>);
impl Global for Shown {}

/// Shows `text` under `title` as the terminal UI's AI result popup: no buttons, `ai_popup.copy` (`c`)
/// copies and the popup stays open, the hint at the bottom right says so; Escape closes.
pub fn show_text(title: String, text: String, window: &mut Window, cx: &mut App) {
    cx.set_global(Shown(Some(text.clone())));
    let key =
        match gitpoulpi_app::keymap::current().shown(gitpoulpi_app::keymap::Action::AiPopupCopy) {
            k if k.is_empty() => "-".to_string(),
            k => k,
        };
    dialogs::open_reader(
        window,
        cx,
        format!("\u{2726} {title}"),
        &text,
        msg::ai_ui::hint_text(key),
    );
    if let (Some(view), Some(key)) = (dialogs::current(cx), copy_key()) {
        view.update(cx, |v, _| v.set_side_key(key, copy_shown));
    }
}

/// Shows why `title`'s request gave no answer, as the terminal UI's AI popup over a failure: `AI: why` in
/// the danger colour, no hint, nothing to copy.
pub fn show_error(title: String, why: &str, window: &mut Window, cx: &mut App) {
    cx.set_global(Shown(None));
    dialogs::open_reader_error(
        window,
        cx,
        format!("\u{2726} {title}"),
        &msg::ai_ui::error_prefix(why),
    );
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
