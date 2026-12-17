//! The row menu of the Radar: the rows the terminal UI's menu lists for an item, a repository note or a
//! hint row, in its order, with a row that cannot run grayed and its reason on it. A row the desktop does
//! not run yet is listed too, grayed with that reason.

use gitpoulpi_app::palette::vocab::radar::Act;
use gitpoulpi_link::radar::item_rules;
use gitpoulpi_link::radar::model::Row;
use gpui_kit::{Pixels, Point};

use super::labels::act_label;
use super::state::RadarModel;

/// One row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Act {
        label: String,
        act: Act,
        /// Drawn in the danger colour (a write on the host that cannot be undone).
        danger: bool,
    },
    Disabled {
        label: String,
        why: String,
    },
    Separator,
}

impl Entry {
    pub fn selectable(&self) -> bool {
        matches!(self, Entry::Act { .. })
    }
}

/// An open menu.
#[derive(Debug, Clone)]
pub struct RowMenu {
    pub title: String,
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub at: Point<Pixels>,
}

impl RowMenu {
    pub fn new(title: String, entries: Vec<Entry>, at: Point<Pixels>) -> Self {
        let selected = entries.iter().position(Entry::selectable).unwrap_or(0);
        Self {
            title,
            entries,
            selected,
            at,
        }
    }

    /// Moves to the next (or previous) row that can run.
    pub fn step(&mut self, delta: isize) {
        let n = self.entries.len() as isize;
        let mut i = self.selected as isize;
        for _ in 0..n {
            i = (i + delta).rem_euclid(n);
            if self.entries[i as usize].selectable() {
                self.selected = i as usize;
                return;
            }
        }
    }

    pub fn labels(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Act { label, .. } | Entry::Disabled { label, .. } => Some(label.clone()),
                Entry::Separator => None,
            })
            .collect()
    }
}

fn act(a: Act) -> Entry {
    Entry::Act {
        label: act_label(a).to_string(),
        act: a,
        danger: false,
    }
}

fn item_entries(model: &RadarModel, index: usize) -> Vec<Entry> {
    let Some(item) = model.board.items.get(index) else {
        return Vec::new();
    };
    let pinned = model.state.is_pinned(&item.key);
    let snoozed = model.board.snoozed.contains(&index);
    // The rows and their conditions are the terminal UI's: one rule for both (`item_rules::item_menu`).
    item_rules::item_menu(item, pinned, snoozed)
        .into_iter()
        .map(|row| match row {
            item_rules::MenuRow::Separator => Entry::Separator,
            item_rules::MenuRow::Action(a) => match a.reason {
                Some(why) => Entry::Disabled {
                    label: format!("{} ({why})", a.label),
                    why,
                },
                None => Entry::Act {
                    label: a.label,
                    act: a.act,
                    danger: a.destructive,
                },
            },
        })
        .collect()
}

/// The title and rows of the menu of row `row`; `None` when the row has no menu (a heading).
pub fn menu_for(model: &RadarModel, row: usize) -> Option<(String, Vec<Entry>)> {
    match model.rows.get(row)? {
        Row::Item(i) => {
            let title = model
                .board
                .items
                .get(*i)
                .map(RadarModel::describe)
                .unwrap_or_default();
            let entries = item_entries(model, *i);
            (!entries.is_empty()).then_some((title, entries))
        }
        Row::Note(i) => {
            let note = model.notes.get(*i)?;
            let mut entries: Vec<Entry> = note.act.iter().map(|(a, _)| act(*a)).collect();
            if !note.path.as_os_str().is_empty() {
                entries.push(act(Act::OpenRepo));
            }
            (!entries.is_empty()).then(|| (note.name.clone(), entries))
        }
        Row::Hint(i) => Some((model.offers.get(*i)?.label.clone(), vec![act(Act::TurnOn)])),
        _ => None,
    }
}
