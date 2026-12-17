//! Keys of the merge view that the shared keymap does not bind: the A / B / Base panes' arrows and Esc, a
//! card's keys, the Output's Esc and editing keys.

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::merge_view::{MergeCmd, MergePane};
use gitpoulpi_core::domain::ConflictSide;
use gpui_kit::{Context, KeyDownEvent, Window};

use super::cards::card_cmd_of;
use super::MergePanel;

/// The cap on a pending vim-style count (`chrome::MAX_PENDING_COUNT` of the terminal UI).
const MAX_PENDING_COUNT: u32 = 9999;

/// Whether a typed character extends a pending count: a leading `1`-`9`, or any digit once a count is
/// pending (a bare `0` is never a count start; the terminal's `is_count_digit`).
fn is_count_digit(c: char, pending: Option<u32>) -> bool {
    c.is_ascii_digit() && (c != '0' || pending.is_some())
}

/// Folds one more digit into a pending count, capped (the terminal's `accumulate_count`).
fn accumulate_count(pending: Option<u32>, digit: u32) -> Option<u32> {
    Some(
        pending
            .unwrap_or(0)
            .saturating_mul(10)
            .saturating_add(digit)
            .min(MAX_PENDING_COUNT),
    )
}

impl MergePanel {
    // -- keys ------------------------------------------------------------------------------------------

    /// Keys of the A / B / Base panes that the shared keymap does not bind: the arrows and vim keys move
    /// the line cursor and the pane, Esc closes.
    pub(super) fn on_sides_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            self.pending_count = None;
            return;
        }
        // A digit starts or extends a vim count (`3j`); `0` only once a count is pending. Any other key
        // spends it.
        if !ks.modifiers.shift {
            if let Some(c) = ks.key.chars().next().filter(|_| ks.key.len() == 1) {
                if is_count_digit(c, self.pending_count) {
                    self.pending_count =
                        accumulate_count(self.pending_count, c.to_digit(10).unwrap_or(0));
                    cx.stop_propagation();
                    return;
                }
            }
        }
        let count = self.take_count();
        let shift = ks.modifiers.shift;
        match ks.key.as_str() {
            "up" | "k" if !shift => self.move_cursor_by(-1, count),
            "down" | "j" if !shift => self.move_cursor_by(1, count),
            "left" | "h" if !shift => self.run_cmd(MergeCmd::PaneLeft, window, cx),
            "right" | "l" if !shift => self.run_cmd(MergeCmd::PaneRight, window, cx),
            // The terminal UI pages the focused pane with PageUp / PageDown and goes to its ends with Home / End.
            "pagedown" => self.page_sides(count as f32),
            "pageup" => self.page_sides(-(count as f32)),
            "home" => self.list.scroll_by(zpx(-1.0e7)),
            "end" => self.list.scroll_by(zpx(1.0e7)),
            "escape" => self.run_cmd(MergeCmd::Close, window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The count typed ahead of a key, spent now (1 when none).
    pub(super) fn take_count(&mut self) -> usize {
        self.pending_count.take().map_or(1, |n| n.max(1) as usize)
    }

    /// `delta` repeated `count` times (the terminal's `move_cursor` with the vim count).
    fn move_cursor_by(&mut self, delta: isize, count: usize) {
        for _ in 0..count.max(1) {
            self.move_cursor(delta);
        }
    }

    /// The arrow keys: the line cursor moves down the focused side's conflict blocks, crossing into the next
    /// (or previous) conflict at the end of one, as the terminal UI's does.
    fn move_cursor(&mut self, delta: isize) {
        let side = self.focused_side();
        let c = self.model.current();
        let n = self.model.block(c, side).len();
        let want = self.cursor as isize + delta;
        if want < 0 {
            if c > 0 && self.model.go_to(c - 1) {
                self.cursor = self.model.block(c - 1, side).len().saturating_sub(1);
                self.reveal_current();
            } else {
                self.cursor = 0;
            }
        } else if want as usize >= n {
            if c + 1 < self.model.conflict_count() && self.model.go_to(c + 1) {
                self.cursor = 0;
                self.reveal_current();
            } else {
                self.cursor = n.saturating_sub(1);
            }
        } else {
            self.cursor = want as usize;
        }
    }

    /// PageUp / PageDown on the A / B / Base panes: a page less a line.
    fn page_sides(&mut self, direction: f32) {
        let line = zpx(20.0);
        let page = (self.list.viewport_bounds().size.height - line).max(line);
        self.list.scroll_by(page * direction);
    }

    pub(super) fn on_card_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        if ks.key == "escape" {
            cx.stop_propagation();
            self.run_cmd(MergeCmd::Close, window, cx);
            return;
        }
        // The card's own keys: only the buttons the card shows have keys.
        if let Some(chord) = crate::commands::keys::chord_of(ks) {
            if let Some(action) = gitpoulpi_app::keymap::current()
                .action_exact(gitpoulpi_app::keymap::Ctx::MergeCard, chord)
            {
                if let Some(command) = card_cmd_of(action) {
                    if self
                        .card
                        .as_ref()
                        .is_some_and(|c| c.choices.iter().any(|ch| ch.key == action))
                    {
                        cx.stop_propagation();
                        self.run_cmd(command, window, cx);
                    }
                }
            }
        }
    }

    pub(super) fn on_output_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        if ks.key == "escape" && !ks.modifiers.control && !ks.modifiers.alt {
            cx.stop_propagation();
            self.focus_pane_now(MergePane::A, window, cx);
            return;
        }
        if !self.surface.focus.is_focused(window) {
            return;
        }
        if crate::panels::editor::input::key_down(self, ev, cx) {
            cx.stop_propagation();
        }
    }

    /// Picks or drops the line under the keyboard (Space in A / B).
    pub fn toggle_cursor_line(&mut self, cx: &mut Context<Self>) {
        let (c, side, k) = (self.model.current(), self.focused_side(), self.cursor);
        if side == ConflictSide::Base {
            return;
        }
        self.pick(cx, |m| m.toggle_line(c, side, k));
    }

    /// Picks or drops the whole chunk of the side the keyboard is on (Enter in A / B).
    pub fn toggle_cursor_chunk(&mut self, cx: &mut Context<Self>) {
        let (c, side) = (self.model.current(), self.focused_side());
        if side == ConflictSide::Base {
            return;
        }
        self.pick(cx, |m| m.toggle_chunk(c, side));
    }
}
