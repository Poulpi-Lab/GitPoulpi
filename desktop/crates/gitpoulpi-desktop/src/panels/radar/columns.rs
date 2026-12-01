//! The Radar's sizable columns on the desktop: the repository, the branches, the `#`, the author and the
//! age (the terminal UI's `radar/columns.rs`). A width is counted in cells like the terminal's and kept in
//! the same `radar.toml` (`RadarState::columns`), `None` = automatic. Keys: `C` picks, `[` `]` size,
//! `0` resets, `=` fits the picked one, `+` fits all; the palette rows are the same commands. Here, the
//! rules over the data, no window.

use gitpoulpi_app::palette::vocab::radar::ColumnCmd;
use gitpoulpi_i18n::msg;
use gitpoulpi_session::RadarColumns;

use super::state::RadarModel;

/// How wide a cell is on screen, in pixels.
pub const CELL_PX: f32 = 7.5;
pub use super::geo::{MAX_NUM_WIDTH, MAX_WIDTH, MIN_WIDTH};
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

    /// Where the column's measured widths sit in `RadarModel::col_eff` (the terminal UI's `slot`).
    pub fn slot(self) -> usize {
        match self {
            Col::Repo => 0,
            Col::Author => 1,
            Col::Num => 2,
            Col::Age => 3,
            Col::Branches => 4,
        }
    }
}

impl RadarModel {
    fn limit_of(&self, col: Col) -> usize {
        match col {
            Col::Repo => self.repo_max,
            Col::Num => MAX_NUM_WIDTH,
            _ => MAX_WIDTH,
        }
    }

    /// The width in cells the last paint gave a column (0 = none shows it).
    pub fn width_of(&self, col: Col) -> usize {
        self.col_eff[col.slot()]
    }

    /// Sets a column's width (clamped), `None` = automatic.
    pub fn set_width(&mut self, col: Col, width: Option<usize>) {
        let limit = self.limit_of(col);
        let value = width.map(|w| w.clamp(MIN_WIDTH, limit) as u16);
        match col {
            Col::Repo => self.state.columns.repo = value,
            Col::Branches => self.state.columns.branches = value,
            Col::Num => self.state.columns.number = value,
            Col::Author => self.state.columns.author = value,
            Col::Age => self.state.columns.age = value,
        }
    }

    /// Runs a column command; `picked` is the keyboard's column (the repository's when none is). Returns
    /// the line to say.
    pub fn column_command(&mut self, picked: &mut Option<Col>, cmd: ColumnCmd) -> String {
        let text = match cmd {
            ColumnCmd::Pick => {
                let from = picked.and_then(|p| ORDER.iter().position(|c| *c == p));
                let next = (1..=ORDER.len())
                    .map(|k| ORDER[(from.unwrap_or(ORDER.len() - 1) + k) % ORDER.len()])
                    .find(|c| *c == Col::Repo || self.width_of(*c) > 0)
                    .unwrap_or(Col::Repo);
                *picked = Some(next);
                return msg::radar::column_picked(next.name(), self.width_of(next) as u64);
            }
            ColumnCmd::Wider | ColumnCmd::Narrower => {
                let col = picked.unwrap_or(Col::Repo);
                *picked = Some(col);
                let now = self.width_of(col);
                let next = if cmd == ColumnCmd::Wider {
                    now + KEY_STEP
                } else {
                    now.saturating_sub(KEY_STEP)
                };
                self.set_width(col, Some(next));
                self.save_state();
                // What the next paint will use; the message reports it.
                let shown = next.clamp(MIN_WIDTH, self.limit_of(col));
                self.col_eff[col.slot()] = shown;
                return msg::radar::column_width(col.name(), shown as u64);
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
                let shown = self.fit_one(col);
                msg::radar::column_width(col.name(), shown as u64)
            }
            ColumnCmd::FitAll => {
                for col in ORDER {
                    // A column no row has (no author) stays out.
                    if self.col_content[col.slot()] > 0 {
                        self.fit_one(col);
                    }
                }
                msg::log_table::COLUMNS_FITTED_ALL.get().to_string()
            }
        };
        self.save_state();
        text
    }

    /// One column's fit: unsized again when its automatic width already shows every entry, else the width of
    /// the widest one (within the limit).
    pub fn fit_one(&mut self, col: Col) -> usize {
        let slot = col.slot();
        let content = self.col_content[slot];
        let shown = if self.col_auto[slot] >= content {
            self.set_width(col, None);
            self.col_auto[slot]
        } else {
            let w = content.clamp(MIN_WIDTH, self.limit_of(col));
            self.set_width(col, Some(w));
            w
        };
        self.col_eff[slot] = shown;
        shown
    }
}

