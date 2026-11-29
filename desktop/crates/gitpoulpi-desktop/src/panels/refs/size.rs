//! The sections' own heights: `Ctrl+N +` / `Ctrl+N -` grow or shrink the section the cursor is in. The
//! heights are the terminal UI's own (`sidebar_heights` of the session's layout, in rows of the section's
//! body plus its two border rows), so both frontends keep the same choice; `0` is "automatic".

use gitpoulpi_i18n::msg;
use gpui_kit::Context;

use super::model::Kind;
use super::{RefsPanel, ROW_H};

/// The fewest and most body rows a section can be given by the keys.
const MIN_ROWS: u16 = 1;
const MAX_ROWS: u16 = 60;

/// The persisted slot of a section: `kind.section().index()`, a value of `0` meaning automatic.
pub(super) fn stored(heights: &[u16], kind: Kind) -> Option<u16> {
    heights
        .get(kind.section().index())
        .copied()
        .filter(|h| *h > 2)
        .map(|h| h - 2)
}

impl RefsPanel {
    /// The section the keys act on: the one the cursor is in, else the first.
    pub fn active_kind(&self) -> Option<Kind> {
        self.cursor
            .as_ref()
            .map(|(k, _)| *k)
            .filter(|k| self.sections.iter().any(|s| s.kind == *k))
            .or_else(|| self.sections.first().map(|s| s.kind))
    }

    /// The body rows the user gave `kind`, when it was resized.
    pub fn user_rows(&self, kind: Kind) -> Option<u16> {
        stored(&self.heights, kind)
    }

    /// The pixels of a section's body for `rows` rows.
    pub(super) fn body_px(rows: usize) -> f32 {
        rows.max(1) as f32 * ROW_H + 8.0
    }

    /// Grows (`delta > 0`) or shrinks the active section by `delta` rows. Returns the status line.
    pub fn resize_section(&mut self, delta: i32, cx: &mut Context<Self>) -> String {
        let Some(kind) = self.active_kind() else {
            return String::new();
        };
        let title = kind.section().display_title();
        let open = !self.closed.contains(&kind);
        let shown = self
            .sections
            .iter()
            .find(|s| s.kind == kind)
            .map_or(0, |s| s.rows.len());
        if !open || shown == 0 {
            return msg::input::section_not_expanded(title);
        }
        let base = self
            .user_rows(kind)
            .unwrap_or_else(|| shown.clamp(1, usize::from(MAX_ROWS)) as u16);
        let rows = (i32::from(base) + delta).clamp(i32::from(MIN_ROWS), i32::from(MAX_ROWS)) as u16;
        let index = kind.section().index();
        if self.heights.len() <= index {
            self.heights.resize(index + 1, 0);
        }
        self.heights[index] = rows + 2;
        gitpoulpi_link::session_store::save_sidebar_heights(self.backend.session(), &self.heights);
        cx.notify();
        msg::input::section_rows(u64::from(rows), title)
    }

    /// Every section back to its automatic height.
    pub fn reset_section_sizes(&mut self, cx: &mut Context<Self>) -> String {
        self.heights.clear();
        gitpoulpi_link::session_store::save_sidebar_heights(self.backend.session(), &self.heights);
        cx.notify();
        msg::input::SECTIONS_AUTO_HEIGHT.get().to_string()
    }
}
