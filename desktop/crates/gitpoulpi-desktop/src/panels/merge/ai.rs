//! The merge view's side of "Suggest a resolution (AI)": what the AI is asked about (the current
//! conflict with the lines around it) and putting its answer into the Output as one undo step.

use gitpoulpi_ai::prompts::ConflictContext;
use gpui_kit::Context;

use super::MergePanel;

impl MergePanel {
    /// The conflict the AI is asked about: `(0-based index, its context)`; `None` when the current
    /// conflict has no text to send (a card, an outside edit, no conflict left).
    pub fn ai_context(&self) -> Option<(usize, ConflictContext)> {
        if self.card.is_some() || self.model.is_outside() || self.model.conflict_count() == 0 {
            return None;
        }
        let at = self.model.current();
        ConflictContext::from_document(self.model.merge(), at).map(|c| (at, c))
    }

    /// Puts the AI's resolution into conflict `c`'s region (one undo step of the Output; the region reads
    /// as edited) and brings it into view. `false` when the region is gone or nothing changes.
    pub fn put_suggestion(&mut self, c: usize, lines: &[String], cx: &mut Context<Self>) -> bool {
        if self.card.is_some() || !self.model.set_region_lines(c, lines) {
            return false;
        }
        self.model.go_to(c);
        self.output_changed();
        self.surface.follow = false;
        if let Some((first, _)) = self.model.region_lines(c) {
            self.surface.top = first.saturating_sub(1);
        }
        cx.notify();
        true
    }

    /// Shows `text` as the view's one-line note.
    pub fn set_ai_note(&mut self, text: String, cx: &mut Context<Self>) {
        self.note = Some(text);
        cx.notify();
    }
}
