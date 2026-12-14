//! `ui.graph_ghost_ref`: which ref a commit with no ref of its own belongs to.
//!
//! The deduction (rules, deleted branches named by merge subjects or the
//! `HEAD` reflog) is shared
//! with the desktop: `gitpoulpi_app::graph::ghost_ref`. This side carries the
//! deduced ref as the pill the Log draws.

use gitpoulpi_app::graph::ghost_ref::MergeNames;
use gitpoulpi_core::domain::{CommitNode, Oid, Ref};

use crate::log_pills::RefPill;
use crate::refs_tree::RefRowKind;

/// The deduced ref, as the pill and the tooltip need it.
pub(crate) struct GhostRef {
    pub pill: RefPill,
    /// The remote's name, for a remote branch (the tooltip spells it out).
    pub remote: Option<String>,
    /// The merge commit that records the branch, for a ghost of a deleted
    /// branch (inferred from a merge subject); `None` for a live branch.
    pub deleted_in: Option<Oid>,
}

impl GhostRef {
    /// The ghost pill's tooltip: the ref and its kind, e.g. `origin -> update
    /// (Remote Branch)`.
    pub(crate) fn tooltip(&self) -> String {
        gitpoulpi_app::graph::ghost_ref::GhostRef {
            name: self.pill.name.clone(),
            remote: match self.pill.kind {
                RefRowKind::Remote => self.remote.clone(),
                _ => None,
            },
            deleted_in: self.deleted_in,
        }
        .tooltip()
    }
}

/// For each of `nodes` (same order) the index into the returned list of the
/// ref it belongs to, or `None`. `merge_names` are the reflog's names for
/// merge commits whose subject names no branch.
pub(super) fn deduce(
    nodes: &[CommitNode],
    refs: &[Ref],
    merge_names: &MergeNames,
) -> (Vec<GhostRef>, Vec<Option<u32>>) {
    let (ghosts, owner) = gitpoulpi_app::graph::ghost_ref::deduce_with(nodes, refs, merge_names);
    let ghosts = ghosts
        .into_iter()
        .map(|g| GhostRef {
            pill: RefPill {
                name: g.name,
                kind: if g.remote.is_some() {
                    RefRowKind::Remote
                } else {
                    RefRowKind::Local
                },
                checked_out: false,
                combined_remote: false,
                tag_where: None,
                multi_remote: None,
            },
            remote: g.remote,
            deleted_in: g.deleted_in,
        })
        .collect();
    (ghosts, owner)
}

#[cfg(test)]
pub(crate) use gitpoulpi_app::graph::ghost_ref::parse_merge_branch;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;
    use gitpoulpi_core::domain::RefKind;

    fn name_of(nodes: &[CommitNode], refs: &[Ref], id: u8) -> Option<String> {
        let (ghosts, owner) = deduce(nodes, refs, &MergeNames::new());
        let i = nodes.iter().position(|n| n.id == oid(id))?;
        owner[i].map(|g| ghosts[g as usize].pill.name.clone())
    }

    /// Newest first: 1 (main tip) -> 2 -> 4 and 3 (feature tip) -> 4.
    fn forked() -> Vec<CommitNode> {
        vec![
            commit(1, &[2]),
            commit(2, &[4]),
            commit(3, &[4]),
            commit(4, &[]),
        ]
    }

    #[test]
    fn a_commit_belongs_to_the_branch_whose_chain_reaches_it() {
        let refs = vec![
            local_branch_at("main", oid(1)),
            local_branch_at("feature", oid(3)),
        ];
        let nodes = forked();
        assert_eq!(name_of(&nodes, &refs, 2).as_deref(), Some("main"));
        assert_eq!(name_of(&nodes, &refs, 3).as_deref(), Some("feature"));
    }

    #[test]
    fn a_merged_side_branch_is_reached_through_the_second_parent_only_by_its_own_tip() {
        // 1 merges 2 (first parent) and 3 (second); 3 -> 4, 2 -> 4.
        let nodes = vec![
            commit(1, &[2, 3]),
            commit(2, &[4]),
            commit(3, &[4]),
            commit(4, &[]),
        ];
        let refs = vec![
            local_branch_at("main", oid(1)),
            local_branch_at("feature", oid(3)),
        ];
        assert_eq!(name_of(&nodes, &refs, 3).as_deref(), Some("feature"));
        assert_eq!(name_of(&nodes, &refs, 2).as_deref(), Some("main"));
        // The shared fork point stays on the trunk: the newer tip takes it.
        assert_eq!(name_of(&nodes, &refs, 4).as_deref(), Some("main"));
    }

    #[test]
    fn the_newer_tip_takes_the_lane_and_the_checked_out_branch_wins_one_commit() {
        // 1 -> 2 -> 3; `new` at 1 and `old` at 2 share the tail.
        let nodes = vec![commit(1, &[2]), commit(2, &[3]), commit(3, &[])];
        let refs = vec![
            local_branch_at("old", oid(2)),
            local_branch_at("new", oid(1)),
        ];
        assert_eq!(name_of(&nodes, &refs, 3).as_deref(), Some("new"));
        // Two branches on the same commit: the checked-out one.
        let mut head = local_branch_at("zz-head", oid(1));
        head.is_head = true;
        let refs = vec![local_branch_at("aa", oid(1)), head];
        assert_eq!(name_of(&nodes, &refs, 3).as_deref(), Some("zz-head"));
    }

    #[test]
    fn local_beats_remote_even_when_farther() {
        let nodes = vec![commit(1, &[2]), commit(2, &[3]), commit(3, &[])];
        let refs = vec![
            local_branch_at("loc", oid(1)),
            remote_branch_at("origin", "rem", oid(2)),
        ];
        assert_eq!(name_of(&nodes, &refs, 3).as_deref(), Some("loc"));
        let only_remote = vec![remote_branch_at("origin", "rem", oid(1))];
        let (ghosts, owner) = deduce(&nodes, &only_remote, &MergeNames::new());
        let g = &ghosts[owner[2].unwrap() as usize];
        assert_eq!(g.pill.name, "rem");
        assert_eq!(g.remote.as_deref(), Some("origin"));
    }

    #[test]
    fn a_tag_is_never_a_ghost_and_an_unreached_commit_gets_nothing() {
        let nodes = vec![commit(1, &[2]), commit(2, &[])];
        let refs = vec![tag_at("v1.2", oid(2))];
        assert_eq!(name_of(&nodes, &refs, 2), None);
        // A tag in front of a branch does not take its commits either.
        let refs = vec![tag_at("v1", oid(1)), local_branch_at("main", oid(1))];
        assert_eq!(name_of(&nodes, &refs, 2).as_deref(), Some("main"));
        assert_eq!(name_of(&nodes, &[], 1), None);
    }

    #[test]
    fn the_tooltip_names_the_ref_and_its_kind() {
        let nodes = vec![commit(1, &[2]), commit(2, &[])];
        let cases = [
            (
                remote_branch_at("origin", "update", oid(1)),
                "origin -> update (Remote Branch)",
            ),
            (local_branch_at("update", oid(1)), "update (Local Branch)"),
        ];
        for (r, text) in cases {
            let (ghosts, owner) = deduce(&nodes, &[r], &MergeNames::new());
            assert_eq!(ghosts[owner[1].unwrap() as usize].tooltip(), text);
        }
    }

    #[test]
    fn merge_subjects_name_the_merged_branch() {
        let cases = [
            ("Merge branch 'feature'", Some("feature")),
            (
                "Merge branch 'feature/login' into main",
                Some("feature/login"),
            ),
            ("Merge branch 'x' into 'main'", Some("x")),
            ("Merge branch \"dq\" into main", Some("dq")),
            ("Merge branch 'x' of github.com:o/r into y", Some("x")),
            ("Merge pull request #42 from owner/fix-bug", Some("fix-bug")),
            ("Merge pull request #7 from o/feat/deep", Some("feat/deep")),
            ("Merge remote-tracking branch 'origin/topic'", Some("topic")),
            (
                "Merge remote-tracking branch 'origin/a/b' into main",
                Some("a/b"),
            ),
            ("Merged in topic (pull request #3)", Some("topic")),
            ("Merge tag 'v1'", None),
            ("Merge branch ''", None),
            ("Merge pull request #1", None),
            ("Merge branches 'a' and 'b'", None),
            ("Fix the merge branch 'x'", None),
        ];
        for (subject, want) in cases {
            assert_eq!(parse_merge_branch(subject).as_deref(), want, "{subject}");
        }
    }

    /// 1 merges 2 (trunk, first parent) and 4 (side); 4 -> 5 and 2 -> 3 -> 5;
    /// only `main` exists, at 1.
    fn merged_then_deleted(subject: &str) -> Vec<CommitNode> {
        let mut nodes = vec![
            commit(1, &[2, 4]),
            commit(2, &[3]),
            commit(4, &[5]),
            commit(3, &[5]),
            commit(5, &[6]),
            commit(6, &[]),
        ];
        nodes[0].summary = subject.into();
        nodes
    }

    #[test]
    fn a_deleted_branch_is_inferred_from_the_merge_that_recorded_it() {
        let nodes = merged_then_deleted("Merge branch 'feature'");
        let refs = vec![local_branch_at("main", oid(1))];
        let (ghosts, owner) = deduce(&nodes, &refs, &MergeNames::new());
        // The side commit (4) is feature's, with the merge it was merged in.
        let g = &ghosts[owner[2].unwrap() as usize];
        assert_eq!(g.pill.name, "feature");
        assert_eq!(g.deleted_in, Some(oid(1)));
        assert!(g
            .tooltip()
            .starts_with("Branch feature (deleted), via merge "));
        // The trunk, the merge base and the merge itself stay on main.
        for id in [1, 2, 3, 5, 6] {
            assert_eq!(name_of(&nodes, &refs, id).as_deref(), Some("main"), "{id}");
        }
    }

    #[test]
    fn a_fast_forward_or_an_unnamed_merge_infers_nothing() {
        // Fast-forward: no merge commit at all.
        let nodes = vec![commit(1, &[2]), commit(2, &[3]), commit(3, &[])];
        assert_eq!(name_of(&nodes, &[], 2), None);
        // A merge whose subject names no branch.
        let nodes = merged_then_deleted("Combine the work");
        assert_eq!(name_of(&nodes, &[], 4), None);
        // A branch that still exists is not replaced by an inferred one.
        let nodes = merged_then_deleted("Merge branch 'feature'");
        let refs = vec![
            local_branch_at("main", oid(1)),
            local_branch_at("feature", oid(4)),
        ];
        let (ghosts, owner) = deduce(&nodes, &refs, &MergeNames::new());
        assert_eq!(ghosts[owner[2].unwrap() as usize].deleted_in, None);
    }

    fn tag_at(name: &str, target: Oid) -> Ref {
        Ref {
            kind: RefKind::Tag { name: name.into() },
            ..local_branch_at("x", target)
        }
    }
}
