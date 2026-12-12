//! The sections' own heights: `Ctrl+N +` / `Ctrl+N -` grow or shrink the section the cursor is in. The
//! heights are the terminal UI's own (`sidebar_heights` of the session's layout, in rows of the section's
//! body plus its two border rows), so both frontends keep the same choice; `0` is "automatic".

use gitpoulpi_i18n::msg;
use gpui_kit::Context;

use super::model::Kind;
use super::{row_h, RefsPanel};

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

/// A section's bottom splitter being dragged: which section, where the pointer was (window y) and how many
/// body rows the section had.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SplitDrag {
    kind: Kind,
    start_y: f32,
    start_rows: u16,
    /// Set by the first move: a press without a move changes nothing.
    start_set: bool,
}

impl RefsPanel {
    /// The body rows `kind` shows now: the user's, else its content up to the automatic limit.
    fn shown_rows(&self, kind: Kind) -> u16 {
        if let Some(n) = self.user_rows(kind) {
            return n;
        }
        let rows = self.section(kind).map_or(1, |s| s.rows.len());
        (((Self::auto_body_px(rows) - crate::zoom::scale(8.0)) / row_h()).round() as u16)
            .clamp(MIN_ROWS, MAX_ROWS)
    }

    /// The draggable rule under section `si`: dragging it down gives the section more rows, up fewer
    /// (the terminal UI's separators between LOCAL / REMOTE / ...). Only an open section with rows has
    /// one; the others get a plain gap.
    pub(super) fn section_splitter(
        &mut self,
        si: usize,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        use gpui_kit::{div, InteractiveElement as _, IntoElement as _, MouseButton};
        let Some(section) = self.sections.get(si) else {
            return div().into_any_element();
        };
        let kind = section.kind;
        let resizable = !self.closed.contains(&kind) && !section.rows.is_empty();
        let skin = cx.global::<crate::theme::Skin>().clone();
        // The hairline between two sections: the splitter of the section above it, or a plain line
        // when that one cannot be sized.
        if !resizable {
            return crate::util::splitter::rule(format!("sec-rule-{si}"), &skin).into_any_element();
        }
        let held = self.split.is_some_and(|d| d.kind == kind);
        crate::util::splitter::grip_bounding(
            format!("sec-split-{si}"),
            crate::util::splitter::Line::Horizontal,
            held,
            Some(skin.border),
            &skin,
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                // Dragging a border puts the layout back first, then resizes as before.
                this.restore_sections(cx);
                this.split = Some(SplitDrag {
                    kind,
                    start_y: ev.position.y.as_f32(),
                    start_rows: this.shown_rows(kind),
                    start_set: true,
                });
            }),
        )
        .into_any_element()
    }

    /// The pointer moved with the splitter held: the section follows, a row at a time, inside 1..=60 rows.
    pub(super) fn drag_split(&mut self, y: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.split.filter(|d| d.start_set) else {
            return;
        };
        let delta = ((y - drag.start_y) / row_h()).round() as i32;
        let rows = (i32::from(drag.start_rows) + delta)
            .clamp(i32::from(MIN_ROWS), i32::from(MAX_ROWS)) as u16;
        let index = drag.kind.section().index();
        if self.heights.len() <= index {
            self.heights.resize(index + 1, 0);
        }
        if self.heights[index] != rows + 2 {
            self.heights[index] = rows + 2;
            cx.notify();
        }
    }

    /// The splitter was let go: the heights are kept (the terminal UI's, in the session's layout).
    pub(super) fn end_split(&mut self, cx: &mut Context<Self>) {
        if self.split.take().is_some() {
            gitpoulpi_link::session_store::save_sidebar_heights(
                self.backend.session(),
                &self.heights,
            );
            cx.notify();
        }
    }

    /// Scrolls the stack so section `kind` is on screen (the keyboard moved to it).
    pub(super) fn reveal_section(&mut self, kind: Kind) {
        if let Some(si) = self.sections.iter().position(|s| s.kind == kind) {
            self.pane_scroll.scroll_to_item(2 * si);
        }
    }

    /// Whether a section's splitter is being dragged (tests).
    pub fn is_splitting(&self) -> bool {
        self.split.is_some()
    }

    /// The body rows a section shows now (tests).
    pub fn section_rows_shown(&self, kind: Kind) -> u16 {
        self.shown_rows(kind)
    }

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
        rows.max(1) as f32 * row_h() + crate::zoom::scale(8.0)
    }

    /// The pixels of an automatic section's body: its rows up to a limit of about 240 pixels, in whole rows
    /// (a cap between two rows left the top of the next one under the frame once the pane shortened it).
    pub(super) fn auto_body_px(rows: usize) -> f32 {
        let cap =
            ((crate::zoom::scale(240.0) - crate::zoom::scale(8.0)) / row_h()).floor() as usize;
        Self::body_px(rows.min(cap.max(1)))
    }

    /// Grows (`delta > 0`) or shrinks the active section by `delta` rows. Returns the status line.
    pub fn resize_section(&mut self, delta: i32, cx: &mut Context<Self>) -> String {
        // Growing or shrinking a section puts the layout back first.
        self.restore_sections(cx);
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
        // Measured from the height the section is drawn at (the terminal UI's `current`), not from its
        // row count: an automatic height is capped, so counting rows made the section jump.
        let base = self.shown_rows(kind);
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
