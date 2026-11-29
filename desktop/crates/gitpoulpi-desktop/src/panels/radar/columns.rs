//! The Radar's sizable columns on the desktop: the repository, the branches, the `#`, the author and the
//! age (the terminal UI's `radar/columns.rs`). A width is counted in cells like the terminal's and kept in
//! the same `radar.toml` (`RadarState::columns`), `None` = automatic. Keys: `C` picks, `[` `]` size,
//! `0` resets, `=` fits the picked one, `+` fits all; the palette rows are the same commands. Here, the
//! rules over the data, no window.

use gitpoulpi_app::palette::vocab::radar::ColumnCmd;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::age_label;
use gitpoulpi_link::radar::model::{iso_to_unix, Item, ItemKind};
use gitpoulpi_session::RadarColumns;

use super::state::RadarModel;

/// How wide a cell is on screen, in pixels.
pub const CELL_PX: f32 = 7.5;
/// The narrowest a sized column goes.
pub const MIN_WIDTH: usize = 1;
/// The widest a sized column goes (the `#`'s own limit is lower).
pub const MAX_WIDTH: usize = 60;
const MAX_NUM_WIDTH: usize = 24;
/// What one key press adds or takes (the Log's step).
pub const KEY_STEP: usize = 2;

/// A sizable column, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Repo,
    Branches,
    Num,
    Author,
    Age,
}

pub const ORDER: [Col; 5] = [Col::Repo, Col::Branches, Col::Num, Col::Author, Col::Age];

impl Col {
    pub fn name(self) -> &'static str {
        match self {
            Col::Repo => msg::radar::COLUMN_REPOSITORY.get(),
            Col::Branches => msg::radar::COLUMN_BRANCHES.get(),
            Col::Num => "#",
            Col::Author => msg::radar::COLUMN_AUTHOR.get(),
            Col::Age => msg::radar::COLUMN_AGE.get(),
        }
    }

    /// The width the column has while the user did not size it.
    pub fn auto(self) -> usize {
        match self {
            Col::Repo => 20,
            Col::Branches => 25,
            Col::Num => 13,
            Col::Author => 12,
            Col::Age => 6,
        }
    }

    fn limit(self) -> usize {
        if self == Col::Num {
            MAX_NUM_WIDTH
        } else {
            MAX_WIDTH
        }
    }

    fn set(self, cols: &mut RadarColumns, width: Option<usize>) {
        let value = width.map(|w| w.clamp(MIN_WIDTH, self.limit()) as u16);
        match self {
            Col::Repo => cols.repo = value,
            Col::Branches => cols.branches = value,
            Col::Num => cols.number = value,
            Col::Author => cols.author = value,
            Col::Age => cols.age = value,
        }
    }

    fn sized(self, cols: &RadarColumns) -> Option<usize> {
        match self {
            Col::Repo => cols.repo,
            Col::Branches => cols.branches,
            Col::Num => cols.number,
            Col::Author => cols.author,
            Col::Age => cols.age,
        }
        .map(usize::from)
    }
}

/// The width in cells a column is drawn with.
pub fn width(cols: &RadarColumns, col: Col) -> usize {
    col.sized(cols).unwrap_or_else(|| col.auto())
}

/// The width in pixels a column is drawn with.
pub fn width_px(cols: &RadarColumns, col: Col) -> f32 {
    width(cols, col) as f32 * CELL_PX
}

/// The cells the widest entry of a column needs.
pub fn content(items: &[Item], now: i64, col: Col) -> usize {
    items
        .iter()
        .map(|i| match col {
            Col::Repo => repo_text(i).chars().count(),
            Col::Branches => i.branches_text().chars().count(),
            // The label, then the checks and conflict marks.
            Col::Num => i.label.chars().count() + 2,
            Col::Author => i.author.chars().count(),
            Col::Age => age_text(i, now).chars().count(),
        })
        .max()
        .unwrap_or(0)
}

/// What a row shows in the repository column.
pub fn repo_text(item: &Item) -> String {
    if item.repo.is_some() {
        item.repo_name.clone()
    } else {
        item.host_project.clone()
    }
}

/// What a row shows in the age column.
pub fn age_text(item: &Item, now: i64) -> String {
    iso_to_unix(&item.updated_at)
        .filter(|_| item.kind != ItemKind::Wip)
        .map(|t| age_label(now, t))
        .unwrap_or_default()
}

impl RadarModel {
    fn content_of(&self, col: Col) -> usize {
        content(&self.board.items, self.now(), col)
    }

    /// Runs a column command; `picked` is the keyboard's column (the repository's when none is). Returns
    /// the line to say.
    pub fn column_command(&mut self, picked: &mut Option<Col>, cmd: ColumnCmd) -> String {
        let text = match cmd {
            ColumnCmd::Pick => {
                let from = picked.and_then(|p| ORDER.iter().position(|c| *c == p));
                let next = (1..=ORDER.len())
                    .map(|k| ORDER[(from.unwrap_or(ORDER.len() - 1) + k) % ORDER.len()])
                    .find(|c| *c == Col::Repo || self.content_of(*c) > 0)
                    .unwrap_or(Col::Repo);
                *picked = Some(next);
                return msg::radar::column_picked(
                    next.name(),
                    width(&self.state.columns, next) as u64,
                );
            }
            ColumnCmd::Wider | ColumnCmd::Narrower => {
                let col = picked.unwrap_or(Col::Repo);
                *picked = Some(col);
                let now = width(&self.state.columns, col);
                let next = if cmd == ColumnCmd::Wider {
                    now + KEY_STEP
                } else {
                    now.saturating_sub(KEY_STEP)
                };
                col.set(&mut self.state.columns, Some(next));
                msg::radar::column_width(col.name(), width(&self.state.columns, col) as u64)
            }
            ColumnCmd::Reset => {
                self.state.columns = RadarColumns::default();
                msg::radar::COLUMN_RESET.get().to_string()
            }
            ColumnCmd::Fit => {
                let col = picked.unwrap_or(Col::Repo);
                if picked.is_some() {
                    *picked = Some(col);
                }
                self.fit_one(col);
                msg::radar::column_width(col.name(), width(&self.state.columns, col) as u64)
            }
            ColumnCmd::FitAll => {
                for col in ORDER {
                    // A column no row has (no author) stays out.
                    if self.content_of(col) > 0 {
                        self.fit_one(col);
                    }
                }
                msg::log_table::COLUMNS_FITTED_ALL.get().to_string()
            }
        };
        self.save_state();
        text
    }

    /// Unsized again when the automatic width already shows every entry, else the widest entry's.
    fn fit_one(&mut self, col: Col) {
        let content = self.content_of(col);
        if col.auto() >= content {
            col.set(&mut self.state.columns, None);
        } else {
            col.set(&mut self.state.columns, Some(content));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_is_the_users_else_the_automatic_one() {
        let mut cols = RadarColumns::default();
        assert_eq!(width(&cols, Col::Age), 6);
        Col::Age.set(&mut cols, Some(9));
        assert_eq!(width(&cols, Col::Age), 9);
        Col::Age.set(&mut cols, Some(500));
        assert_eq!(width(&cols, Col::Age), MAX_WIDTH);
        Col::Num.set(&mut cols, Some(500));
        assert_eq!(width(&cols, Col::Num), MAX_NUM_WIDTH);
        Col::Age.set(&mut cols, None);
        assert_eq!(width(&cols, Col::Age), 6);
    }
}
