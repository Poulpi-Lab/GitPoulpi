//! Applying an edit to the files, with the questions the terminal UI asks first. Shared by the
//! Settings view and the palette's `Settings: ...` rows, so both do exactly the same thing.

use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::{App, Window};

use super::edit::{self, Edit, Write};
use super::model::Item;
use crate::dialogs::{self, Choice, Spec};
use crate::prefs::PrefsStore;

/// Writes `writes`; the first refusal stops it and is the message.
pub fn write_all(writes: &[Write], cx: &mut App) -> Result<(), String> {
    for w in writes {
        // The Git backend page removes a key for Inherit and refuses git in WSL where it cannot run.
        if super::git_backend_page::owns(&w.key) {
            super::git_backend_page::write(&w.key, &w.value, cx)?;
            continue;
        }
        PrefsStore::set_setting(cx, &w.key, &w.value)?;
    }
    Ok(())
}

/// Applies `edit` to `item`. The answer is `Some` when it is known now (done, or refused with the
/// reason); `None` when a question is open first (turning Undo off erases the history of every
/// repository), then `later` gets the answer if it is given.
pub fn apply(
    item: &Item,
    edit: Edit,
    window: &mut Window,
    cx: &mut App,
    later: impl FnOnce(Result<(), String>, &mut App) + 'static,
) -> Option<Result<(), String>> {
    let writes = match edit::plan(item, &edit) {
        Ok(w) => w,
        Err(why) => return Some(Err(why)),
    };
    let undo_off =
        item.key.as_deref() == Some("general.undo_enabled") && edit == Edit::Toggle(false);
    if !undo_off {
        return Some(write_all(&writes, cx));
    }
    let spec = Spec {
        title: screen::UNDO_OFF_TITLE.get().to_string(),
        lines: vec![screen::UNDO_OFF_QUESTION.get().to_string()],
        choices: vec![
            Choice::new(screen::CANCEL.get()),
            Choice::destructive(screen::TURN_OFF.get()),
        ],
        hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
            .get()
            .to_string(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        move |answer, cx| {
            if answer == 1 {
                let result = write_all(&writes, cx);
                later(result, cx);
            }
        },
        || {},
    );
    None
}
