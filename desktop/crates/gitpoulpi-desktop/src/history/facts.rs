//! What a history edit asks of the loaded commits before it opens: whether a commit is still loaded, on
//! the checked-out branch, a merge, and which commits an interactive rebase from it would replay.
//!
//! The terminal UI does the same walks in `log_menu` (`reword_form_for`, `split_precheck`,
//! `rebase_form_for`); the questions themselves are `gitpoulpi_app::reword`'s. What is restated here is
//! only the first-parent walk that turns a commit into the plan's rows (an extraction request for `main`).

use gitpoulpi_app::reword::{on_current_branch, other_branches_holding, pushed_upstream};
use gitpoulpi_core::domain::{CommitGraph, CommitNode, Oid, Ref, RefKind};
use gitpoulpi_i18n::msg::menu_log as m;
use gitpoulpi_link::rebase_plan::RebaseRow;

/// Seven hex digits, what the Log shows of an id.
pub fn short(oid: Oid) -> String {
    oid.to_hex()[..7].to_string()
}

pub fn loaded(graph: &CommitGraph, commit: Oid) -> Option<&CommitNode> {
    graph.nodes.iter().find(|n| n.id == commit)
}

/// Why the reword or amend of `commit` cannot open at all.
pub enum Block {
    /// The refusal text (the commit is not loaded).
    Say(String),
    /// Not on the checked-out branch: the question that offers a checkout of a branch that holds it, a
    /// history rewrite, or a new branch (`edit_off_branch` of the terminal UI).
    OffBranch { branches: Vec<String> },
}

/// What the reword popup opens with.
pub struct RewordSeed {
    pub commit: Oid,
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub timestamp: i64,
    /// The upstream the commit is already on: rewriting it means a force push.
    pub pushed_to: Option<String>,
}

pub fn reword_seed(graph: &CommitGraph, refs: &[Ref], commit: Oid) -> Result<RewordSeed, Block> {
    let Some(node) = loaded(graph, commit) else {
        return Err(Block::Say(m::not_loaded(short(commit))));
    };
    if on_current_branch(graph, refs, commit) == Some(false) {
        return Err(Block::OffBranch {
            branches: other_branches_holding(graph, refs, commit),
        });
    }
    Ok(RewordSeed {
        commit,
        message: node.message.clone(),
        author_name: node.author_name.clone(),
        author_email: node.author_email.clone(),
        timestamp: node.timestamp,
        pushed_to: pushed_upstream(graph, refs, commit),
    })
}

/// Whether the split editor can open on `commit`, or why not.
pub fn split_precheck(graph: &CommitGraph, refs: &[Ref], commit: Oid) -> Result<(), String> {
    let Some(node) = loaded(graph, commit) else {
        return Err(m::not_loaded(short(commit)));
    };
    if node.parents.len() > 1 {
        return Err(gitpoulpi_i18n::msg::split_ui::REFUSE_MERGE_COMMIT
            .get()
            .to_string());
    }
    if on_current_branch(graph, refs, commit) == Some(false) {
        return Err(m::split_not_on_current_branch(short(commit)));
    }
    Ok(())
}

/// The commits after `commit` up to HEAD, as the rows of an interactive rebase (newest first).
pub struct RebaseSeed {
    pub branch: String,
    /// The commit the range starts after: the one asked for.
    pub upstream: Oid,
    pub rows: Vec<RebaseRow>,
    /// What the plan replays onto, when that is not `upstream` (a branch dropped on another).
    pub onto: Option<Oid>,
    /// A branch to check out first (a branch dropped on another that is not the checked-out one).
    pub checkout: Option<String>,
    /// What the header names after "onto".
    pub onto_label: Option<String>,
}

/// Walks HEAD's first-parent chain down to `commit`. Refuses with the reason when HEAD is detached, a merge
/// is in the way, the walk leaves the loaded page, or `commit` is not an ancestor of HEAD.
pub fn rebase_seed(graph: &CommitGraph, refs: &[Ref], commit: Oid) -> Result<RebaseSeed, String> {
    let short_id = short(commit);
    let head = refs
        .iter()
        .find(|r| r.is_head && matches!(r.kind, RefKind::LocalBranch { .. }));
    let Some(head) = head else {
        return Err(m::REBASE_DETACHED.get().into());
    };
    let RefKind::LocalBranch { name } = &head.kind else {
        return Err(m::REBASE_DETACHED.get().into());
    };
    let mut chain: Vec<&CommitNode> = Vec::new();
    let mut at = head.target;
    loop {
        let Some(node) = loaded(graph, at) else {
            return Err(m::HISTORY_SCROLLED_HEAD.get().into());
        };
        if node.parents.len() > 1 {
            return Err(m::MERGE_IN_WAY.get().into());
        }
        let found = node.id == commit;
        chain.push(node);
        if found {
            break;
        }
        match node.parents.first() {
            Some(parent) => at = *parent,
            None => return Err(m::not_ancestor(short_id)),
        }
    }
    let rows = chain[..chain.len() - 1]
        .iter()
        .map(|n| RebaseRow::pick(n.id, &n.summary, &n.message))
        .collect();
    Ok(RebaseSeed {
        branch: name.clone(),
        upstream: commit,
        rows,
        onto: None,
        checkout: None,
        onto_label: Some(short_id_of(commit)),
    })
}

fn short_id_of(oid: Oid) -> String {
    short(oid)
}

/// The plan for `source`'s commits that `target` lacks, replayed onto `target` (`git rebase -i --onto
/// target <merge-base>`), built from the loaded graph: the drop of a branch on another. Refuses what the
/// popup cannot model: a merge commit in the range, history that has scrolled out of the loaded page, a
/// branch with nothing to replay. `checkout` is the branch to check out first, `None` when `source` already
/// is the checked-out one.
pub fn rebase_seed_onto(
    graph: &CommitGraph,
    drop: &gitpoulpi_link::ref_drop::RebaseDrop,
) -> Result<RebaseSeed, String> {
    use gitpoulpi_i18n::msg::menu_drop as d;
    let mut known = std::collections::HashSet::new();
    let mut stack = vec![drop.target_tip];
    while let Some(id) = stack.pop() {
        if !known.insert(id) {
            continue;
        }
        if let Some(node) = loaded(graph, id) {
            stack.extend(node.parents.iter().copied());
        }
    }
    let mut rows = Vec::new();
    let mut at = drop.source_tip;
    let base = loop {
        if known.contains(&at) {
            break at;
        }
        let Some(node) = loaded(graph, at) else {
            return Err(d::HISTORY_SCROLLED.get().into());
        };
        if node.parents.len() > 1 {
            return Err(m::MERGE_IN_WAY.get().into());
        }
        rows.push(RebaseRow::pick(node.id, &node.summary, &node.message));
        match node.parents.first() {
            Some(parent) => at = *parent,
            None => return Err(d::shares_no_history(&drop.source)),
        }
    };
    if rows.is_empty() {
        return Err(d::nothing_to_replay(&drop.source));
    }
    Ok(RebaseSeed {
        branch: drop.source.clone(),
        upstream: base,
        rows,
        onto: (drop.target_tip != base).then_some(drop.target_tip),
        checkout: drop.checkout.clone(),
        onto_label: Some(drop.target.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::RefVisibility;

    fn oid(n: u8) -> Oid {
        Oid([n; 20])
    }

    fn node(id: u8, parents: &[u8]) -> CommitNode {
        CommitNode {
            id: oid(id),
            parents: parents.iter().map(|p| oid(*p)).collect(),
            summary: format!("c{id}"),
            message: format!("c{id}\n\nbody"),
            author_name: "A".into(),
            author_email: "a@example.com".into(),
            timestamp: 0,
            refs: Vec::new(),
        }
    }

    fn head(target: u8) -> Ref {
        Ref {
            kind: RefKind::LocalBranch {
                name: "main".into(),
            },
            target: oid(target),
            visibility: RefVisibility::Shown,
            is_head: true,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    #[test]
    fn the_plan_has_the_commits_after_the_chosen_one_newest_first() {
        let graph = CommitGraph {
            nodes: vec![node(4, &[3]), node(3, &[2]), node(2, &[1]), node(1, &[])],
        };
        let seed = rebase_seed(&graph, &[head(4)], oid(2)).unwrap();
        let ids: Vec<Oid> = seed.rows.iter().map(|r| r.commit).collect();
        assert_eq!(ids, [oid(4), oid(3)]);
        assert_eq!(seed.upstream, oid(2));
        assert_eq!(seed.branch, "main");
    }

    #[test]
    fn a_merge_in_the_way_or_a_detached_head_refuses() {
        let graph = CommitGraph {
            nodes: vec![node(4, &[3, 9]), node(3, &[2]), node(2, &[])],
        };
        assert_eq!(
            rebase_seed(&graph, &[head(4)], oid(2)).err().unwrap(),
            m::MERGE_IN_WAY.get()
        );
        assert_eq!(
            rebase_seed(&graph, &[], oid(2)).err().unwrap(),
            m::REBASE_DETACHED.get()
        );
        assert!(split_precheck(&graph, &[head(4)], oid(4)).is_err());
    }
}
