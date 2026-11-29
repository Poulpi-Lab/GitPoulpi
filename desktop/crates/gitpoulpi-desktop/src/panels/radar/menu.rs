//! The row menu of the Radar: the rows the terminal UI's menu lists for an item, a repository note or a
//! hint row, in its order, with a row that cannot run grayed and its reason on it. A row the desktop does
//! not run yet is listed too, grayed with that reason.

use gitpoulpi_app::palette::vocab::radar::Act;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::radar::model::{Item, ItemKind, Row};
use gpui_kit::{Pixels, Point};

use super::acts::why_not;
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

/// `a`, or a grayed row when the desktop does not run it yet.
fn gated(a: Act, implemented: &dyn Fn(Act) -> bool) -> Entry {
    if implemented(a) {
        act(a)
    } else {
        Entry::Disabled {
            label: act_label(a).to_string(),
            why: msg::desktop::NOT_AVAILABLE_YET.get().to_string(),
        }
    }
}

fn item_entries(model: &RadarModel, index: usize, implemented: &dyn Fn(Act) -> bool) -> Vec<Entry> {
    let Some(item) = model.board.items.get(index) else {
        return Vec::new();
    };
    let pinned = model.state.is_pinned(&item.key);
    let snoozed = model.board.snoozed.contains(&index);
    let cloned = item.repo.is_some();
    let mut out = Vec::new();
    if !item.url.is_empty() {
        out.push(gated(Act::OpenBrowser, implemented));
    }
    if cloned {
        out.push(gated(Act::OpenRepo, implemented));
    }
    match item.kind {
        ItemKind::Pr => {
            if item.review {
                out.push(gated(Act::Review, implemented));
            }
            if cloned {
                for a in [Act::Checkout, Act::Worktree, Act::Show] {
                    out.push(gated(a, implemented));
                }
            }
        }
        ItemKind::Issue if cloned => {
            out.push(gated(Act::Conversation, implemented));
            out.push(gated(Act::Show, implemented));
            out.push(gated(Act::StartWork, implemented));
        }
        ItemKind::Issue | ItemKind::Wip => {}
    }
    if !cloned
        && !item.integration.is_empty()
        && matches!(item.kind, ItemKind::Issue | ItemKind::Pr)
    {
        out.push(gated(Act::Conversation, implemented));
    }
    // The host's own writes: always listed, grayed with the reason.
    if matches!(item.kind, ItemKind::Pr | ItemKind::Issue) {
        out.push(Entry::Separator);
        let mut acts: Vec<Act> = Vec::new();
        if item.kind == ItemKind::Pr {
            if item.draft {
                acts.push(Act::Ready);
            }
            acts.push(Act::Merge);
        }
        acts.push(Act::CloseItem);
        acts.push(Act::CloneRepo);
        for a in acts {
            out.push(match why_not(item, a) {
                Some(why) => Entry::Disabled {
                    label: format!("{} ({why})", act_label(a)),
                    why,
                },
                None if !implemented(a) => gated(a, implemented),
                None => Entry::Act {
                    label: act_label(a).to_string(),
                    act: a,
                    danger: matches!(a, Act::Merge | Act::CloseItem),
                },
            });
        }
    }
    if item.meta && cloned {
        out.push(Entry::Separator);
        let acts: &[Act] = if item.kind == ItemKind::Pr {
            &[
                Act::EditAssignees,
                Act::EditReviewers,
                Act::EditLabels,
                Act::SetMilestone,
            ]
        } else {
            &[Act::EditAssignees, Act::EditLabels, Act::SetMilestone]
        };
        out.extend(acts.iter().map(|a| gated(*a, implemented)));
    }
    out.push(Entry::Separator);
    out.push(if pinned {
        Entry::Act {
            label: msg::radar::ACT_UNPIN.get().to_string(),
            act: Act::Pin,
            danger: false,
        }
    } else {
        act(Act::Pin)
    });
    out.push(if snoozed {
        act(Act::Unsnooze)
    } else {
        act(Act::Snooze)
    });
    out
}

/// The title and rows of the menu of row `row`; `None` when the row has no menu (a heading).
pub fn menu_for(
    model: &RadarModel,
    row: usize,
    implemented: &dyn Fn(Act) -> bool,
) -> Option<(String, Vec<Entry>)> {
    match model.rows.get(row)? {
        Row::Item(i) => {
            let title = model
                .board
                .items
                .get(*i)
                .map(RadarModel::describe)
                .unwrap_or_default();
            let entries = item_entries(model, *i, implemented);
            (!entries.is_empty()).then_some((title, entries))
        }
        Row::Note(i) => {
            let note = model.notes.get(*i)?;
            let mut entries: Vec<Entry> = note
                .act
                .iter()
                .map(|(a, _)| gated(*a, implemented))
                .collect();
            if !note.path.as_os_str().is_empty() {
                entries.push(gated(Act::OpenRepo, implemented));
            }
            (!entries.is_empty()).then(|| (note.name.clone(), entries))
        }
        Row::Hint(i) => Some((
            model.offers.get(*i)?.label.clone(),
            vec![gated(Act::TurnOn, implemented)],
        )),
        _ => None,
    }
}

/// Whether `item` has a button for `act` in the Actions column (the row's own hover buttons).
pub fn buttons(item: &Item) -> Vec<Act> {
    let mut out = Vec::new();
    let cloned = item.repo.is_some();
    match item.kind {
        ItemKind::Pr if item.review => out.push(Act::Review),
        ItemKind::Issue if cloned => out.push(Act::StartWork),
        _ => {}
    }
    if matches!(item.kind, ItemKind::Pr | ItemKind::Issue) && !item.url.is_empty() {
        out.push(Act::OpenBrowser);
    }
    let talks = match item.kind {
        ItemKind::Issue => cloned || !item.integration.is_empty(),
        ItemKind::Pr => !cloned && !item.integration.is_empty(),
        ItemKind::Wip => false,
    };
    if talks {
        out.push(Act::Conversation);
    }
    let request = item.kind == ItemKind::Pr;
    if request && item.draft && item.acts.ready {
        out.push(Act::Ready);
    }
    if request && item.acts.merge {
        out.push(Act::Merge);
    }
    if matches!(item.kind, ItemKind::Pr | ItemKind::Issue) && item.acts.close {
        out.push(Act::CloseItem);
    }
    if !cloned
        && matches!(item.kind, ItemKind::Pr | ItemKind::Issue)
        && !item.clone_url.is_empty()
        && !item.integration.is_empty()
    {
        out.push(Act::CloneRepo);
    }
    out
}
