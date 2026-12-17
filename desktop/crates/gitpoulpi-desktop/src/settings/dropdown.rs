//! The dropdown of a choice row: the terminal UI's combobox. A band `value v` in the value column opens a
//! list right under it; Up and Down move the highlight (a theme is previewed while the highlight moves),
//! Enter keeps the highlighted entry, Esc and a click away go back, a click on an entry picks it.

use gitpoulpi_app::settings::Control;
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::model::Item;
use super::view::SettingsView;
use crate::prefs::PrefsStore;
use crate::theme;

/// The key of the Theme row (the one whose entries are previewed while the highlight moves).
const THEME_KEY: &str = "ui.theme";
/// Entries shown at once; the list scrolls past them.
pub const VISIBLE_ROWS: usize = 10;

/// One entry of an open dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    pub edit: Edit,
    /// The raw value (a theme's slug), for the preview.
    pub value: Option<String>,
}

/// An open dropdown: the row it belongs to, its entries and the highlighted one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropdown {
    pub key: String,
    pub entries: Vec<Entry>,
    /// The entry in force when it opened.
    pub current: usize,
    pub highlight: usize,
    /// A theme preview is on screen (Esc puts the stored theme back).
    pub previewing: bool,
    /// What was typed to narrow a long list (substring of a label, any case).
    pub filter: String,
    /// The row accepts a typed value that is not in the list (an editable combo).
    pub custom: bool,
}

/// A list longer than this gets a search line (the terminal's combobox).
pub const SEARCH_ABOVE: usize = 7;

impl Dropdown {
    /// Whether the list has a search line.
    pub fn searchable(&self) -> bool {
        self.custom || self.entries.len() > SEARCH_ABOVE
    }

    /// The entries the filter keeps, as indexes into `entries`.
    pub fn shown(&self) -> Vec<usize> {
        let q = self.filter.trim().to_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| q.is_empty() || e.label.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    /// The `Use "text"` row: offered when typed text is allowed, typed, and not already an entry.
    pub fn custom_row(&self) -> Option<String> {
        let q = self.filter.trim();
        (self.custom
            && !q.is_empty()
            && !self.entries.iter().any(|e| {
                e.label.eq_ignore_ascii_case(q)
                    || e.value
                        .as_deref()
                        .is_some_and(|v| v.eq_ignore_ascii_case(q))
            }))
        .then(|| q.to_string())
    }

    /// The highlight value that stands for the `Use "text"` row.
    pub fn custom_at(&self) -> usize {
        self.entries.len()
    }
}

/// The entries of `item`'s dropdown and the one in force; `None` for a row that is not a list.
pub fn entries_of(item: &Item) -> Option<(Vec<Entry>, usize)> {
    match &item.row.control {
        Control::Choice { options, index } => Some((
            options
                .iter()
                .enumerate()
                .map(|(i, raw)| Entry {
                    label: item.row.option_label(raw),
                    edit: Edit::Index(i),
                    value: Some(raw.clone()),
                })
                .collect(),
            *index,
        )),
        Control::Quantity { units, unit, .. } => Some((
            units
                .iter()
                .enumerate()
                .map(|(i, u)| Entry {
                    label: u.label.clone(),
                    edit: Edit::Unit(i),
                    value: None,
                })
                .collect(),
            *unit,
        )),
        Control::Combo {
            options,
            value,
            custom,
        } => {
            let mut entries: Vec<Entry> = options
                .iter()
                .map(|(label, v)| Entry {
                    label: label.clone(),
                    edit: Edit::Text(v.clone()),
                    value: Some(v.clone()),
                })
                .collect();
            let mut current = options.iter().position(|(_, v)| v == value).unwrap_or(0);
            if *custom && !value.is_empty() && !options.iter().any(|(_, v)| v == value) {
                entries.insert(
                    0,
                    Entry {
                        label: value.clone(),
                        edit: Edit::Text(value.clone()),
                        value: Some(value.clone()),
                    },
                );
                current = 0;
            }
            Some((entries, current))
        }
        _ => None,
    }
}

impl SettingsView {
    /// The open dropdown, if any.
    pub fn dropdown(&self) -> Option<&Dropdown> {
        self.dropdown.as_ref()
    }

    /// Opens the list of the row that writes `key`.
    pub fn open_dropdown(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self
            .item_of(key)
            .and_then(|(p, i)| self.item(p, i).cloned())
        else {
            return;
        };
        let Some((entries, current)) = entries_of(&item) else {
            return;
        };
        if entries.is_empty() {
            return;
        }
        self.focus.focus(window, cx);
        let custom = matches!(item.row.control, Control::Combo { custom: true, .. });
        self.dropdown = Some(Dropdown {
            key: key.to_string(),
            entries,
            current,
            highlight: current,
            previewing: false,
            filter: String::new(),
            custom,
        });
        cx.notify();
    }

    /// The picker of a row: the dropdown.
    pub fn open_picker(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_dropdown(key, window, cx);
    }

    /// The highlight `delta` entries on (stops at the ends); a theme is previewed.
    pub fn dropdown_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(d) = self.dropdown.as_mut() else {
            return;
        };
        // The highlight walks the rows the filter keeps, then the `Use "text"` row.
        let mut rows = d.shown();
        if d.custom_row().is_some() {
            rows.push(d.custom_at());
        }
        if rows.is_empty() {
            return;
        }
        let at = rows.iter().position(|r| *r == d.highlight).unwrap_or(0) as isize;
        let to = (at + delta).clamp(0, rows.len() as isize - 1) as usize;
        d.highlight = rows[to];
        self.dropdown_scroll
            .scroll_to_item(to + usize::from(d.searchable()));
        self.preview(cx);
        cx.notify();
    }

    /// Puts the highlight on entry `at` (the pointer over it).
    pub fn dropdown_highlight(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(d) = self.dropdown.as_mut() {
            if at <= d.entries.len() && d.highlight != at {
                d.highlight = at;
                self.preview(cx);
                cx.notify();
            }
        }
    }

    /// A character typed while a long list is open narrows it.
    pub fn dropdown_type(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(d) = self.dropdown.as_mut().filter(|d| d.searchable()) else {
            return;
        };
        d.filter.push_str(text);
        Self::refilter(d);
        self.preview(cx);
        cx.notify();
    }

    /// Backspace in the search line.
    pub fn dropdown_backspace(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.dropdown.as_mut().filter(|d| d.searchable()) else {
            return;
        };
        d.filter.pop();
        Self::refilter(d);
        self.preview(cx);
        cx.notify();
    }

    /// The highlight goes to the first row the filter keeps.
    fn refilter(d: &mut Dropdown) {
        d.highlight = d
            .shown()
            .first()
            .copied()
            .or_else(|| d.custom_row().map(|_| d.custom_at()))
            .unwrap_or(d.highlight);
    }

    fn preview(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.dropdown.as_mut() else {
            return;
        };
        if d.key.strip_prefix("desktop.").unwrap_or(&d.key) != THEME_KEY {
            return;
        }
        let Some(slug) = d.entries.get(d.highlight).and_then(|e| e.value.clone()) else {
            return;
        };
        d.previewing = true;
        let slug = PrefsStore::get(cx).resolve_theme(&slug);
        theme::apply(&theme::find_preset(&slug), cx);
        // The Colors row follows the preview, and the whole window repaints in it (not only this view).
        self.build_pages(cx);
        cx.refresh_windows();
    }

    /// Keeps the highlighted entry (the stored theme is replaced by the previewed one by the write).
    /// With nothing left by the filter the list stays open, as the terminal UI's combobox (`pick_row` past
    /// the rows): the entry highlighted before the filter is not kept.
    pub fn dropdown_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.dropdown.as_ref() else {
            return;
        };
        let custom = d.highlight == d.custom_at() && d.custom_row().is_some();
        if !custom && !d.shown().contains(&d.highlight) {
            return;
        }
        let Some(d) = self.dropdown.take() else {
            return;
        };
        if d.highlight == d.custom_at() {
            if let Some(text) = d.custom_row() {
                self.edit(&d.key, Edit::Text(text), window, cx);
            }
        } else if let Some(entry) = d.entries.get(d.highlight) {
            self.edit(&d.key, entry.edit.clone(), window, cx);
        }
        // A refused write leaves the stored theme in force.
        if d.previewing {
            let slug = PrefsStore::get(cx).theme_slug();
            theme::apply(&theme::find_preset(&slug), cx);
        }
        cx.refresh_windows();
        cx.notify();
    }

    /// A click away: the dropdown closes, and the click that did it does not open one again.
    pub fn dropdown_dismiss(&mut self, cx: &mut Context<Self>) {
        self.dropdown_closed_at = Some(std::time::Instant::now());
        self.dropdown_cancel(cx);
    }

    /// Whether a click away closed a dropdown a moment ago.
    pub fn dropdown_just_closed(&mut self) -> bool {
        self.dropdown_closed_at
            .take()
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(300))
    }

    /// Esc, or a click away: back to what was in force.
    pub fn dropdown_cancel(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.dropdown.take() else {
            return;
        };
        if d.previewing {
            let slug = PrefsStore::get(cx).theme_slug();
            theme::apply(&theme::find_preset(&slug), cx);
            cx.refresh_windows();
        }
        cx.notify();
    }
}
