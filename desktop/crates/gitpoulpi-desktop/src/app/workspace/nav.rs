//! What the `Ctrl+N` keys that size things do to the window: the Refs and right panes' widths, the
//! Refs sections' heights and the commit message block's height. Each answers a status line, like the
//! terminal UI's.

use gitpoulpi_i18n::msg;
use gpui_kit::{px, Context, Window};

use super::Workspace;
use crate::prefs::LayoutPrefs;

/// One key press moves a pane's edge this far, in pixels.
pub const PANE_STEP: f32 = 24.0;

/// Which side pane a key sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePane {
    /// The Refs sidebar (left).
    Refs,
    /// The right pane (details, working changes).
    Status,
}

impl Workspace {
    /// Widens (`delta > 0`) or narrows the pane by `delta` pixels. A pane that is hidden comes back first,
    /// as in the terminal UI (widening what is not there would change nothing visible).
    pub fn resize_side_pane(
        &mut self,
        pane: SidePane,
        delta: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> String {
        let shown = match pane {
            SidePane::Refs => &mut self.show_left,
            SidePane::Status => &mut self.show_right,
        };
        if !*shown {
            *shown = true;
            self.save_panes(cx);
            cx.notify();
            return self.pane_width_text(pane, cx);
        }
        let sizes: Vec<f32> = self
            .panes
            .read(cx)
            .sizes()
            .iter()
            .map(|s| s.as_f32())
            .collect();
        let (ix, range) = match pane {
            SidePane::Refs => (0, LayoutPrefs::left_range()),
            SidePane::Status => (sizes.len().saturating_sub(1), LayoutPrefs::right_range()),
        };
        if let Some(now) = sizes.get(ix).copied().filter(|_| sizes.len() >= 2) {
            let next = (now + delta).clamp(range.0, range.1);
            self.panes
                .update(cx, |p, cx| p.resize_panel(ix, px(next), window, cx));
        }
        self.pane_width_text(pane, cx)
    }

    /// `Refs pane: 23% of the width`, from the sizes the panes report.
    fn pane_width_text(&self, pane: SidePane, cx: &Context<Self>) -> String {
        let sizes: Vec<f32> = self
            .panes
            .read(cx)
            .sizes()
            .iter()
            .map(|s| s.as_f32())
            .collect();
        let total: f32 = sizes.iter().sum();
        let one = match pane {
            SidePane::Refs => sizes.first(),
            SidePane::Status => sizes.last(),
        };
        let pct = match one {
            Some(w) if total > 0.0 => (w / total * 100.0).round() as u64,
            _ => 0,
        };
        match pane {
            SidePane::Refs => msg::input::refs_pane_width(pct),
            SidePane::Status => msg::input::status_pane_width(pct),
        }
    }

    /// Grows or shrinks the active Refs section by `delta` rows.
    pub fn resize_refs_section(&mut self, delta: i32, cx: &mut Context<Self>) -> String {
        self.refs.update(cx, |r, cx| r.resize_section(delta, cx))
    }

    /// Grows or shrinks the commit message block by `delta` rows.
    pub fn resize_commit_message(&mut self, delta: i32, cx: &mut Context<Self>) -> String {
        self.right.update(cx, |r, cx| r.resize_message(delta, cx))
    }
}
