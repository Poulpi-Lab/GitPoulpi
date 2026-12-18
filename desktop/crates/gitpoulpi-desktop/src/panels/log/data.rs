//! What the Log holds once loaded: commits, refs, stashes, working changes and the graph layout.

use std::collections::HashMap;
use std::sync::Arc;

use gitpoulpi_app::graph::ghost_ref::{GhostRef, MergeNames};
use gitpoulpi_app::graph::{solo_filter_nodes, solo_target_oid};
use gitpoulpi_core::domain::{CommitNode, Oid, Ref, RefKind, Stash, StatusEntry};

use std::collections::HashSet;

use gitpoulpi_app::log_multiselect::RowKey as MarkKey;

use crate::daemon::Walk;
use crate::graph::{Entry, GraphInput, GraphLayout};

/// What a selected Log row stands for.
#[derive(Clone)]
pub enum Selection {
    Wip,
    Commit(CommitNode),
    Stash(Stash),
}

/// What a selected row is, independent of where it sits: a reload keeps the selection on it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RowKey {
    Wip,
    Commit(Oid),
    Stash(Option<Oid>, String),
}

impl RowKey {
    fn of(selection: &Selection) -> Self {
        match selection {
            Selection::Wip => RowKey::Wip,
            Selection::Commit(n) => RowKey::Commit(n.id),
            Selection::Stash(s) => RowKey::Stash(s.commit, s.message.clone()),
        }
    }
}

#[derive(Clone, Default)]
pub struct LogData {
    /// Every commit held, in walk order: what paging appends to.
    pub held: Arc<Vec<CommitNode>>,
    /// The commits the Log shows: `held`, or only what the soloed refs reach.
    pub nodes: Arc<Vec<CommitNode>>,
    pub refs: Arc<Vec<Ref>>,
    /// The hidden and the soloed refs: which of `refs` the Log draws ([`pill_refs`]).
    pub visibility: Arc<(HashSet<String>, HashSet<String>)>,
    /// Indices into `refs` of the drawn ones, by the commit they point at.
    pub refs_by_commit: Arc<HashMap<Oid, Vec<usize>>>,
    pub stashes: Arc<Vec<Stash>>,
    pub status: Arc<Vec<StatusEntry>>,
    pub head_branch: Option<String>,
    pub layout: Arc<GraphLayout>,
    /// What the next page continues.
    pub walk: Option<Walk>,
    /// The commit HEAD points at (also when HEAD is detached and no ref says so).
    pub head: Option<Oid>,
    /// `ui.graph_ghost_ref`: the refs the shown commits are deduced to belong to, and per commit of
    /// `nodes` the index of its own (`gitpoulpi_app::graph::ghost_ref::deduce_with`).
    pub ghosts: Arc<(Vec<GhostRef>, Vec<Option<u32>>)>,
    /// The `HEAD` reflog's names for merge commits whose subject names no branch
    /// (`ghost_ref::reflog_merge_names`): read with the refs, as the terminal UI reads them.
    pub merge_names: Arc<MergeNames>,
}

impl LogData {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        held: Arc<Vec<CommitNode>>,
        nodes: Arc<Vec<CommitNode>>,
        refs: Arc<Vec<Ref>>,
        stashes: Arc<Vec<Stash>>,
        status: Vec<StatusEntry>,
        walk: Option<Walk>,
        head: Option<Oid>,
        layout: GraphLayout,
    ) -> Self {
        let mut data = Self {
            held,
            nodes,
            refs,
            stashes,
            status: Arc::new(status),
            walk,
            head,
            layout: Arc::new(layout),
            ..Self::default()
        };
        data.index_refs();
        data.deduce_ghosts();
        data
    }

    /// The commits shown changed (a page arrived, the solo set changed): the ghost refs follow.
    pub fn set_nodes(&mut self, nodes: Arc<Vec<CommitNode>>, layout: GraphLayout) {
        self.nodes = nodes;
        self.layout = Arc::new(layout);
        self.deduce_ghosts();
    }

    fn deduce_ghosts(&mut self) {
        self.ghosts = Arc::new(gitpoulpi_app::graph::ghost_ref::deduce_with(
            &self.nodes,
            &self.drawn_refs(),
            &self.merge_names,
        ));
    }

    /// The refs the Log draws: [`pill_refs`] of `refs`.
    pub fn drawn_refs(&self) -> Vec<Ref> {
        pill_refs(&self.refs, &self.visibility.0, &self.visibility.1)
    }

    /// The hidden or soloed refs changed: the pills follow.
    pub fn set_visibility(&mut self, hidden: HashSet<String>, solo: HashSet<String>) {
        self.visibility = Arc::new((hidden, solo));
        self.index_refs();
        self.deduce_ghosts();
    }

    /// The ref commit `ci` of `nodes` is deduced to belong to, if any.
    pub fn ghost_for(&self, ci: usize) -> Option<&GhostRef> {
        let g = (*self.ghosts.1.get(ci)?)?;
        self.ghosts.0.get(g as usize)
    }

    /// Replaces the refs (the ref actions shown in advance changed) and indexes them again.
    pub fn set_refs(&mut self, refs: Arc<Vec<Ref>>) {
        self.refs = refs;
        self.index_refs();
        self.deduce_ghosts();
    }

    fn index_refs(&mut self) {
        let mut by: HashMap<Oid, Vec<usize>> = HashMap::new();
        let (hidden, solo) = &*self.visibility;
        for (i, r) in self.refs.iter().enumerate() {
            if drawn(r, hidden, solo) {
                by.entry(r.target).or_default().push(i);
            }
        }
        self.refs_by_commit = Arc::new(by);
        self.head_branch = self
            .refs
            .iter()
            .find(|r| r.is_head)
            .and_then(|r| match &r.kind {
                RefKind::LocalBranch { name } => Some(name.clone()),
                _ => None,
            });
    }

    /// The commit the WIP row hangs from.
    pub fn head_target(&self) -> Option<Oid> {
        self.head
            .or_else(|| self.refs.iter().find(|r| r.is_head).map(|r| r.target))
    }

    pub fn dirty(&self) -> bool {
        !self.status.is_empty()
    }

    pub fn entry_count(&self) -> usize {
        self.layout.entries().len()
    }

    pub fn selection_at(&self, ix: usize) -> Option<Selection> {
        match *self.layout.entries().get(ix)? {
            Entry::Wip => Some(Selection::Wip),
            Entry::Commit(i) => self.nodes.get(i).cloned().map(|mut n| {
                // The refs on the commit, for the details pane.
                n.refs = self
                    .refs_by_commit
                    .get(&n.id)
                    .map(|ix| ix.iter().map(|i| self.refs[*i].kind.clone()).collect())
                    .unwrap_or_default();
                Selection::Commit(n)
            }),
            Entry::Stash(i) => self.stashes.get(i).cloned().map(Selection::Stash),
        }
    }

    /// The identity of the row at `ix`.
    pub fn key_at(&self, ix: usize) -> Option<RowKey> {
        self.selection_at(ix).map(|s| RowKey::of(&s))
    }

    /// The identity of every row, in display order.
    pub fn display_keys(&self) -> Vec<RowKey> {
        self.layout
            .entries()
            .iter()
            .map(|e| match *e {
                Entry::Wip => RowKey::Wip,
                Entry::Commit(i) => RowKey::Commit(self.nodes[i].id),
                Entry::Stash(i) => {
                    let s = &self.stashes[i];
                    RowKey::Stash(s.commit, s.message.clone())
                }
            })
            .collect()
    }

    /// What the multi-select knows about the row at `ix`: the WIP row, or a commit (a stash is its stash
    /// commit). `None` for a stash whose commit is unknown.
    pub fn mark_at(&self, ix: usize) -> Option<MarkKey> {
        match *self.layout.entries().get(ix)? {
            Entry::Wip => Some(MarkKey::Wip),
            Entry::Commit(i) => self.nodes.get(i).map(|n| MarkKey::Id(n.id)),
            Entry::Stash(i) => self.stashes.get(i)?.commit.map(MarkKey::Id),
        }
    }

    /// [`LogData::mark_at`] for every row, in display order.
    pub fn display_marks(&self) -> Vec<Option<MarkKey>> {
        (0..self.entry_count()).map(|ix| self.mark_at(ix)).collect()
    }

    /// Display index of the row `key` names, if it is still there.
    pub fn position_of_key(&self, key: &RowKey) -> Option<usize> {
        (0..self.entry_count()).find(|&ix| self.key_at(ix).as_ref() == Some(key))
    }

    /// The loaded commit whose id starts with `prefix` (lower-case hex).
    pub fn oid_with_prefix(&self, prefix: &str) -> Option<Oid> {
        self.nodes
            .iter()
            .find(|n| n.id.to_hex().starts_with(prefix))
            .map(|n| n.id)
    }

    /// Display index of a commit.
    /// The display row of the stash whose own commit is `oid`, if the Log shows it.
    pub fn stash_row_of(&self, oid: Oid) -> Option<usize> {
        let si = self.stashes.iter().position(|s| s.commit == Some(oid))?;
        self.layout
            .entries()
            .iter()
            .position(|e| *e == Entry::Stash(si))
    }

    pub fn position_of(&self, oid: Oid) -> Option<usize> {
        let ci = self.nodes.iter().position(|n| n.id == oid)?;
        self.layout
            .entries()
            .iter()
            .position(|e| *e == Entry::Commit(ci))
    }
}

/// The commits the Log shows for the soloed refs: everything they reach (first parents and merge
/// parents alike), in held order (`gitpoulpi_app::graph::solo_filter_nodes`). Soloed refs that no longer
/// exist are skipped, and when nothing is soloed or nothing resolves the whole list is shown (solo
/// silently doing nothing beats a blank graph), the terminal UI's rule. The same list (`Arc`) is
/// returned when nothing is filtered.
pub fn shown_nodes(
    held: &Arc<Vec<CommitNode>>,
    refs: &[Ref],
    solo: &HashSet<String>,
) -> Arc<Vec<CommitNode>> {
    if solo.is_empty() {
        return held.clone();
    }
    let targets: Vec<Oid> = solo
        .iter()
        .filter_map(|name| solo_target_oid(name, refs))
        .collect();
    let kept = solo_filter_nodes(held, &targets);
    if kept.is_empty() {
        held.clone()
    } else {
        Arc::new(kept)
    }
}

/// The refs the Log draws (pills, graph, search): every ref but the ones hidden from the graph, and while
/// soloing only the soloed ones (branches and tags alike, even on a shown ancestor of a soloed branch), the
/// terminal UI's `refs_for_pills`. The Refs pane still lists every ref.
pub fn pill_refs(refs: &[Ref], hidden: &HashSet<String>, solo: &HashSet<String>) -> Vec<Ref> {
    refs.iter()
        .filter(|r| drawn(r, hidden, solo))
        .cloned()
        .collect()
}

fn drawn(r: &Ref, hidden: &HashSet<String>, solo: &HashSet<String>) -> bool {
    use gitpoulpi_app::refs_tree::{hidden_in_graph, ref_full_name};
    let name = ref_full_name(r);
    !hidden_in_graph(
        hidden,
        &name,
        matches!(r.kind, RefKind::RemoteBranch { .. }),
    ) && (solo.is_empty() || solo.contains(&name))
}

/// The graph layout for a set of loaded commits. Run on a background thread: it is the one heavy step
/// of loading a page.
pub fn compute_layout(
    nodes: &[CommitNode],
    refs: &[Ref],
    stashes: &[Stash],
    dirty: bool,
    head: Option<Oid>,
    palette_len: usize,
) -> GraphLayout {
    GraphLayout::build(&GraphInput {
        nodes,
        refs,
        stashes,
        dirty,
        head,
        palette_len,
    })
}

/// [`compute_layout`] on from `held`, the layout the Log holds ([`GraphLayout::relaid`]): a page
/// appended under the commits laid out is all that is laid out. On a worker too.
pub fn continue_layout(
    held: &GraphLayout,
    nodes: &[CommitNode],
    refs: &[Ref],
    stashes: &[Stash],
    dirty: bool,
    head: Option<Oid>,
    palette_len: usize,
) -> GraphLayout {
    held.relaid(&GraphInput {
        nodes,
        refs,
        stashes,
        dirty,
        head,
        palette_len,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::RefVisibility;

    fn node(n: u8, parents: &[u8]) -> CommitNode {
        CommitNode {
            id: Oid([n; 20]),
            parents: parents.iter().map(|p| Oid([*p; 20])).collect(),
            summary: format!("c{n}"),
            message: String::new(),
            author_name: String::new(),
            author_email: String::new(),
            timestamp: 0,
            refs: vec![],
        }
    }

    fn branch(name: &str, n: u8) -> Ref {
        Ref {
            kind: RefKind::LocalBranch { name: name.into() },
            target: Oid([n; 20]),
            visibility: RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    /// 4 -> 3 -> 1 (main) and 2 -> 1 (side): a merge-free fork.
    fn held() -> Arc<Vec<CommitNode>> {
        Arc::new(vec![
            node(4, &[3]),
            node(2, &[1]),
            node(3, &[1]),
            node(1, &[]),
        ])
    }

    fn solo(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn solo_keeps_what_the_soloed_refs_reach_in_held_order() {
        let refs = vec![branch("main", 4), branch("side", 2)];
        let shown = shown_nodes(&held(), &refs, &solo(&["side"]));
        let ids: Vec<u8> = shown.iter().map(|n| n.id.0[0]).collect();
        assert_eq!(ids, vec![2, 1]);
        let shown = shown_nodes(&held(), &refs, &solo(&["side", "main"]));
        assert_eq!(shown.len(), 4, "soloing a second ref adds its ancestry");
    }

    #[test]
    fn solo_that_resolves_to_nothing_shows_everything() {
        let refs = vec![branch("main", 4)];
        let h = held();
        assert!(Arc::ptr_eq(&shown_nodes(&h, &refs, &solo(&[])), &h));
        let shown = shown_nodes(&h, &refs, &solo(&["deleted-meanwhile"]));
        assert_eq!(shown.len(), 4);
    }
}
