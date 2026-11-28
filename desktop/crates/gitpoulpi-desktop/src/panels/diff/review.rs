//! What the review view reads from and asks of the diff pane: the file the pane shows, the line the
//! cursor (or the line selection) stands for as a comment anchor, and a jump to a line. The numbers are
//! the shared diff model's (`DiffRow::numbers`), the ones the host's threads are anchored on.

use gitpoulpi_app::diff::RowChange;
use gitpoulpi_hosting::DiffSide;
use gpui_kit::Context;

use super::DiffPane;

/// Where a comment started now lands in the diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub side: DiffSide,
    /// The (last) line commented, on `side`.
    pub line: u32,
    /// For a context line, its number on the other side.
    pub other_line: Option<u32>,
    /// The first line of a selected range.
    pub start_line: Option<u32>,
}

impl DiffPane {
    /// The index of the file shown among the files given to [`DiffPane::show`].
    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// The side and number a row stands for: the new side when the row has one, else the old one.
    fn row_anchor(&self, row: usize) -> Option<(DiffSide, u32, Option<u32>)> {
        let meta = self.rows.meta.get(row)?;
        let [old, new] = meta.numbers;
        match (old, new) {
            (o, Some(n)) => Some((
                DiffSide::New,
                n,
                // Only an unchanged line has the same line on both sides.
                o.filter(|_| meta.change == RowChange::None),
            )),
            (Some(o), None) => Some((DiffSide::Old, o, None)),
            _ => None,
        }
    }

    /// The comment anchor of the cursor row, or of the selected range of rows (the first and the last
    /// line of the cursor's side); `None` on a header, a notice or a row with no line.
    pub fn review_anchor(&self) -> Option<Anchor> {
        let (side, line, other) = self.row_anchor(self.cursor)?;
        let Some((from, to)) = self.selection() else {
            return Some(Anchor {
                side,
                line,
                other_line: other,
                start_line: None,
            });
        };
        let on_side = |row: usize| {
            self.row_anchor(row)
                .filter(|(s, _, _)| *s == side)
                .map(|(_, n, _)| n)
        };
        let first = (from..=to).find_map(on_side).unwrap_or(line);
        let last = (from..=to).rev().find_map(on_side).unwrap_or(line);
        Some(Anchor {
            side,
            line: last,
            other_line: None,
            start_line: (first != last).then_some(first),
        })
    }

    /// Puts the cursor on the row that shows `line` of `side` and scrolls to it. `false` when the file's
    /// diff has no such line.
    pub fn go_to_line(&mut self, side: DiffSide, line: u32, cx: &mut Context<Self>) -> bool {
        let slot = usize::from(side == DiffSide::New);
        let found = self
            .rows
            .meta
            .iter()
            .position(|m| m.numbers[slot] == Some(line));
        match found {
            Some(row) => {
                self.anchor = None;
                self.set_cursor(row, false, cx);
                true
            }
            None => false,
        }
    }

    /// The first row of the file's hunks that shows a line (where a file opens), for tests.
    pub fn row_numbers(&self, row: usize) -> Option<[Option<u32>; 2]> {
        self.rows.meta.get(row).map(|m| m.numbers)
    }
}
