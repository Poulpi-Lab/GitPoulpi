//! What an AI agent's view intents ask of the File View and Blame: put the cursor on a line, tint a range,
//! and say where the view stands (`ui state`'s `file`). View-only: nothing here edits, stages or checks out.

use crate::zoom::zpx;
use gitpoulpi_link::ui_viewer::scroll_for;
use gpui_kit::{Context, ListOffset};

use super::insight::{Body, InsightPanel, Mode};
use super::look::line_h;

/// Where a placement ended up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// The file has not arrived yet: ask again.
    Waiting,
    /// The view shows a notice (binary, too large, an error), not lines.
    NoLines,
    /// Placed; `clamped` is set when the line was past the end and the last one was taken.
    At { clamped: bool, len: usize },
}

impl InsightPanel {
    /// Whether the answer to the read is in (lines or a notice).
    pub fn agent_loaded(&self) -> bool {
        self.asked.is_none() && !matches!(self.body, Body::Loading)
    }

    /// The notice the view shows instead of lines, when it does.
    pub fn agent_notice(&self) -> Option<&str> {
        match &self.body {
            Body::Notice(text) => Some(text),
            _ => None,
        }
    }

    fn viewport_rows(&self) -> usize {
        let h = self.list.viewport_bounds().size.height.as_f32();
        if h <= 0.0 {
            30
        } else {
            ((h / line_h()) as usize).max(1)
        }
    }

    /// Puts the cursor on 1-based `line` (scrolled a third of the way down) and tints `highlight`
    /// (1-based, inclusive) or the line itself.
    pub fn agent_place(
        &mut self,
        line: Option<u32>,
        highlight: Option<(u32, u32)>,
        cx: &mut Context<Self>,
    ) -> Placed {
        if !self.agent_loaded() {
            return Placed::Waiting;
        }
        let len = self.rows();
        if len == 0 {
            return Placed::NoLines;
        }
        let last = len - 1;
        let first = line.or(highlight.map(|h| h.0));
        let mut clamped = false;
        if let Some(l) = first {
            let row = (l as usize).saturating_sub(1);
            clamped = row > last;
            self.cursor = row.min(last);
            let top = scroll_for(self.cursor, self.viewport_rows());
            self.list.scroll_to(ListOffset {
                item_ix: top,
                offset_in_item: zpx(0.0),
            });
        }
        self.highlight = highlight.or(line.map(|l| (l, l))).map(|(a, b)| {
            (
                (a as usize).saturating_sub(1).min(last),
                (b.max(a) as usize).saturating_sub(1).min(last),
            )
        });
        cx.notify();
        Placed::At { clamped, len }
    }

    /// Tints 1-based `from..=to` and, with `scroll`, puts the cursor on `from`. `false` when there are no
    /// lines to tint.
    pub fn agent_highlight(
        &mut self,
        from: u32,
        to: u32,
        scroll: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.rows() == 0 || self.agent_notice().is_some() {
            return false;
        }
        if scroll {
            self.agent_place(Some(from), Some((from, to)), cx);
        } else {
            let last = self.rows() - 1;
            self.highlight = Some((
                (from as usize).saturating_sub(1).min(last),
                (to.max(from) as usize).saturating_sub(1).min(last),
            ));
            cx.notify();
        }
        true
    }

    /// `ui state`'s `file` for this view.
    pub fn agent_state(&self) -> serde_json::Value {
        let t = self.target();
        let len = self.rows();
        let top = self.list.logical_scroll_top().item_ix;
        let last_visible = (top + self.viewport_rows()).min(len);
        let at = if t.worktree {
            if t.staged {
                serde_json::json!("index")
            } else {
                serde_json::json!("worktree")
            }
        } else {
            serde_json::json!({ "rev": t.at.to_hex() })
        };
        serde_json::json!({
            "mode": match self.mode() { Mode::File => "content", Mode::Blame => "blame" },
            "path": t.path.to_string_lossy().replace('\\', "/"),
            "at": at,
            "selected_line": (len > 0).then_some(self.cursor() + 1),
            "visible_lines": (len > 0).then_some([top + 1, last_visible]),
            "h_offset": 0,
            "highlight": self.highlight.map(|(a, b)| [a + 1, b + 1]),
        })
    }
}
