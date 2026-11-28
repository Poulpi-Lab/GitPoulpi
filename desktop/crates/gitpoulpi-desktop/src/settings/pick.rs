//! The list a Settings row opens when it holds a choice, a combo or a unit: the shared picker over the
//! row's own options, the one in force marked.

use std::rc::Rc;

use gitpoulpi_app::settings::Control;
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::model::Item;
use super::view::SettingsView;
use crate::commands::palette::{filtered, pick, simple_texts};
use crate::commands::picker::{self, PickRow, Provider};

/// Opens the picker of `item`; choosing a row is an edit of the view.
pub fn open(item: &Item, window: &mut Window, cx: &mut Context<SettingsView>) {
    let Some(key) = item.key.clone() else { return };
    let me = cx.entity().downgrade();
    let edit_row = {
        let key = key.clone();
        move |label: String, mark: bool, edit: Edit| -> PickRow {
            let (me, key) = (me.clone(), key.clone());
            let mut row = pick(label, String::new(), |_| {});
            if mark {
                row.shortcut = "*".into();
            }
            row.run = Rc::new(move |window, cx| {
                let (key, edit) = (key.clone(), edit.clone());
                let _ = me.update(cx, |v, cx| v.edit(&key, edit, window, cx));
            });
            row
        }
    };
    let rows: Vec<PickRow> = match &item.row.control {
        Control::Choice { options, index } => options
            .iter()
            .enumerate()
            .map(|(i, raw)| edit_row(item.row.option_label(raw), i == *index, Edit::Index(i)))
            .collect(),
        Control::Quantity { units, unit, .. } => units
            .iter()
            .enumerate()
            .map(|(i, u)| edit_row(u.label.clone(), i == *unit, Edit::Unit(i)))
            .collect(),
        Control::Combo {
            options,
            value,
            custom,
        } => {
            let mut rows: Vec<PickRow> = options
                .iter()
                .map(|(label, v)| edit_row(label.clone(), v == value, Edit::Text(v.clone())))
                .collect();
            if *custom && !value.is_empty() && !options.iter().any(|(_, v)| v == value) {
                rows.insert(0, edit_row(value.clone(), true, Edit::Text(value.clone())));
            }
            let custom = *custom;
            let typed = edit_row;
            let provider: Provider = Rc::new(move |query, _| {
                let mut rows = filtered(rows.clone(), query);
                let q = query.trim();
                if custom && !q.is_empty() && !rows.iter().any(|r| r.label == q) {
                    rows.insert(0, typed(q.to_string(), false, Edit::Text(q.to_string())));
                }
                rows
            });
            let title = item.row.label.clone();
            let texts = simple_texts(&title, screen::SEARCH_PLACEHOLDER.get());
            picker::open(window, cx, texts, provider);
            return;
        }
        _ => return,
    };
    let title = item.row.label.clone();
    let provider: Provider = Rc::new(move |query, _| filtered(rows.clone(), query));
    picker::open(
        window,
        cx,
        simple_texts(&title, screen::SEARCH_PLACEHOLDER.get()),
        provider,
    );
}
