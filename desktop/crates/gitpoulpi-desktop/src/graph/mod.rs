//! The commit graph: lane layout (from the shared `gitpoulpi-app` crate) and its vector painter,
//! behind a deliberately small interface.
//!
//! Everything outside this folder talks to [`GraphLayout`], [`Entry`], [`RowGraphic`] and
//! [`Palette`] only; no lane, cell or colour-index type leaks out.

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod golden_tests;
mod paint;

use std::collections::HashSet;

use gitpoulpi_app::graph as app;
use gitpoulpi_core::domain::{CommitNode, Oid, Ref, Stash};
use gpui_kit::{Bounds, Hsla, Pixels, Window};

pub use paint::{
    avatar_r, band_h, band_top, ch, connector_y, cw, pad_x, paint_ref_link, set_log_look,
    CommitLook, Mark, MergeLook, NodeLook, Palette, AVATAR_NODE_R, CH, CONNECTOR_Y, CW, OVERLAP,
    PAD_X,
};
#[cfg(debug_assertions)]
pub use paint::{take_drawn_corners, take_drawn_lane_spans, take_drawn_nodes, LaneSpan};

/// One row of the Log, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The working-tree pseudo commit on top.
    Wip,
    /// Index into the `nodes` the layout was built from.
    Commit(usize),
    /// Index into the `stashes` the layout was built from.
    Stash(usize),
}

/// Everything the layout is computed from.
pub struct GraphInput<'a> {
    pub nodes: &'a [CommitNode],
    /// Every ref; the commits they point at get a filled node.
    pub refs: &'a [Ref],
    pub stashes: &'a [Stash],
    /// A dirty working tree gets the WIP row.
    pub dirty: bool,
    /// The commit HEAD points at, where the WIP row hangs.
    pub head: Option<Oid>,
    /// Number of colours in the active lane palette.
    pub palette_len: usize,
}

/// The computed graph: display order plus one drawable row per entry.
#[derive(Clone, Default)]
pub struct GraphLayout {
    grid: app::GraphGrid,
    entries: Vec<Entry>,
    /// For each input stash, its slot in the lane layout (stashes without a commit or base have none).
    slot_of_stash: Vec<Option<usize>>,
    max_cells: usize,
    /// The lane walk after the last row, to continue it over a page ([`GraphLayout::relaid`]).
    lanes: app::LaneLayout,
}

/// The shared layout's inputs, from the desktop's.
struct Prepared {
    stashes: Vec<app::GraphStash>,
    original: Vec<usize>,
    wip: Option<app::WipAnchor>,
    refs: Vec<Ref>,
}

impl GraphLayout {
    pub fn build(input: &GraphInput<'_>) -> Self {
        let p = Prepared::of(input);
        let (lanes, grid) =
            app::LaneLayout::build(input.nodes, &p.refs, p.wip, &p.stashes, input.palette_len);
        Self::of_grid(grid, lanes, &p.original, input.stashes.len())
    }

    /// `input` laid out on from this layout: when it only appends commits under the ones laid out
    /// (a page arrived) and the shared layout can continue (`LaneLayout::update`), the lane walk goes on
    /// from its last row and only the new rows are laid out; else everything is. For a worker (the
    /// held rows are copied).
    pub fn relaid(&self, input: &GraphInput<'_>) -> Self {
        let p = Prepared::of(input);
        let mut lanes = self.lanes.clone();
        match lanes.update(input.nodes, &p.refs, p.wip, &p.stashes, input.palette_len) {
            app::Relaid::Continued(tail) => {
                let mut grid = self.grid.clone();
                grid.append(tail);
                Self::of_grid(grid, lanes, &p.original, input.stashes.len())
            }
            app::Relaid::Rebuilt(grid) => {
                Self::of_grid(grid, lanes, &p.original, input.stashes.len())
            }
        }
    }

    fn of_grid(
        grid: app::GraphGrid,
        lanes: app::LaneLayout,
        original: &[usize],
        stashes: usize,
    ) -> Self {
        let mut slot_of_stash = vec![None; stashes];
        for (slot, placed) in grid.stash_slots.iter().enumerate() {
            if let Some(&orig) = original.get(placed.stash) {
                slot_of_stash[orig] = Some(slot);
            }
        }
        let order = grid.log_rows();
        let entries = (0..order.len(grid.rows.len()))
            .filter_map(|display| match order.entry(display) {
                app::LogEntry::Wip => Some(Entry::Wip),
                app::LogEntry::Commit(i) => Some(Entry::Commit(i)),
                app::LogEntry::Stash(slot) => {
                    let placed = grid.stash_slots.get(slot)?;
                    original.get(placed.stash).map(|&orig| Entry::Stash(orig))
                }
            })
            .collect();
        let max_cells = grid.rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        Self {
            grid,
            entries,
            slot_of_stash,
            max_cells,
            lanes,
        }
    }
}

impl Prepared {
    fn of(input: &GraphInput<'_>) -> Self {
        let mut stashes = Vec::new();
        let mut original = Vec::new();
        for (ix, s) in input.stashes.iter().enumerate() {
            if let (Some(commit), Some(base)) = (s.commit, s.base) {
                stashes.push(app::GraphStash {
                    id: s.id.0,
                    commit,
                    base,
                    timestamp: s.timestamp,
                });
                original.push(ix);
            }
        }
        let wip = input.dirty.then_some(app::WipAnchor { head: input.head });
        // The shared layout scans the refs once per commit; one ref per target keeps that scan short
        // on repositories with thousands of refs.
        let mut seen = HashSet::new();
        let refs: Vec<Ref> = input
            .refs
            .iter()
            .filter(|r| seen.insert(r.target))
            .cloned()
            .collect();
        Self {
            stashes,
            original,
            wip,
            refs,
        }
    }
}

impl GraphLayout {
    /// The rows in display order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Widest row, in cells (two cells per lane): what "fit the Graph column" measures.
    pub fn max_cells(&self) -> usize {
        self.max_cells
    }

    /// The drawable row of an entry.
    pub fn graphic(&self, entry: Entry) -> Option<RowGraphic> {
        let row = match entry {
            Entry::Wip => self.grid.wip.clone(),
            Entry::Commit(i) => self.grid.rows.get(i).cloned(),
            Entry::Stash(orig) => {
                let slot = (*self.slot_of_stash.get(orig)?)?;
                self.grid.stashes.get(slot).cloned()
            }
        };
        row.map(RowGraphic)
    }
}

/// One row's graph cells, ready to paint.
#[derive(Clone)]
pub struct RowGraphic(app::GraphRow);

impl RowGraphic {
    /// The colour of this row's own lane (what its ref pills are tinted with).
    pub fn lane_color(&self, palette: &Palette) -> Hsla {
        palette.color(self.0.color)
    }

    /// The x of the centre of the row's node inside its graph cell, `None` on a row without one (only
    /// lanes passing through). The `row_tint` band starts there (the terminal UI's raster, `node_column`).
    pub fn node_x(&self) -> Option<f32> {
        let ix = self
            .0
            .cells
            .iter()
            .position(|c| matches!(c.part, app::TreePart::Node { .. }))?;
        Some(paint::pad_x() + ix as f32 * paint::cw() + paint::cw() / 2.0)
    }

    /// The outer radius of the row's node circle drawn as `look` says (`true`: avatars in the circles),
    /// `None` on a row without one. The plain disc under the circle and the start of the selection band
    /// use it.
    pub fn node_outer_r(&self, look: impl Into<NodeLook>) -> Option<f32> {
        let look = look.into();
        self.0.cells.iter().find_map(|c| match c.part {
            app::TreePart::Node { kind, .. } => Some(paint::node_radius(kind, look)),
            _ => None,
        })
    }

    /// Where the avatar goes in the row's graph cell (centre x, centre y, diameter), when its node holds
    /// one in `look`.
    pub fn avatar_circle(&self, look: NodeLook) -> Option<(f32, f32, f32)> {
        paint::avatar_circle(&self.0, look)
    }

    /// The circles the row's commit node is drawn with as `look` says (`true`: avatars in the circles);
    /// empty for the work-in-progress and stash rows.
    pub fn node_marks(&self, look: impl Into<NodeLook>) -> Vec<Mark> {
        match self.0.cells.get(self.0.lane * 2).map(|c| c.part) {
            Some(app::TreePart::Node { kind, .. }) => paint::node_marks(kind, look),
            _ => Vec::new(),
        }
    }

    /// Paints the row into `bounds`. With `connector`, the line from the Ref column's pill to the
    /// node. The commit nodes are drawn as `look` says.
    pub fn paint(
        &self,
        window: &mut Window,
        bounds: Bounds<Pixels>,
        row_index: usize,
        connector: bool,
        look: NodeLook,
        palette: &Palette,
    ) {
        paint::paint_row(window, bounds, &self.0, row_index, connector, look, palette);
    }
}

/// A row of graph cells for tests: `node` puts a commit node at that cell, the others are lanes.
#[cfg(test)]
pub(crate) fn test_row(cells: usize, node: Option<usize>) -> RowGraphic {
    let cell = |i: usize| app::TreeCell {
        part: if Some(i) == node {
            app::TreePart::Node {
                kind: app::NodeKind::Commit,
                sides: app::Sides::NONE,
            }
        } else {
            app::TreePart::Vertical
        },
        color: app::ColorRef::Lane(0),
        ..app::TreeCell::empty()
    };
    RowGraphic(app::GraphRow {
        cells: (0..cells).map(cell).collect(),
        lane: node.unwrap_or(0) / 2,
        color: app::ColorRef::Lane(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `row_tint` band starts at the centre of the row's node (the terminal UI's raster); a row with
    /// lanes only has none.
    #[test]
    fn the_node_x_is_the_centre_of_the_node_cell_and_lanes_only_have_none() {
        assert_eq!(test_row(4, None).node_x(), None);
        let x = test_row(4, Some(2)).node_x().unwrap();
        assert_eq!(x, paint::pad_x() + 2.0 * paint::cw() + paint::cw() / 2.0);
    }

    #[test]
    fn empty_input_has_no_rows() {
        let layout = GraphLayout::build(&GraphInput {
            nodes: &[],
            refs: &[],
            stashes: &[],
            dirty: false,
            head: None,
            palette_len: 8,
        });
        assert!(layout.entries().is_empty());
        assert_eq!(layout.max_cells(), 0);
    }

    #[test]
    fn dirty_tree_adds_a_wip_row() {
        let layout = GraphLayout::build(&GraphInput {
            nodes: &[],
            refs: &[],
            stashes: &[],
            dirty: true,
            head: None,
            palette_len: 8,
        });
        assert_eq!(layout.entries(), &[Entry::Wip]);
        assert!(layout.graphic(Entry::Wip).is_some());
    }

    /// A page appended under the held commits (End in the Log): the layout laid out on from the held
    /// one draws every row, stash and WIP row as a layout of the whole list does, at every boundary of
    /// every fixture (merges, an octopus, stashes, a WIP row on a detached HEAD).
    #[test]
    fn a_layout_relaid_over_an_appended_page_equals_a_whole_build() {
        use gitpoulpi_core::domain::{RefKind, RefVisibility};
        for f in fixtures::all() {
            let refs: Vec<Ref> = f
                .ref_targets
                .iter()
                .enumerate()
                .map(|(k, &target)| Ref {
                    kind: RefKind::LocalBranch {
                        name: format!("b{k}"),
                    },
                    target,
                    visibility: RefVisibility::Shown,
                    is_head: false,
                    upstream: None,
                    tag_sync: None,
                    multi_remote: None,
                })
                .collect();
            let input = |nodes| GraphInput {
                nodes,
                refs: &refs,
                stashes: &f.stashes,
                dirty: f.dirty,
                head: f.head,
                palette_len: 8,
            };
            let whole = GraphLayout::build(&input(&f.nodes));
            for k in 1..f.nodes.len() {
                let held = GraphLayout::build(&input(&f.nodes[..k]));
                let relaid = held.relaid(&input(&f.nodes));
                assert_eq!(relaid.entries(), whole.entries(), "{} at {k}", f.name);
                assert_eq!(relaid.max_cells(), whole.max_cells(), "{} at {k}", f.name);
                for &e in whole.entries() {
                    assert_eq!(
                        relaid.graphic(e).map(|g| g.0),
                        whole.graphic(e).map(|g| g.0),
                        "{} at {k}: {e:?}",
                        f.name
                    );
                }
                assert_eq!(relaid.lanes.laid(), f.nodes.len());
            }
        }
    }
}
