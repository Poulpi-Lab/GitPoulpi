//! The value shown beside a `Settings: ...` row of the command palette: a snapshot of what the pages
//! hold, taken again whenever the settings are read (the palette's source is a plain function, so it
//! cannot reach the application).

use std::collections::HashMap;
use std::sync::Mutex;

use gitpoulpi_app::palette::SettingOp;
use gitpoulpi_app::settings::{palette_rows, Control};
use gitpoulpi_i18n::msg;

use super::edit::stored_key;
use super::model;
use crate::prefs::PrefsStore;

/// What a setting shows now: its text, and the choice in force for a choice row.
#[derive(Clone)]
struct Shown {
    text: String,
    choice: Option<usize>,
}

static VALUES: Mutex<Option<HashMap<String, Shown>>> = Mutex::new(None);

/// Takes the snapshot from the pages as `store` holds them.
pub fn refresh(store: &PrefsStore) {
    let mut map = HashMap::new();
    for page in model::pages(store) {
        for item in page.items {
            let Some(key) = item.key.clone() else {
                continue;
            };
            let choice = match &item.row.control {
                Control::Choice { index, .. } => Some(*index),
                _ => None,
            };
            map.insert(
                key,
                Shown {
                    text: item.row.value_text(|t| t.to_string()),
                    choice,
                },
            );
        }
    }
    *VALUES.lock().unwrap_or_else(|e| e.into_inner()) = Some(map);
}

/// The text of the shortcut column of a `Settings: ...` row: the value now, or the "current" mark on
/// the choice that is set.
pub fn value_text(op: SettingOp) -> String {
    let Some(row) = palette_rows::row_of(op) else {
        return String::new();
    };
    let slot = VALUES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shown) = slot.as_ref().and_then(|m| m.get(&stored_key(row.key))) else {
        return String::new();
    };
    match op {
        SettingOp::Choose(_, o) => {
            if shown.choice == Some(o as usize) {
                msg::palette::SETTINGS_CURRENT.get().to_string()
            } else {
                String::new()
            }
        }
        SettingOp::Page(_) => String::new(),
        _ => shown.text.clone(),
    }
}
