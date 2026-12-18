//! The Log's per-frame layout, built once per change of its inputs.
//!
//! The draw closure runs on every poll tick (the spinner animates, the
//! cursor blinks), so redoing the solo filter, lane walk, stash placement
//! and the whole-log search each time would cost milliseconds per frame on a
//! few thousand commits for the same answer. [`LogLayoutCache`] keys that
//! work on what it reads and hands the draw closure the previous result
//! until an input changes.
//!
//! Inputs are tracked by *generation counters* the event loop bumps where
//! it replaces (or appends to) `log_result` / `refs_result` /
//! `stashes_result`, never by hashing the 5000-node log each frame; the
//! small inputs (solo set, hidden set, settings) are compared by value.

use std::collections::{BTreeSet, HashMap, HashSet};

use gitpoulpi_core::domain::{CommitGraph, CommitNode, Oid, Ref, Stash};
use ratatui::style::Color;
use ratatui::text::Line;

use gitpoulpi_app::graph::{LaneLayout, Relaid};

use super::layout::{graph_lines, tail_lines};
use super::{
    build_graph_lines_with, GraphRender, GraphRow, GraphSettings, GraphStash, LaneBackground,
    LogRows, WipAnchor,
};
use crate::log_pills::RefPill;
use crate::log_search::SearchIndex;

/// Everything the layout is a function of.
pub(crate) struct LayoutInputs<'a> {
    pub log: &'a gitpoulpi_core::Result<CommitGraph>,
    pub log_gen: u64,
    /// The `log_gen` at which the log was last replaced. While it stays,
    /// a newer `log_gen` means pages were appended to the same list, and
    /// the layout is continued over them instead of built again.
    pub log_replaced_gen: u64,
    pub refs: &'a gitpoulpi_core::Result<Vec<Ref>>,
    pub refs_gen: u64,
    /// The `HEAD` reflog's names for merge commits (the ghost refs of
    /// deleted branches whose merge subject names none), and the counter
    /// bumped where they are replaced.
    pub merge_names: &'a gitpoulpi_app::graph::ghost_ref::MergeNames,
    pub merge_names_gen: u64,
    pub stashes: &'a gitpoulpi_core::Result<Vec<Stash>>,
    pub stashes_gen: u64,
    pub solo: &'a HashSet<String>,
    pub hidden: &'a HashSet<String>,
    pub has_wip: bool,
    /// `ui.graph_show_stashes` (the cache applies the "not while soloing"
    /// rule itself).
    pub show_stashes: bool,
    pub settings: GraphSettings,
}

#[derive(PartialEq, Eq)]
struct Key {
    log_gen: u64,
    log_len: usize,
    log_replaced_gen: u64,
    /// Every other input.
    rest: KeyRest,
}

#[derive(PartialEq, Eq)]
struct KeyRest {
    refs_gen: u64,
    merge_names_gen: u64,
    stashes_gen: u64,
    solo: HashSet<String>,
    hidden: HashSet<String>,
    has_wip: bool,
    show_stashes: bool,
    render: GraphRender,
    lane_background: LaneBackground,
    tint_strength: gitpoulpi_config::GraphRowTintStrength,
    theme: crate::graph::LaneTheme,
    /// The UI theme: WIP/stash colors and the Follow-theme lanes are baked in.
    theme_gen: u64,
}

impl Key {
    fn of(i: &LayoutInputs<'_>) -> Key {
        Key {
            log_gen: i.log_gen,
            log_len: i.log.as_ref().map_or(0, |g| g.nodes.len()),
            log_replaced_gen: i.log_replaced_gen,
            rest: KeyRest {
                refs_gen: i.refs_gen,
                merge_names_gen: i.merge_names_gen,
                stashes_gen: i.stashes_gen,
                solo: i.solo.clone(),
                hidden: i.hidden.clone(),
                has_wip: i.has_wip,
                show_stashes: i.show_stashes,
                render: i.settings.render,
                lane_background: i.settings.lane_background,
                tint_strength: i.settings.tint_strength,
                theme: i.settings.theme,
                theme_gen: crate::theme_generation(),
            },
        }
    }

    /// `next` is this key's log with commits appended (pages), every other
    /// input the same.
    fn appended_by(&self, next: &Key) -> bool {
        next.log_len > self.log_len
            && next.log_replaced_gen == self.log_replaced_gen
            && next.rest == self.rest
    }
}

/// One built layout: the solo-filtered commits and everything laid out
/// over them.
pub(crate) struct LogLayout {
    /// The commits the Log shows (after Solo); `None` for an unloaded or
    /// empty log.
    pub nodes: Option<Vec<CommitNode>>,
    /// Refs after "Hide in graph" and Solo - what pills are drawn from.
    pub refs_for_pills: Vec<Ref>,
    /// `ref_pills_for_commit` for every commit that has a ref, computed
    /// once with the layout instead of a scan of all refs per drawn row.
    pub pills_by_oid: HashMap<Oid, Vec<RefPill>>,
    /// One Graph cell (and lane color) per commit.
    pub rows: Vec<(Line<'static>, Color)>,
    pub grid: Vec<GraphRow>,
    pub wip_line: Option<Line<'static>>,
    pub wip_row: Option<GraphRow>,
    pub stash_rows: Vec<GraphRow>,
    /// Stash Graph cells, in display order.
    pub stash_lines: Vec<Line<'static>>,
    pub stash_row_stashes: Vec<Option<Stash>>,
    pub order: LogRows,
    /// `ui.graph_ghost_ref`: the refs commits are deduced to belong to, and per
    /// node of `nodes` the index of its own (`ghost_ref::deduce`).
    ghost_refs: Vec<super::ghost_ref::GhostRef>,
    ghost_owner: Vec<Option<u32>>,
    /// The lane walk after the last row, to continue it over a page
    /// appended to the log (`extend`).
    walk: Option<LaneLayout>,
}

#[derive(Default)]
pub(crate) struct LogLayoutCache {
    key: Option<Key>,
    layout: Option<LogLayout>,
    /// Lazily built once per layout, only once a search is open.
    index: Option<SearchIndex>,
    search_for: Option<(u64, String, BTreeSet<String>)>,
    matches: Vec<usize>,
    match_set: HashSet<usize>,
    /// The chosen authors' names for one layout (`author_names`).
    author_names: Option<(u64, BTreeSet<String>, Vec<String>)>,
    /// Bumped on every layout rebuild.
    build_id: u64,
    /// Rebuild counters, read by the tests that prove an unchanged redraw
    /// rebuilds nothing.
    pub layout_builds: u64,
    /// The rebuilds that only continued the layout over appended pages.
    pub layout_continued: u64,
    pub search_scans: u64,
}

impl LogLayoutCache {
    /// Brings the layout (and, with `query`, the search matches) up to
    /// date, rebuilding only what the inputs changed.
    ///
    /// `authors` is the Log's author filter: with it on the layout answers
    /// as if searching (the chosen authors' commits are the hits), and with a
    /// query too the two apply together.
    pub(crate) fn update(
        &mut self,
        inputs: &LayoutInputs<'_>,
        query: Option<&str>,
        authors: &BTreeSet<String>,
    ) {
        let key = Key::of(inputs);
        if self.key.as_ref() != Some(&key) {
            // Pages appended to the held log: the lane walk continues over
            // them (End in the Log on a big repository), nothing above them
            // is laid out again.
            let continued = self.key.as_ref().is_some_and(|k| k.appended_by(&key))
                && self.layout.as_mut().is_some_and(|l| l.extend(inputs));
            if continued {
                self.layout_continued += 1;
            } else {
                self.layout = Some(build(inputs));
            }
            self.key = Some(key);
            self.build_id += 1;
            self.layout_builds += 1;
            self.index = None;
            self.search_for = None;
        }
        let query = match query {
            None if !authors.is_empty() => Some(""),
            other => other,
        };
        let Some(query) = query else {
            // Search closed: drop the haystacks, keep nothing stale.
            self.index = None;
            self.search_for = None;
            self.matches.clear();
            self.match_set.clear();
            return;
        };
        if self
            .search_for
            .as_ref()
            .is_some_and(|(id, q, a)| *id == self.build_id && q == query && a == authors)
        {
            return;
        }
        let layout = self.layout.as_ref().expect("layout was just built");
        self.matches = match &layout.nodes {
            Some(nodes) => {
                let text = (!query.trim().is_empty()).then(|| {
                    self.index
                        .get_or_insert_with(|| SearchIndex::new(nodes, &layout.refs_for_pills))
                        .find(query)
                });
                crate::log_search::combine_hits(nodes, text, authors)
            }
            None => Vec::new(),
        };
        self.match_set = self.matches.iter().copied().collect();
        self.search_for = Some((self.build_id, query.to_owned(), authors.clone()));
        self.search_scans += 1;
    }

    /// The display names of the chosen `authors`, memoized per layout and
    /// choice (an author with no loaded commit would otherwise make every
    /// frame scan the whole history for a name).
    pub(crate) fn author_names(&mut self, authors: &BTreeSet<String>) -> Vec<String> {
        if authors.is_empty() {
            return Vec::new();
        }
        if let Some((id, a, names)) = &self.author_names {
            if *id == self.build_id && a == authors {
                return names.clone();
            }
        }
        let nodes = self
            .layout
            .as_ref()
            .and_then(|l| l.nodes.as_deref())
            .unwrap_or(&[]);
        let names = crate::author_filter::chosen_names(nodes, authors);
        self.author_names = Some((self.build_id, authors.clone(), names.clone()));
        names
    }

    pub(crate) fn layout(&self) -> &LogLayout {
        self.layout.as_ref().expect("update() runs before layout()")
    }

    pub(crate) fn matches(&self) -> &[usize] {
        &self.matches
    }

    pub(crate) fn match_set(&self) -> &HashSet<usize> {
        &self.match_set
    }
}

impl LogLayout {
    /// The pills of `commit`, sorted as `ref_pills_for_commit` sorts them;
    /// empty when the commit carries no ref.
    pub(crate) fn pills_for(&self, commit: Oid) -> &[RefPill] {
        self.pills_by_oid.get(&commit).map_or(&[], Vec::as_slice)
    }

    /// The ref the commit at `node` (an index of `nodes`) belongs to when it
    /// has none of its own; `None` when nothing reaches it.
    pub(crate) fn ghost_for(&self, node: usize) -> Option<&super::ghost_ref::GhostRef> {
        let g = (*self.ghost_owner.get(node)?)?;
        self.ghost_refs.get(g as usize)
    }

    /// Continues the layout over the commits appended to the log since it
    /// was built (`i` differs from the inputs it was built from by those
    /// commits alone, `Key::appended_by`): the new rows are laid out from
    /// the lane walk's state, the held ones stay. `false` when it cannot
    /// (Solo filters the held list, nothing was laid out yet, or the walk
    /// has to start over), and the caller builds it all again.
    fn extend(&mut self, i: &LayoutInputs<'_>) -> bool {
        let (Some(walk), Some(nodes), Ok(log)) = (self.walk.as_mut(), self.nodes.as_mut(), i.log)
        else {
            return false;
        };
        // Under Solo the Log shows a filter of the held commits.
        if !i.solo.is_empty() || log.nodes.len() <= nodes.len() {
            return false;
        }
        let tail = match walk.update(
            &log.nodes,
            &self.refs_for_pills,
            wip_anchor(i),
            &graph_stashes(i),
            palette_len(i),
        ) {
            Relaid::Continued(tail) => tail,
            Relaid::Rebuilt(_) => {
                self.walk = None;
                return false;
            }
        };
        nodes.extend_from_slice(&log.nodes[nodes.len()..]);
        let tail = tail_lines(tail, i.settings);
        self.rows.extend(tail.rows);
        self.grid.extend(tail.grid);
        self.stash_rows.extend(tail.stash_rows);
        self.stash_lines.extend(tail.stash_lines);
        self.order = LogRows::new(self.wip_row.is_some(), tail.stash_slots);
        self.stash_row_stashes = stash_row_stashes(i, &self.order);
        (self.ghost_refs, self.ghost_owner) =
            super::ghost_ref::deduce(nodes, &self.refs_for_pills, i.merge_names);
        true
    }

    /// [`Self::ghost_for`] by commit id (the tooltip's lookup).
    pub(crate) fn ghost_for_commit(&self, commit: Oid) -> Option<&super::ghost_ref::GhostRef> {
        let node = self.nodes.as_ref()?.iter().position(|n| n.id == commit)?;
        self.ghost_for(node)
    }
}

pub(super) fn pills_by_oid(refs: &[Ref]) -> HashMap<Oid, Vec<RefPill>> {
    let mut by_target: HashMap<Oid, Vec<Ref>> = HashMap::new();
    for r in refs {
        by_target.entry(r.target).or_default().push(r.clone());
    }
    by_target
        .into_iter()
        .map(|(oid, refs)| (oid, crate::log_pills::ref_pills_for_commit(oid, &refs)))
        .collect()
}

pub(super) fn build(i: &LayoutInputs<'_>) -> LogLayout {
    let refs_for_pills: Vec<Ref> = i
        .refs
        .as_ref()
        .map(|refs| {
            refs.iter()
                .filter(|r| {
                    !crate::refs_tree::hidden_in_graph(
                        i.hidden,
                        &crate::refs_sidebar::ref_full_name(r),
                        matches!(r.kind, gitpoulpi_core::domain::RefKind::RemoteBranch { .. }),
                    )
                })
                .filter(|r| {
                    i.solo.is_empty() || i.solo.contains(&crate::refs_sidebar::ref_full_name(r))
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let nodes: Option<Vec<CommitNode>> = match i.log {
        Ok(g) if !g.nodes.is_empty() => Some(crate::log_table::apply_solo_filter(
            &g.nodes, i.solo, i.refs,
        )),
        _ => None,
    };
    let wip_anchor = wip_anchor(i);
    let graph_stashes = graph_stashes(i);
    let mut walk = None;
    let mut graph = nodes.as_ref().map(|n| {
        let (lanes, grid) = LaneLayout::build(
            n,
            &refs_for_pills,
            wip_anchor,
            &graph_stashes,
            palette_len(i),
        );
        walk = Some(lanes);
        graph_lines(grid, i.settings)
    });
    let order = graph
        .as_ref()
        .map(|g| g.grid.log_rows())
        .unwrap_or_else(|| LogRows::new(i.has_wip, Vec::new()));
    let (wip_line, wip_row) = match (graph.as_mut(), wip_anchor) {
        (Some(g), _) => (g.wip.take(), g.grid.wip.take()),
        (None, Some(anchor)) => {
            let mut g = build_graph_lines_with(&[], &[], Some(anchor), &[], i.settings);
            (g.wip.take(), g.grid.wip.take())
        }
        (None, None) => (None, None),
    };
    let grid = graph
        .as_mut()
        .map(|g| std::mem::take(&mut g.grid.rows))
        .unwrap_or_default();
    let stash_rows = graph
        .as_mut()
        .map(|g| std::mem::take(&mut g.grid.stashes))
        .unwrap_or_default();
    let stash_lines = graph
        .as_mut()
        .map(|g| std::mem::take(&mut g.stashes))
        .unwrap_or_default();
    let rows = graph.map(|g| g.rows).unwrap_or_default();
    let stash_row_stashes = stash_row_stashes(i, &order);
    let pills_by_oid = pills_by_oid(&refs_for_pills);
    let (ghost_refs, ghost_owner) = match nodes.as_deref() {
        Some(n) => super::ghost_ref::deduce(n, &refs_for_pills, i.merge_names),
        None => (Vec::new(), Vec::new()),
    };
    LogLayout {
        nodes,
        refs_for_pills,
        pills_by_oid,
        rows,
        grid,
        wip_line,
        wip_row,
        stash_rows,
        stash_lines,
        stash_row_stashes,
        order,
        ghost_refs,
        ghost_owner,
        walk,
    }
}

fn wip_anchor(i: &LayoutInputs<'_>) -> Option<WipAnchor> {
    i.has_wip.then(|| WipAnchor {
        head: i
            .refs
            .as_deref()
            .ok()
            .and_then(crate::refs_sidebar::head_oid),
    })
}

fn graph_stashes(i: &LayoutInputs<'_>) -> Vec<GraphStash> {
    if crate::log_table::stash_rows_shown(i.show_stashes, i.solo) {
        GraphStash::from_stashes(i.stashes.as_deref().unwrap_or(&[]))
    } else {
        Vec::new()
    }
}

fn palette_len(i: &LayoutInputs<'_>) -> usize {
    super::lane_palette(i.settings.theme).len()
}

fn stash_row_stashes(i: &LayoutInputs<'_>, order: &LogRows) -> Vec<Option<Stash>> {
    (0..order.slots().len())
        .map(|k| {
            order
                .stash_display_index(k)
                .and_then(|d| crate::log_table::log_stash_at(i.stashes, order, d))
        })
        .collect()
}
