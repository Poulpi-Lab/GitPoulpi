//! `ui.graph_ghost_ref`: which ref a commit with no ref of its own belongs to.
//!
//! The ghost pill shown on the hovered row names the ref whose first-parent
//! chain reaches the commit - the branch whose lane the commit sits on. It is
//! deduced once per layout build from the commits and refs already loaded, so
//! hovering costs a lookup and never a git call.
//!
//! Rules: a local branch beats a remote branch; tags are never ghosts (they
//! are drawn where they are). Within a kind the tip that is newer in the log
//! takes the lane (the checked-out branch first on one commit, then the
//! smaller name), so a fork point shared with a merged side branch stays on
//! the trunk it is drawn on.
//!
//! A commit no live branch reaches may still get a *deleted* ghost: the name
//! a standard merge commit subject gives the branch it merged
//! ([`parse_merge_branch`]). For each merge, newest first, the commits on its
//! second-parent side (first-parent chain from the second parent down to the
//! merge base of the two first-parent chains) that are still unclaimed take
//! that name. Squash merges, rebases and fast-forwards leave no such subject,
//! so those commits get nothing. Pure over the loaded nodes, O(commits).

use std::collections::HashMap;

use gitpoulpi_core::domain::{CommitNode, Oid, Ref, RefKind};

/// The deduced ref: its name, the remote for a remote branch, and for a
/// ghost of a deleted branch the merge commit that records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostRef {
    /// The branch name (without the remote).
    pub name: String,
    /// The remote's name, for a remote branch (the tooltip spells it out).
    pub remote: Option<String>,
    /// The merge commit that records the branch, for a ghost of a deleted
    /// branch (inferred from a merge subject); `None` for a live branch.
    pub deleted_in: Option<Oid>,
}

impl GhostRef {
    /// The ghost pill's tooltip: the ref and its kind, e.g. `origin -> update
    /// (Remote Branch)`.
    pub fn tooltip(&self) -> String {
        use gitpoulpi_i18n::msg::tooltip as t;
        if let Some(merge) = &self.deleted_in {
            let hex = merge.to_hex();
            return t::ghost_deleted(&self.name, &hex[..hex.len().min(7)]);
        }
        match &self.remote {
            Some(remote) => t::ghost_remote(remote, &self.name),
            None => t::ghost_local(&self.name),
        }
    }
}

/// One tip to walk from: its class (0 local, 1 remote), the sort
/// rank within the class, the node it points at and its `GhostRef`.
struct Tip {
    class: u8,
    rank: (usize, bool, String),
    node: usize,
    ghost: usize,
}

/// For each of `nodes` (same order) the index into the returned list of the
/// ref it belongs to, or `None`.
pub fn deduce(nodes: &[CommitNode], refs: &[Ref]) -> (Vec<GhostRef>, Vec<Option<u32>>) {
    let index: HashMap<Oid, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    let mut ghosts: Vec<GhostRef> = Vec::new();
    let mut tips: Vec<Tip> = Vec::new();
    for r in refs {
        let Some(&node) = index.get(&r.target) else {
            continue;
        };
        let (class, name, remote) = match &r.kind {
            RefKind::LocalBranch { name } => (0, name.clone(), None),
            RefKind::RemoteBranch { remote, name } => (1, name.clone(), Some(remote.clone())),
            RefKind::Tag { .. } => continue,
        };
        tips.push(Tip {
            class,
            // Newer tip first; on one commit the checked-out branch, then by name.
            rank: (node, !r.is_head, name.clone()),
            node,
            ghost: ghosts.len(),
        });
        ghosts.push(GhostRef {
            name,
            remote,
            deleted_in: None,
        });
    }
    tips.sort_by(|a, b| (a.class, &a.rank).cmp(&(b.class, &b.rank)));

    // Newest tip first within a class: it takes the lane, and a commit already
    // claimed (by this class or a stronger one) ends the walk, its tail being
    // claimed too.
    let mut owner: Vec<Option<u32>> = vec![None; nodes.len()];
    for tip in &tips {
        let mut at = Some(tip.node);
        while let Some(node) = at.filter(|&n| owner[n].is_none()) {
            owner[node] = Some(tip.ghost as u32);
            at = nodes[node]
                .parents
                .first()
                .and_then(|p| index.get(p).copied());
        }
    }
    infer_deleted(nodes, &index, &mut ghosts, &mut owner);
    (ghosts, owner)
}

/// The branch name a standard merge commit subject records for the branch it
/// merged, or `None`. Understood: `Merge branch 'x'` (with `into y`, `into
/// 'y'`, `of host:path`), `Merge remote-tracking branch 'origin/x'`, `Merge
/// pull request #N from owner/x`, and `Merged in x (pull request #N)`.
pub fn parse_merge_branch(subject: &str) -> Option<String> {
    // The subjects git and the hosts write; not UI text.
    const BRANCH: &str = "Merge branch "; // i18n-english
    const REMOTE_TRACKING: &str = "Merge remote-tracking branch "; // i18n-english
    const PULL_REQUEST: &str = "Merge pull request #"; // i18n-english
    const FROM: &str = " from "; // i18n-english
    const MERGED_IN: &str = "Merged in "; // i18n-english
    const PR_SUFFIX: &str = " (pull request"; // i18n-english
    let subject = subject.trim();
    let name = if let Some(rest) = subject.strip_prefix(BRANCH) {
        quoted(rest)?
    } else if let Some(rest) = subject.strip_prefix(REMOTE_TRACKING) {
        quoted(rest)?.split_once('/')?.1.to_string()
    } else if let Some(rest) = subject.strip_prefix(PULL_REQUEST) {
        let from = rest.split_once(FROM)?.1;
        from.split_whitespace()
            .next()?
            .split_once('/')?
            .1
            .to_string()
    } else {
        let rest = subject.strip_prefix(MERGED_IN)?;
        rest.split(PR_SUFFIX).next()?.trim().to_string()
    };
    (!name.is_empty() && !name.contains(char::is_whitespace)).then_some(name)
}

/// The text of the leading quoted word of `s` (`'x' into y` -> `x`).
fn quoted(s: &str) -> Option<String> {
    let quote = s.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let inner = &s[1..];
    Some(inner[..inner.find(quote)?].to_string())
}

/// Longest first-parent walk per merge, so a pathological log stays cheap.
const MAX_SIDE_WALK: usize = 5000;

/// Gives the unclaimed commits of each merge's second-parent side the branch
/// name the merge subject records. `nodes` are newest first, so a parent's
/// index is always larger than its child's: the two first-parent chains are
/// walked newest-first until they meet at the merge base; the side chain's
/// commits before that are the branch's. A commit a live branch (or an
/// earlier merge) already claimed ends the walk; chains that never meet claim
/// nothing.
fn infer_deleted(
    nodes: &[CommitNode],
    index: &HashMap<Oid, usize>,
    ghosts: &mut Vec<GhostRef>,
    owner: &mut [Option<u32>],
) {
    let first_parent = |n: usize| nodes[n].parents.first().and_then(|p| index.get(p).copied());
    for (m, merge) in nodes.iter().enumerate() {
        if merge.parents.len() < 2 {
            continue;
        }
        let Some(name) = parse_merge_branch(&merge.summary) else {
            continue;
        };
        let (Some(&side), Some(&trunk)) =
            (index.get(&merge.parents[1]), index.get(&merge.parents[0]))
        else {
            continue;
        };
        let (mut a, mut b) = (Some(trunk), Some(side));
        let mut claimed: Vec<usize> = Vec::new();
        let mut met = false;
        for _ in 0..MAX_SIDE_WALK * 2 {
            match (a, b) {
                (Some(x), Some(y)) if x == y => {
                    met = true;
                    break;
                }
                (Some(x), Some(y)) if x < y => a = first_parent(x),
                (Some(_), Some(y)) => {
                    if owner[y].is_some() {
                        break;
                    }
                    claimed.push(y);
                    b = first_parent(y);
                }
                _ => break,
            }
        }
        if !met || claimed.is_empty() {
            continue;
        }
        let ghost = ghosts.len() as u32;
        ghosts.push(GhostRef {
            name,
            remote: None,
            deleted_in: Some(nodes[m].id),
        });
        for n in claimed {
            owner[n] = Some(ghost);
        }
    }
}

/// Whether a commit row shows its ghost pill, the rule both frontends draw by: the setting
/// (`ui.graph_ghost_ref`) is on, the pointer is on the row (or a reveal is flashing it, which reads as
/// hovered), no inline ref name box is open anywhere in the Log, and the commit carries no pill of its
/// own. The selection alone never shows it.
pub fn ghost_shows(
    setting: bool,
    row_hovered: bool,
    inline_name_open: bool,
    has_pills: bool,
) -> bool {
    setting && row_hovered && !inline_name_open && !has_pills
}

/// The ghost pill's fill, from the lane's pill colour (`pill`, itself the lane blended 45 / 55 toward the
/// background) faded a second time toward the background `bg`: 35 parts pill, 65 parts background.
/// Opaque, so the row's hover or selection under it does not change it.
pub fn ghost_fill(pill: (u8, u8, u8), bg: (u8, u8, u8)) -> (u8, u8, u8) {
    let fade = |c: u8, t: u8| ((u16::from(c) * 35 + u16::from(t) * 65) / 100) as u8;
    (fade(pill.0, bg.0), fade(pill.1, bg.1), fade(pill.2, bg.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::RefVisibility;

    #[test]
    fn the_ghost_shows_only_on_a_hovered_ref_less_row_with_no_inline_box_and_the_setting_on() {
        assert!(ghost_shows(true, true, false, false));
        assert!(!ghost_shows(false, true, false, false), "setting off");
        assert!(!ghost_shows(true, false, false, false), "not hovered");
        assert!(
            !ghost_shows(true, true, true, false),
            "an inline name box is open"
        );
        assert!(
            !ghost_shows(true, true, false, true),
            "the commit has a pill"
        );
    }

    #[test]
    fn the_ghost_fill_is_35_parts_pill_and_65_parts_background() {
        assert_eq!(ghost_fill((200, 100, 0), (0, 0, 100)), (70, 35, 65));
        assert_eq!(ghost_fill((10, 20, 30), (10, 20, 30)), (10, 20, 30));
    }

    fn oid(n: u8) -> Oid {
        Oid([n; 20])
    }

    fn commit(id: u8, parents: &[u8], summary: &str) -> CommitNode {
        CommitNode {
            id: oid(id),
            parents: parents.iter().map(|p| oid(*p)).collect(),
            summary: summary.to_string(),
            message: String::new(),
            author_name: String::new(),
            author_email: String::new(),
            timestamp: 0,
            refs: vec![],
        }
    }

    fn branch(name: &str, at: u8) -> Ref {
        Ref {
            kind: RefKind::LocalBranch {
                name: name.to_string(),
            },
            target: oid(at),
            visibility: RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    #[test]
    fn the_trunk_keeps_its_chain_and_a_merge_subject_names_a_deleted_branch() {
        // 1 merges 2 (trunk) and 3 (side, its branch deleted); 2 -> 4, 3 -> 4.
        let nodes = vec![
            commit(1, &[2, 3], "Merge branch 'gone'"),
            commit(2, &[4], "b"),
            commit(3, &[4], "c"),
            commit(4, &[], "d"),
        ];
        let (ghosts, owner) = deduce(&nodes, &[branch("main", 1)]);
        let name = |i: usize| owner[i].map(|g| ghosts[g as usize].name.clone());
        assert_eq!(name(1).as_deref(), Some("main"));
        assert_eq!(name(3).as_deref(), Some("main"));
        assert_eq!(name(2).as_deref(), Some("gone"));
        let gone = &ghosts[owner[2].unwrap() as usize];
        assert_eq!(gone.deleted_in, Some(oid(1)));
        assert_eq!(
            parse_merge_branch("Merge pull request #4 from me/topic").as_deref(),
            Some("topic")
        );
    }
}
