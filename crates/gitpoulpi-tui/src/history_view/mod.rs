//! The File History split view: the file's commits on the left, the
//! selected commit's diff of that file on the right.
//!
//! The right side is **the ordinary Diff view**, not a copy of it: the view
//! keeps `diff_view_state` open as a `DiffSource::Compare` state keyed by
//! [`HISTORY_KEY`], so every mode (hunk / inline / split, word diff,
//! minimap, wrap), the scrollbars and the keys come for free and the daemon
//! round trip is the one the Diff view already makes (`working_diff`,
//! latest request wins, stale answers ignored). This module owns what is
//! new: the paged list of commits, the selection (a row or a range), which
//! diff that selection stands for ([`HistoryView::diff_spec`]), a small
//! per-selection cache and a debounce so a held arrow key asks for one diff,
//! not one per repeat.
//!
//! The History *intent* (`FileInsightKind::History`, created by the ten
//! places that open a history) is promoted into this view at the next tick
//! ([`HistoryView::promote`]); nothing ever sends it to the daemon.

mod actions;
mod render;

use std::time::Instant;

use gitpoulpi_core::domain::{DiffTarget, FileHistoryEntry, Oid};
use ratatui::layout::Rect;

use crate::daemon_link::FileInsightRequest;
use crate::diff_view::{DiffSource, DiffViewState};

pub(crate) use actions::{menu_entries, HistoryAction};
pub(crate) use gitpoulpi_link::history_model::{
    clamp_pct, DiffSync, HistoryModel, Pane, ViewMode, DEBOUNCE, HISTORY_KEY, SPLIT_STEP,
};
#[cfg(test)]
pub(crate) use gitpoulpi_link::history_model::{DEFAULT_SPLIT_PCT, SPLIT_PCT_RANGE};
pub(crate) use render::{render_list, render_strip, HistoryHit, ListPaint};

/// Narrower than this the list has no room for the diff beside it.
const MIN_COLS: u16 = 12;
/// Terminal rows one commit takes in the list: the summary line and the
/// author line. Every row arithmetic (paint, clicks, the wheel, the
/// scrollbar, paging) goes through this one constant.
pub(crate) const ROW_H: u16 = 2;
/// Rows of the splitter lost to a header: none, the list is laid out under
/// the view's bar (which spans the whole central column), so the splitter
/// is as tall as the list.
pub(crate) const HEADER_ROWS: u16 = 0;

pub(crate) struct HistoryView {
    /// Everything that is not painting: reached by field and method through
    /// `Deref`.
    pub(crate) model: HistoryModel,
    /// The reopen strip as last painted (empty while the list is shown).
    pub(crate) strip: Rect,
    /// The list's bordered rect and the rows inside it, as last painted
    /// (empty when not drawn): what the mouse and the scrollbar read.
    pub(crate) list_area: Rect,
    pub(crate) rows_area: Rect,
    /// The central column the view was last laid out in.
    pub(crate) column: Rect,
}

impl std::ops::Deref for HistoryView {
    type Target = HistoryModel;
    fn deref(&self) -> &HistoryModel {
        &self.model
    }
}

impl std::ops::DerefMut for HistoryView {
    fn deref_mut(&mut self) -> &mut HistoryModel {
        &mut self.model
    }
}

impl HistoryView {
    /// The view an open History request stands for.
    pub(crate) fn promote(request: &FileInsightRequest, split_pct: u16) -> Self {
        HistoryView {
            model: HistoryModel::promote(request, split_pct),
            strip: Rect::default(),
            list_area: Rect::default(),
            rows_area: Rect::default(),
            column: Rect::default(),
        }
    }

    /// The commit to read the file *at* for an entry (see [`HistoryModel::read_at`]).
    pub(crate) fn read_at(entry: &FileHistoryEntry) -> Oid {
        HistoryModel::read_at(entry)
    }

    /// Forgets what was painted: the list is not on screen this frame.
    pub(crate) fn forget_list(&mut self) {
        self.list_area = Rect::default();
        self.rows_area = Rect::default();
        self.strip = Rect::default();
    }

    /// The splitter's cells, along the right side's left edge under its bar
    /// row, for a list that `split` laid out in `column`.
    pub(crate) fn divider_rect(&self, column: Rect) -> Rect {
        let (list, _) = self.split(column);
        Rect::new(
            list.right(),
            column.y + HEADER_ROWS,
            1,
            column.height.saturating_sub(HEADER_ROWS),
        )
    }

    /// The list's rect and the diff's, in `column`. Too narrow for both:
    /// the diff alone is not an option (the list is the view), so the list
    /// keeps `MIN_COLS` and the diff takes what is left, down to nothing.
    pub(crate) fn split(&self, column: Rect) -> (Rect, Rect) {
        let width = column.width;
        let list = ((width as u32 * self.split_pct as u32) / 100) as u16;
        let list = list.clamp(MIN_COLS.min(width), width);
        let list = if width.saturating_sub(list) < MIN_COLS {
            width.saturating_sub(MIN_COLS).max(MIN_COLS.min(width))
        } else {
            list
        };
        (
            Rect::new(column.x, column.y, list, column.height),
            Rect::new(
                column.x + list,
                column.y,
                width.saturating_sub(list),
                column.height,
            ),
        )
    }

    /// The percentage a pointer at `col` stands for.
    pub(crate) fn pct_at(&self, col: u16) -> u16 {
        let width = self.column.width.max(1) as u32;
        let from = col.saturating_sub(self.column.x) as u32;
        clamp_pct((from * 100 / width) as u16)
    }

    // ---- the diff on the right -------------------------------------------

    /// Whether `state` is this view's diff.
    pub(crate) fn owns(state: &DiffViewState) -> bool {
        state.source == DiffSource::Compare && state.commit == HISTORY_KEY
    }

    /// The diff state to start with: before the first page lands there is no
    /// selection, so it follows the walk's own commit.
    pub(crate) fn initial_state(&self) -> DiffViewState {
        let target = DiffTarget::CommitVsParent(self.start);
        let mut state = DiffViewState::for_compare(HISTORY_KEY, target, 0, self.path.clone())
            .resume_last_used();
        state.also_path = None;
        state
    }

    /// Points `state` at the selection once it has stood for the debounce
    /// (or its diff is already cached). Returns when a later look is due.
    pub(crate) fn sync_diff(
        &mut self,
        state: &mut Option<DiffViewState>,
        now: Instant,
    ) -> Option<Instant> {
        let intact = state.as_ref().is_some_and(Self::owns);
        match self.model.sync_diff(intact, now) {
            DiffSync::Keep => None,
            DiffSync::Wait(due) => Some(due),
            DiffSync::Show(spec) => {
                let mut next = DiffViewState::for_compare(
                    HISTORY_KEY,
                    spec.target.clone(),
                    0,
                    spec.path.clone(),
                )
                .resume_last_used();
                next.also_path = spec.also.clone();
                *state = Some(next);
                None
            }
        }
    }

    // ---- rows -------------------------------------------------------------

    /// Whole rows the list shows (at least one).
    pub(crate) fn viewport_rows(&self) -> usize {
        usize::from(self.rows_area.height / ROW_H).max(1)
    }

    /// The screen row `row` starts on, as last painted.
    pub(crate) fn row_y(&self, row: usize) -> u16 {
        self.rows_area.y + (row.saturating_sub(self.offset) as u16) * ROW_H
    }
}

#[cfg(test)]
mod tests;
