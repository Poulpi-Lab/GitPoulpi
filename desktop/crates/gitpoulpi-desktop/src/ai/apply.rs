//! What a window does with an answer that has no pane of its own: the read-only result popup (an
//! explanation) with its Copy.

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
                Choice::new(crate::strings::ai::COPY),
                Choice::new(crate::strings::ai::CLOSE),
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
}

fn copy_text(text: String, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    status::set(cx, crate::strings::ai::COPIED);
}

/// `ai_popup.copy`: copies the result the popup shows; says why when none is open.
pub fn copy_shown(cx: &mut App) {
    match cx.try_global::<Shown>().and_then(|s| s.0.clone()) {
        Some(text) => copy_text(text, cx),
        None => status::set(cx, crate::strings::ai::NO_RESULT),
    }
}
