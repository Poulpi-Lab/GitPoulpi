//! An agent's `ui propose resolution`: the editor opens on the conflicted file with the agent's picks (or the
//! whole file) in the Output. Nothing is written or staged: the user's own Save & Mark Resolved is the only
//! confirm (`save.rs` tells the proposal's [`Mark`] what the Output read then).

use gitpoulpi_app::merge_view::model::MergeModel;
use gitpoulpi_core::domain::ConflictPicks;
use gpui_kit::Context;

use super::MergePanel;
use crate::agent_view::proposal::Mark;

impl MergePanel {
    /// Puts the agent's picks (one per conflict, in file order) into the Output as one undo step. `false` when
    /// the file is not one the picks fit (a card, edited outside, another number of conflicts).
    pub fn agent_propose_picks(
        &mut self,
        picks: &[ConflictPicks],
        mark: Mark,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.card.is_some()
            || self.model.is_outside()
            || picks.len() != self.model.conflict_count()
        {
            return false;
        }
        self.model.set_picks(picks);
        self.output_changed();
        self.reveal_current();
        self.marked(mark, cx);
        true
    }

    /// Fills the Output with the whole file the agent proposes (picks are off until the user starts over).
    pub fn agent_propose_content(
        &mut self,
        text: &str,
        mark: Mark,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.card.is_some() {
            return false;
        }
        let eol = self.merge.eol;
        self.model = MergeModel::from_disk(self.merge.as_ref().clone(), text).with_eol(eol);
        self.output_changed();
        self.marked(mark, cx);
        true
    }

    fn marked(&mut self, mark: Mark, cx: &mut Context<Self>) {
        mark.set_proposed(&self.model.output_text());
        self.proposal = Some(mark);
        cx.notify();
    }

    /// The agent that proposed what the Output holds, while the proposal is open.
    pub fn proposed_by(&self) -> Option<String> {
        self.proposal.as_ref().map(Mark::client)
    }
}
