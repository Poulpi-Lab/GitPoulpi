//! What the interactive-rebase popup opens on, built from the commit graph the
//! Log has loaded (no daemon round trip).
//!
//! [`rebase_seed`] is "Interactively rebase from here" on a commit,
//! [`rebase_seed_onto`] a branch dropped on another. Both refuse with the line
//! to show when the loaded page cannot model the range. A frontend turns the
//! [`RebaseSeed`] into its own form (it holds the rows through
//! [`crate::rebase_plan::RebasePlan::new`]).

use std::collections::{HashMap, HashSet};

use gitpoulpi_core::domain::{CommitGraph, CommitNode, Oid, Ref, RefKind};
use gitpoulpi_i18n::msg::{menu_drop, menu_log as msg};

use crate::rebase_plan::RebaseRow;

const SHORT_SHA_LEN: usize = 7;

/// The plain data of a new rebase popup.
#[derive(Debug, Clone, PartialEq)]
pub struct RebaseSeed {
    /// What the header names: the branch being rebased.
    pub title: String,
    /// The base the rows are replayed after (the daemon's `upstream`).
    pub upstream: Option<Oid>,
    /// The commit to replay onto, when it is not the base itself.
    pub onto: Option<Oid>,
    /// The rows, newest first, all `Pick`.
    pub rows: Vec<RebaseRow>,
    /// A branch to check out before starting, `None` when it is checked out.
    pub checkout: Option<String>,
    /// What the header says the rows are replayed onto, when it is a short
    /// SHA or branch name.
    pub onto_label: Option<String>,
}

/// The seed of the interactive rebase of the range just after `commit` up to
/// HEAD, from the loaded graph.
///
/// Walks HEAD's *first-parent* chain only (the same line an interactive
/// rebase is limited to: it refuses any merge in the range), refusing with a
/// reason the moment that walk hits a merge commit before reaching `commit`,
/// runs off the edge of the loaded page, or reaches the root without ever
/// finding `commit` (not an ancestor of HEAD). Also refuses on a detached
/// HEAD: there is no branch to rebase.
pub fn rebase_seed(
    log_result: &gitpoulpi_core::Result<CommitGraph>,
    refs: &gitpoulpi_core::Result<Vec<Ref>>,
    commit: Oid,
) -> Result<RebaseSeed, String> {
    let short = &commit.to_hex()[..SHORT_SHA_LEN];
    let refs = refs.as_deref().unwrap_or(&[]);
    let Ok(graph) = log_result.as_ref() else {
        return Err(msg::not_loaded(short));
    };
    let head_branch = refs
        .iter()
        .find(|r| r.is_head && matches!(r.kind, RefKind::LocalBranch { .. }));
    let Some(head_branch) = head_branch else {
        return Err(msg::REBASE_DETACHED.get().into());
    };
    let branch_name = match &head_branch.kind {
        RefKind::LocalBranch { name } => name.clone(),
        _ => unreachable!("filtered to LocalBranch above"),
    };

    let by_id: HashMap<Oid, &CommitNode> = graph.nodes.iter().map(|n| (n.id, n)).collect();

    let mut chain: Vec<&CommitNode> = Vec::new();
    let mut cur = head_branch.target;
    loop {
        let Some(node) = by_id.get(&cur) else {
            return Err(msg::HISTORY_SCROLLED_HEAD.get().into());
        };
        if node.parents.len() > 1 {
            return Err(msg::MERGE_IN_WAY.get().into());
        }
        let found = node.id == commit;
        chain.push(node);
        if found {
            break;
        }
        match node.parents.first() {
            Some(parent) => cur = *parent,
            None => {
                return Err(msg::not_ancestor(short));
            }
        }
    }

    // The clicked commit is the base the rows are replayed onto, so it is the
    // upstream itself (its parent would make the backend's range one commit
    // longer than the plan and refuse every Start).
    let rows: Vec<RebaseRow> = chain[..chain.len() - 1]
        .iter()
        .map(|n| RebaseRow::pick(n.id, &n.summary, &n.message))
        .collect();
    Ok(RebaseSeed {
        title: branch_name,
        upstream: Some(commit),
        onto: None,
        rows,
        checkout: None,
        onto_label: Some(short.to_string()),
    })
}

/// The seed of the interactive rebase of `source`'s commits that `target`
/// lacks, replayed onto `target` (`git rebase -i --onto target <merge-base>`).
///
/// Refuses what the popup cannot model: a merge commit in the range
/// (interactive rebase would flatten it) or history that has scrolled out of
/// the loaded page. `checkout` is the branch to check out before starting (the
/// popup rebases the checked-out branch), `None` when `source` already is.
pub fn rebase_seed_onto(
    graph: &CommitGraph,
    source: &str,
    source_tip: Oid,
    target_tip: Oid,
    checkout: Option<String>,
) -> Result<RebaseSeed, String> {
    let by_id: HashMap<Oid, &CommitNode> = graph.nodes.iter().map(|n| (n.id, n)).collect();
    // Everything `target` already contains.
    let mut known = HashSet::new();
    let mut stack = vec![target_tip];
    while let Some(id) = stack.pop() {
        if !known.insert(id) {
            continue;
        }
        if let Some(node) = by_id.get(&id) {
            stack.extend(node.parents.iter().copied());
        }
    }
    let mut rows = Vec::new();
    let mut cur = source_tip;
    let base = loop {
        if known.contains(&cur) {
            break cur;
        }
        let Some(node) = by_id.get(&cur) else {
            return Err(menu_drop::HISTORY_SCROLLED.get().into());
        };
        if node.parents.len() > 1 {
            return Err(msg::MERGE_IN_WAY.get().into());
        }
        rows.push(RebaseRow::pick(node.id, &node.summary, &node.message));
        match node.parents.first() {
            Some(parent) => cur = *parent,
            None => return Err(menu_drop::shares_no_history(source)),
        }
    };
    if rows.is_empty() {
        return Err(menu_drop::nothing_to_replay(source));
    }
    Ok(RebaseSeed {
        title: source.to_string(),
        upstream: Some(base),
        onto: (target_tip != base).then_some(target_tip),
        rows,
        checkout,
        onto_label: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::RefVisibility;

    fn oid(n: u8) -> Oid {
        Oid([n; 20])
    }

    fn commit(id: u8, parents: &[u8]) -> CommitNode {
        CommitNode {
            id: oid(id),
            parents: parents.iter().map(|&p| oid(p)).collect(),
            summary: format!("commit {id}"),
            message: format!("commit {id}\n\nbody {id}"),
            author_name: "a".into(),
            author_email: "a@example.com".into(),
            timestamp: 0,
            refs: Vec::new(),
        }
    }

    fn branch(name: &str, target: u8, is_head: bool) -> Ref {
        Ref {
            kind: RefKind::LocalBranch { name: name.into() },
            target: oid(target),
            visibility: RefVisibility::Shown,
            is_head,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn graph(nodes: Vec<CommitNode>) -> gitpoulpi_core::Result<CommitGraph> {
        Ok(CommitGraph { nodes })
    }

    /// The upstream is the clicked commit itself (its parent would make the
    /// daemon's range one commit longer than the plan); rows are newest
    /// first and exclude it.
    #[test]
    fn rebase_from_a_commit_uses_it_as_the_base_and_lists_what_follows() {
        let g = graph(vec![
            commit(4, &[3]),
            commit(3, &[2]),
            commit(2, &[1]),
            commit(1, &[]),
        ]);
        let refs = Ok(vec![branch("main", 4, true)]);
        let seed = rebase_seed(&g, &refs, oid(2)).unwrap();
        assert_eq!(seed.title, "main");
        assert_eq!(seed.upstream, Some(oid(2)));
        let rows: Vec<Oid> = seed.rows.iter().map(|r| r.commit).collect();
        assert_eq!(rows, vec![oid(4), oid(3)]);
        assert_eq!(seed.rows[0].message, "commit 4\n\nbody 4");
        assert_eq!(seed.onto_label.as_deref(), Some("0202020"));
    }

    #[test]
    fn rebase_from_a_commit_says_why_it_cannot() {
        let refs = Ok(vec![branch("main", 4, true)]);
        // A merge between HEAD and the commit.
        let merge = graph(vec![
            commit(4, &[3, 9]),
            commit(3, &[2]),
            commit(2, &[1]),
            commit(1, &[]),
            commit(9, &[1]),
        ]);
        assert!(rebase_seed(&merge, &refs, oid(2)).is_err());
        // Not an ancestor of HEAD.
        let divergent = graph(vec![commit(4, &[1]), commit(9, &[1]), commit(1, &[])]);
        assert!(rebase_seed(&divergent, &refs, oid(9)).is_err());
        // Detached HEAD, history that scrolled away, a failed log.
        let linear = graph(vec![commit(4, &[3]), commit(3, &[2])]);
        let detached = Ok(vec![branch("main", 4, false)]);
        assert!(rebase_seed(&linear, &detached, oid(3)).is_err());
        assert!(rebase_seed(&linear, &refs, oid(1)).is_err());
        let failed: gitpoulpi_core::Result<CommitGraph> =
            Err(gitpoulpi_core::Error::Unsupported { operation: "log" });
        assert!(rebase_seed(&failed, &refs, oid(3)).is_err());
    }

    /// 1 <- 2 <- 3 (feature) and 1 <- 4 (target): replay 2 and 3 onto 4.
    #[test]
    fn rebase_onto_replays_what_the_target_lacks() {
        let g = CommitGraph {
            nodes: vec![
                commit(4, &[1]),
                commit(3, &[2]),
                commit(2, &[1]),
                commit(1, &[]),
            ],
        };
        let seed = rebase_seed_onto(&g, "feature", oid(3), oid(4), Some("feature".into())).unwrap();
        assert_eq!(seed.upstream, Some(oid(1)));
        assert_eq!(seed.onto, Some(oid(4)));
        assert_eq!(seed.checkout.as_deref(), Some("feature"));
        let rows: Vec<Oid> = seed.rows.iter().map(|r| r.commit).collect();
        assert_eq!(rows, vec![oid(3), oid(2)]);
        // Nothing to replay when the target already holds the source.
        assert!(rebase_seed_onto(&g, "feature", oid(2), oid(3), None).is_err());
        // The target is the merge base: no separate --onto.
        let seed = rebase_seed_onto(&g, "feature", oid(3), oid(1), None).unwrap();
        assert_eq!(seed.onto, None);
    }
}
