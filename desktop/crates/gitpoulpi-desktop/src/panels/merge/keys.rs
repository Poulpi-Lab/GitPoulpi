//! Keys of the merge view that the shared keymap does not bind: the A / B / Base panes' arrows and Esc, a
//! card's keys, the Output's Esc and editing keys.

use gitpoulpi_app::palette::vocab::merge_view::{MergeCmd, MergePane};
use gitpoulpi_core::domain::ConflictSide;
use gpui_kit::{Context, KeyDownEvent, Window};

use super::cards::card_cmd_of;
use super::MergePanel;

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
            return;
        }
        let shift = ks.modifiers.shift;
        let len = {
            let c = self.model.current();
            self.model.block(c, self.focused_side()).len()
        };
        match ks.key.as_str() {
            "up" | "k" if !shift => self.cursor = self.cursor.saturating_sub(1),
            "down" | "j" if !shift => self.cursor = (self.cursor + 1).min(len.saturating_sub(1)),
            "left" | "h" if !shift => self.run_cmd(MergeCmd::PaneLeft, window, cx),
            "right" | "l" if !shift => self.run_cmd(MergeCmd::PaneRight, window, cx),
            "escape" => self.run_cmd(MergeCmd::Close, window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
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
