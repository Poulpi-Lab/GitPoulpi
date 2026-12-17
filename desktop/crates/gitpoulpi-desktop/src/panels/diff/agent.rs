//! What an AI agent's view intents ask of the diff pane: find the row that shows a file line, put the cursor
//! and the scroll there, tint a band, pick this view's layout, and say where the pane stands (`ui state`'s
//! `diff`). View-only: the layout is this pane's, never the saved preference; nothing stages or edits.

use crate::zoom::zpx;
use gitpoulpi_link::ui_viewer::scroll_for;
use gpui_kit::{Context, ListOffset};

use super::{line_h, DiffPane, DiffSource};

/// A band an agent tinted: the side (0 old, 1 new) and the 1-based file lines, inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Band {
    pub side: usize,
    pub from: u32,
    pub to: u32,
}

impl DiffPane {
    /// Whether the rows on screen are the real diff of the file in the layout asked for: the build is done,
    /// a chosen encoding's read is back, and the whole-file layout has the file's text.
    pub fn agent_ready(&self) -> bool {
        if self.loading || self.reading || self.files.is_empty() {
            return false;
        }
        self.opts.hunks_only || self.full_key.is_none() || self.full_lines.is_some()
    }

    /// The first row showing `line` of `side` (0 old, 1 new).
    pub fn agent_row_of(&self, side: usize, line: u32) -> Option<usize> {
        self.rows
            .meta
            .iter()
            .position(|r| r.numbers[side.min(1)] == Some(line))
    }

    fn viewport_rows(&self) -> usize {
        let h = self.list.viewport_bounds().size.height.as_f32();
        if h <= 0.0 {
            30
        } else {
            ((h / line_h()) as usize).max(1)
        }
    }

    /// The cursor on `row`, scrolled a third of the way down.
    pub fn agent_place_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let last = self.rows.lines.len().saturating_sub(1);
        self.cursor = row.min(last);
        self.anchor = None;
        let top = scroll_for(self.cursor, self.viewport_rows());
        self.list.scroll_to(ListOffset {
            item_ix: self.item_of_row(top),
            offset_in_item: zpx(0.0),
        });
        cx.notify();
    }

    /// This pane's layout (not the saved preference).
    pub fn agent_set_split(&mut self, split: bool, cx: &mut Context<Self>) {
        if self.opts.split != split {
            self.opts.split = split;
            self.rebuild(cx);
        }
    }

    /// Only the hunks, or the whole file with the hunks in place (this pane's, not the saved preference).
    pub fn agent_set_hunks_only(&mut self, hunks_only: bool, cx: &mut Context<Self>) {
        // An agent's look is not the user's choice: nothing is saved (the terminal UI's `agent_look`).
        if self.opts.hunks_only != hunks_only {
            self.opts.hunks_only = hunks_only;
            self.rebuild(cx);
        }
    }

    pub fn agent_set_band(&mut self, band: Option<Band>, cx: &mut Context<Self>) {
        self.agent_band = band;
        cx.notify();
    }

    pub fn agent_band(&self) -> Option<Band> {
        self.agent_band
    }

    /// `ui state`'s `diff` for the open pane.
    pub fn agent_state(&self) -> serde_json::Value {
        let target = match self.source {
            DiffSource::Unstaged => serde_json::json!("unstaged"),
            DiffSource::Staged => serde_json::json!("staged"),
            DiffSource::Commit => match (self.single_commit(), &self.compare) {
                (Some(oid), _) => serde_json::json!({ "commit": oid.to_hex() }),
                (None, Some(compare)) => serde_json::json!({ "compare": format!("{compare:?}") }),
                (None, None) => serde_json::Value::Null,
            },
        };
        let meta = &self.rows.meta;
        let cursor_line = meta
            .get(self.cursor)
            .and_then(|r| r.numbers[1].or(r.numbers[0]));
        let top = self.top_row();
        let end = (top + self.viewport_rows()).min(meta.len());
        let span = |side: usize| {
            let slice = meta.get(top..end)?;
            let lo = slice.iter().find_map(|r| r.numbers[side])?;
            let hi = slice.iter().rev().find_map(|r| r.numbers[side])?;
            Some([lo, hi])
        };
        serde_json::json!({
            "target": target,
            "path": self.current_path().map(|p| p.to_string_lossy().replace('\\', "/")),
            "layout": if self.opts.split { "split" } else { "inline" },
            "whole_file": !self.opts.hunks_only,
            "cursor_line": cursor_line,
            "visible_lines": span(1).or_else(|| span(0)),
            "highlight": self.agent_band.map(|b| serde_json::json!({
                "side": if b.side == 0 { "old" } else { "new" },
                "lines": [b.from, b.to],
            })),
        })
    }
}
