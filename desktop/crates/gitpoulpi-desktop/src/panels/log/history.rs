//! What the history edits (reword, amend, rebase, split, rewrite) read from the Log: the commits it has
//! loaded and its refs, as plain data. The questions they ask (is the commit on the checked-out branch,
//! has it been pushed) are answered by `gitpoulpi_app::reword` over exactly this.

use gitpoulpi_core::domain::{CommitGraph, Ref};

use super::LogPanel;

impl LogPanel {
    /// The commits the Log holds (every page loaded so far, also what a solo hides) and the refs.
    pub fn history_facts(&self) -> (CommitGraph, Vec<Ref>) {
        (
            CommitGraph {
                nodes: self.data.held.as_ref().clone(),
            },
            self.data.refs.as_ref().clone(),
        )
    }
}
