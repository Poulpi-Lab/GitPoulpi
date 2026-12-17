//! The commit message block's own height: `Ctrl+N ]` / `Ctrl+N [` grow or shrink it by a row. The height
//! is the terminal UI's own (`commit_message_rows` of the session's layout), `0` meaning automatic.

use gitpoulpi_i18n::msg;
use gpui_kit::Context;

use super::{Mode, RightPanel};

/// Height of one line of the message, in pixels.
const LINE_PX: f32 = 18.0;
/// The automatic block: what the text needs, up to this height.
pub(super) const AUTO_MAX_PX: f32 = 220.0;
/// The most rows the keys give the block.
const MAX_ROWS: u16 = 40;

/// The pixels of a block of `rows` rows.
pub(super) fn rows_px(rows: u16) -> f32 {
    f32::from(rows) * crate::zoom::scale(LINE_PX)
}

impl RightPanel {
    /// The rows the user gave the message block, `0` when it is automatic.
    pub fn message_rows(&self) -> u16 {
        self.message_rows
    }

    /// The message block back to its automatic height.
    pub fn reset_message(&mut self, cx: &mut Context<Self>) -> String {
        self.message_rows = 0;
        gitpoulpi_link::session_store::save_commit_message_rows(self.backend.session(), 0);
        cx.notify();
        msg::input::MESSAGE_AUTO_HEIGHT.get().to_string()
    }

    /// Grows or shrinks the message block by `delta` rows. Returns the status line.
    pub fn resize_message(&mut self, delta: i32, cx: &mut Context<Self>) -> String {
        if !matches!(self.mode, Mode::Commit(..)) {
            return msg::input::SELECT_COMMIT_RESIZE.get().to_string();
        }
        let base = if self.message_rows > 0 {
            self.message_rows
        } else {
            (AUTO_MAX_PX / LINE_PX) as u16
        };
        self.message_rows = (i32::from(base) + delta).clamp(1, i32::from(MAX_ROWS)) as u16;
        gitpoulpi_link::session_store::save_commit_message_rows(
            self.backend.session(),
            self.message_rows,
        );
        cx.notify();
        msg::input::message_rows(u64::from(self.message_rows))
    }

    /// A press on the message block's bottom border: the drag that resizes it begins (the terminal UI's
    /// `CommitMessageBoundary`).
    pub(super) fn start_message_drag(&mut self, cx: &mut Context<Self>) {
        if matches!(self.mode, Mode::Commit(..)) {
            self.message_drag = true;
            cx.notify();
        }
    }

    /// The pointer moved with the border held: the block ends where the pointer is, a row at a time, from
    /// one row up to [`MAX_ROWS`] (the terminal UI's `row - top - 1` rows).
    pub(super) fn drag_message(&mut self, y: gpui_kit::Pixels, cx: &mut Context<Self>) {
        if !self.message_drag {
            return;
        }
        let Some(b) = self.message_bounds.get() else {
            return;
        };
        let rows = ((y - b.top()).as_f32() / crate::zoom::scale(LINE_PX)).round() as i32;
        let rows = rows.clamp(1, i32::from(MAX_ROWS)) as u16;
        if rows != self.message_rows {
            self.message_rows = rows;
            cx.notify();
        }
    }

    /// The border was let go: the height is kept (the session's layout, as the terminal UI keeps it).
    pub(super) fn end_message_drag(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.message_drag) {
            gitpoulpi_link::session_store::save_commit_message_rows(
                self.backend.session(),
                self.message_rows,
            );
            cx.notify();
        }
    }

    /// Whether the message block's border is being dragged (tests).
    pub fn is_dragging_message(&self) -> bool {
        self.message_drag
    }

    /// How far the message block is scrolled, in pixels (tests).
    pub fn message_scrolled(&self) -> f32 {
        -self.message_scroll.offset().y.as_f32()
    }

    /// Scrolls the message block by `rows` rows (negative: up), clamped to the text, as the terminal UI's
    /// `Commit Details: Scroll Message Up / Down` do. Returns the status line, empty when it moved.
    pub fn scroll_message(&mut self, rows: i32, cx: &mut Context<Self>) -> String {
        if !matches!(self.mode, Mode::Commit(..)) {
            return msg::input::SELECT_COMMIT_RESIZE.get().to_string();
        }
        let max = self.message_scroll.max_offset().y;
        let at = self.message_scroll.offset();
        let step = gpui_kit::px(rows as f32 * crate::zoom::scale(LINE_PX));
        let y = (at.y - step).max(-max).min(gpui_kit::px(0.0));
        self.message_scroll.set_offset(gpui_kit::point(at.x, y));
        cx.notify();
        String::new()
    }
}
