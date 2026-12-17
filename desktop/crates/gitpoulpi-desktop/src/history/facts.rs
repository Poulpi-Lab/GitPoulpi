//! What a history edit asks of the loaded commits before it opens. The questions and the seeds are the
//! shared ones (`gitpoulpi_app::reword`, `gitpoulpi_link::rebase_seed`); what is kept here is the off-branch
//! question of the reword popup, which the shared `reword_seed` flattens into a refusal line.

use gitpoulpi_app::reword::{amend_seed, on_current_branch, other_branches_holding, AmendSeed};
use gitpoulpi_core::domain::{CommitGraph, Oid, Ref};
use gitpoulpi_core::Result;

/// Seven hex digits, what the Log shows of an id.
pub fn short(oid: Oid) -> String {
    oid.to_hex()[..7].to_string()
}

/// Why the reword or amend of `commit` cannot open at all.
pub enum Block {
    /// The refusal text (the commit is not loaded).
    Say(String),
    /// Not on the checked-out branch: the question that offers a checkout of a branch that holds it, a
    /// history rewrite, or a new branch (`edit_off_branch` of the terminal UI).
    OffBranch { branches: Vec<String> },
}

/// What the reword popup opens with: the shared amend seed (message, pushed upstream, author).
pub fn reword_seed(
    graph: &Result<CommitGraph>,
    refs: &Result<Vec<Ref>>,
    commit: Oid,
) -> std::result::Result<AmendSeed, Block> {
    if let Ok(g) = graph {
        let plain = refs.as_deref().unwrap_or(&[]);
        if g.nodes.iter().any(|n| n.id == commit)
            && on_current_branch(g, plain, commit) == Some(false)
        {
            return Err(Block::OffBranch {
                branches: other_branches_holding(g, plain, commit),
            });
        }
    }
    amend_seed(graph, refs, commit).map_err(Block::Say)
}
