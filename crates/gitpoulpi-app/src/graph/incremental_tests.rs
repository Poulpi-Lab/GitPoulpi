//! [`LaneLayout::update`] against a full layout: continuing the fold over
//! appended pages must give, cell for cell, the grid a layout of the whole
//! list gives, on generated histories (merges, octopus merges, many
//! branches, roots, stashes at any date, refs, the WIP row on any commit).
//!
//! Property-style without a dependency: a seeded generator, a few hundred
//! histories, each paged at random sizes. A failure names the seed.

use super::layout::{build_graph_grid_themed, GraphGrid, LaneLayout, Relaid, WipAnchor};
use super::stash::GraphStash;
use gitpoulpi_core::domain::{CommitNode, Oid, Ref, RefKind, RefVisibility};

const PALETTE_LEN: usize = 8;

/// SplitMix64: small, seedable, good enough to shape histories.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

fn oid(n: usize) -> Oid {
    let mut b = [0u8; 20];
    b[..8].copy_from_slice(&(n as u64 + 1).to_be_bytes());
    b[19] = 0x5a;
    Oid(b)
}

/// One generated repository: its commits newest first (every child before
/// its parents, branches interleaved as a date walk interleaves them), refs,
/// stashes and where HEAD is.
struct World {
    nodes: Vec<CommitNode>,
    refs: Vec<Ref>,
    stashes: Vec<GraphStash>,
    head: Option<Oid>,
}

fn world(seed: u64) -> World {
    let mut rng = Rng(seed);
    let total = 20 + rng.below(160);
    // Commits are made oldest first; `tips` are the branches' heads.
    let mut made: Vec<(usize, Vec<usize>, i64)> = Vec::new();
    let mut tips: Vec<usize> = Vec::new();
    let mut clock = 1_700_000_000i64;
    let many_branches = rng.chance(40);
    for id in 0..total {
        clock += 1 + rng.below(50) as i64;
        let parents: Vec<usize> = if made.is_empty() || rng.chance(3) {
            Vec::new() // a root (an orphan branch, or the first commit)
        } else if tips.len() >= 2 && rng.chance(25) {
            // A merge, now and then an octopus.
            let ways = if rng.chance(20) { 3 + rng.below(3) } else { 2 };
            let mut ps = Vec::new();
            while ps.len() < ways.min(tips.len()) {
                let t = tips[rng.below(tips.len())];
                if !ps.contains(&t) {
                    ps.push(t);
                }
            }
            ps
        } else if rng.chance(if many_branches { 35 } else { 12 }) {
            // A new branch off any older commit.
            vec![made[rng.below(made.len())].0]
        } else {
            vec![tips[rng.below(tips.len())]]
        };
        tips.retain(|t| !parents.contains(t));
        tips.push(id);
        // Dates are mostly in order, not always (rebases, clocks).
        let stamp = if rng.chance(10) {
            clock - rng.below(400) as i64
        } else {
            clock
        };
        made.push((id, parents, stamp));
    }
    let nodes: Vec<CommitNode> = made
        .iter()
        .rev()
        .map(|(id, parents, stamp)| CommitNode {
            id: oid(*id),
            parents: parents.iter().map(|&p| oid(p)).collect(),
            summary: String::new(),
            message: String::new(),
            author_name: String::new(),
            author_email: String::new(),
            timestamp: *stamp,
            refs: Vec::new(),
        })
        .collect();
    let refs: Vec<Ref> = tips
        .iter()
        .copied()
        .chain((0..rng.below(6)).map(|_| rng.below(total)))
        .enumerate()
        .map(|(k, target)| Ref {
            kind: RefKind::LocalBranch {
                name: format!("b{k}"),
            },
            target: oid(target),
            visibility: RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        })
        .collect();
    let stashes: Vec<GraphStash> = (0..rng.below(4))
        .map(|n| {
            let base = rng.below(total);
            GraphStash {
                id: n as u32,
                commit: oid(10_000 + n),
                base: oid(base),
                timestamp: made[base].2 + rng.below(3000) as i64 - 200,
            }
        })
        .collect();
    let head = match rng.below(4) {
        0 => None,
        1 => Some(nodes[0].id),
        _ => Some(nodes[rng.below(nodes.len())].id),
    };
    World {
        nodes,
        refs,
        stashes,
        head,
    }
}

/// The page boundaries of one load: random sizes, from tiny to most of the
/// history, ending on the whole list.
fn pages(rng: &mut Rng, len: usize) -> Vec<usize> {
    let mut cuts = Vec::new();
    let mut at = 0;
    while at < len {
        at = (at + 1 + rng.below(len / 3 + 2)).min(len);
        cuts.push(at);
    }
    cuts
}

#[test]
fn continuing_the_layout_page_by_page_equals_laying_it_all_out() {
    let (mut continued, mut rebuilt) = (0, 0);
    for seed in 0..400u64 {
        let w = world(seed);
        let mut rng = Rng(seed ^ 0xdead_beef);
        for wip in [
            None,
            Some(WipAnchor { head: w.head }),
            Some(WipAnchor { head: None }),
        ] {
            let stashes: &[GraphStash] = if rng.chance(70) { &w.stashes } else { &[] };
            let cuts = pages(&mut rng, w.nodes.len());
            let (mut walk, mut grid) =
                LaneLayout::build(&w.nodes[..cuts[0]], &w.refs, wip, stashes, PALETTE_LEN);
            for &cut in &cuts[1..] {
                let page = &w.nodes[..cut];
                match walk.update(page, &w.refs, wip, stashes, PALETTE_LEN) {
                    Relaid::Continued(tail) => {
                        continued += 1;
                        assert_eq!(
                            tail.rows.len(),
                            cut - grid.rows.len(),
                            "seed {seed}: one new row per appended commit"
                        );
                        grid.append(tail);
                    }
                    Relaid::Rebuilt(all) => {
                        rebuilt += 1;
                        grid = all;
                    }
                }
                let full = build_graph_grid_themed(page, &w.refs, wip, stashes, PALETTE_LEN);
                assert_eq!(
                    grid, full,
                    "seed {seed}, {cut} commits, wip {wip:?}: the continued layout differs \
                     from a full one"
                );
                assert_eq!(walk.laid(), cut);
            }
        }
    }
    // Most loads must actually continue, or this proves nothing about it.
    assert!(
        continued > 4 * rebuilt,
        "continued {continued}, rebuilt {rebuilt}"
    );
}

/// The grid `update` leaves, whichever way it went, and whether it continued.
fn updated(
    walk: &mut LaneLayout,
    mut grid: GraphGrid,
    nodes: &[CommitNode],
    refs: &[Ref],
    wip: Option<WipAnchor>,
    stashes: &[GraphStash],
) -> (GraphGrid, bool) {
    match walk.update(nodes, refs, wip, stashes, PALETTE_LEN) {
        Relaid::Continued(tail) => {
            grid.append(tail);
            (grid, true)
        }
        Relaid::Rebuilt(all) => (all, false),
    }
}

/// HEAD below the first page: the WIP marker stands alone until the page
/// holding HEAD arrives, and then its connector runs down from the top, so
/// the held rows change and the layout has to start over.
#[test]
fn head_arriving_in_a_new_page_lays_everything_out_again() {
    let w = world(7);
    let n = w.nodes.len();
    let wip = Some(WipAnchor {
        head: Some(w.nodes[n - 1].id),
    });
    let (mut walk, grid) = LaneLayout::build(&w.nodes[..n / 2], &w.refs, wip, &[], PALETTE_LEN);
    let (grid, continued) = updated(&mut walk, grid, &w.nodes, &w.refs, wip, &[]);
    assert!(!continued);
    assert_eq!(
        grid,
        build_graph_grid_themed(&w.nodes, &w.refs, wip, &[], PALETTE_LEN)
    );
}

/// A stash made today on a commit of the second page sits at the top of
/// the Log, above rows already laid out: they all move down a row and its
/// lane runs through them.
#[test]
fn a_stash_placed_among_the_held_rows_lays_everything_out_again() {
    let w = world(11);
    let n = w.nodes.len();
    let stashes = [GraphStash {
        id: 0,
        commit: oid(10_000),
        base: w.nodes[n - 1].id,
        timestamp: i64::MAX / 2,
    }];
    let (mut walk, grid) =
        LaneLayout::build(&w.nodes[..n / 2], &w.refs, None, &stashes, PALETTE_LEN);
    assert!(grid.stashes.is_empty(), "its base is not loaded yet");
    let (grid, continued) = updated(&mut walk, grid, &w.nodes, &w.refs, None, &stashes);
    assert!(!continued);
    assert_eq!(grid.stash_slots[0].before, 0);
    assert_eq!(
        grid,
        build_graph_grid_themed(&w.nodes, &w.refs, None, &stashes, PALETTE_LEN)
    );
}

/// The held commits are checked, not trusted: a list of the same length or
/// longer whose start is other commits (a refresh after a rebase) is laid
/// out again, as are other refs and a shorter list.
#[test]
fn other_held_commits_or_refs_lay_everything_out_again() {
    let w = world(3);
    let n = w.nodes.len();
    let (mut walk, grid) = LaneLayout::build(&w.nodes[..n / 2], &w.refs, None, &[], PALETTE_LEN);

    let mut moved = w.nodes.clone();
    moved[0].parents.push(oid(9_999));
    let (grid, continued) = updated(&mut walk, grid, &moved, &w.refs, None, &[]);
    assert!(!continued, "the first commit has another parent");
    assert_eq!(
        grid,
        build_graph_grid_themed(&moved, &w.refs, None, &[], PALETTE_LEN)
    );

    let fewer_refs = &w.refs[1..];
    let (grid, continued) = updated(&mut walk, grid, &moved, fewer_refs, None, &[]);
    assert!(!continued, "other refs");
    match walk.update(&moved, fewer_refs, None, &[], PALETTE_LEN) {
        Relaid::Continued(tail) => assert!(tail.rows.is_empty() && tail.stashes.is_empty()),
        Relaid::Rebuilt(_) => panic!("nothing changed: nothing to lay out"),
    }
    let (_, continued) = updated(&mut walk, grid, &moved[..n - 1], fewer_refs, None, &[]);
    assert!(!continued, "a shorter list is not a continuation");
}

/// The common row (no transition on it) takes a shortcut through the cell
/// loop; it must give, cell for cell, what the general walk gives. Generated
/// histories with merges, octopus merges, stashes and the WIP row, so the
/// pending (dashed) lanes and reserved lanes are in play.
#[test]
fn the_shortcut_for_a_row_without_transitions_gives_the_cells_of_the_general_walk() {
    let mut rows = 0usize;
    for seed in 0..300u64 {
        let w = world(seed);
        let wip = w.head.map(|head| WipAnchor { head: Some(head) });
        super::layout::FORCE_GENERAL_WALK.with(|f| f.set(true));
        let general = build_graph_grid_themed(&w.nodes, &w.refs, wip, &w.stashes, PALETTE_LEN);
        super::layout::FORCE_GENERAL_WALK.with(|f| f.set(false));
        let shortcut = build_graph_grid_themed(&w.nodes, &w.refs, wip, &w.stashes, PALETTE_LEN);
        assert_eq!(shortcut, general, "seed {seed}");
        rows += general.rows.len();
    }
    assert!(rows > 10_000, "{rows} rows compared");
}
