//! Vector painter for the TUI's graph cells (from `gitpoulpi-app`). The geometry is a port of
//! `crates/gitpoulpi-tui/src/graph/raster/{metrics,shape}.rs` and of `shapes_for` in `raster.rs`:
//! same stroke width, node radius, ring thickness, elbow fillets, dash pattern and pending alpha,
//! with the cell size (9 x 22 px here) standing where the terminal's cell pixels stood. A lane takes
//! two cells (glyph + connector), exactly as in the TUI.

use crate::zoom::{live_factor, scale};
use std::sync::Arc;

use gpui_kit::{fill, point, px, size, Bounds, Hsla, PathBuilder, Pixels, Point, Window};

use gitpoulpi_app::graph::{ColorRef, GraphRow, NodeKind, Sides, TreeCell, TreePart};

pub const CW: f32 = 9.0;
pub const CH: f32 = 22.0;

/// Colours of the active theme and lane palette.
#[derive(Clone)]
pub struct Palette {
    pub lanes: Arc<Vec<Hsla>>,
    pub wip: Hsla,
    pub stash: Hsla,
}

impl Palette {
    pub(super) fn color(&self, c: ColorRef) -> Hsla {
        match c {
            ColorRef::None => self.color(ColorRef::Lane(0)),
            ColorRef::Lane(n) => self.lanes[n as usize % self.lanes.len().max(1)],
            ColorRef::Wip => self.wip,
            ColorRef::Stash => self.stash,
        }
    }
}

/// The cell and the node sizes at the window's zoom: every lane size derives from these, so the
/// graph is the 100 % picture scaled uniformly (a line keeps one width, a node its proportions).
pub fn cw() -> f32 {
    scale(CW)
}
pub fn ch() -> f32 {
    scale(CH + LOOK.with(|l| l.get().0))
}
/// The height of a row's tint, selection and hover bands: the compact row's, whatever the row spacing,
/// centred on the row ([`band_top`]), so the extra spacing shows as plain background between two bands.
pub fn band_h() -> f32 {
    scale(CH)
}
/// Where a row's bands start inside the row (see [`band_h`]).
pub fn band_top() -> f32 {
    (ch() - band_h()) / 2.0
}

thread_local! {
    /// The Log's look (`desktop.ui.log_row_spacing`, `desktop.ui.log_node_size`): the pixels a row gains
    /// over the compact [`CH`] at 100 %, and the share of the built-in node and avatar radius. Set with
    /// the zoom and the fonts (`fonts::sync`), read by every row and node size below, so the lanes, the
    /// circles, the work-in-progress circle and the ref connectors stay on one centre line.
    static LOOK: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 1.0)) };
}

/// Sets the Log's look: `extra` pixels per row over the compact 22 (at 100 %), `node` the share of the
/// built-in circle size.
pub fn set_log_look(extra: f32, node: f32) {
    LOOK.with(|l| l.set((extra.max(0.0), node.clamp(0.5, 2.0))));
}

fn node_factor() -> f32 {
    LOOK.with(|l| l.get().1)
}
/// The centre line of the ref-to-commit connector inside a row: the row's middle, where the lanes'
/// horizontal runs are stroked, so the connector is one of those lines.
pub fn connector_y() -> f32 {
    ch() / 2.0
}
pub fn avatar_r() -> f32 {
    // Never wider than the row: a large circle in a compact row stops at the row's edges, less a margin.
    (AVATAR_NODE_R * node_factor() * live_factor()).min(ch() / 2.0 - 0.5 * live_factor())
}
pub fn pad_x() -> f32 {
    avatar_r() + EDGE_PAD * live_factor() - cw() / 2.0
}

fn hw() -> f32 {
    (CW / 7.0).clamp(0.85, 9.0 / 7.0) * live_factor()
}
fn node_r() -> f32 {
    // From the compact row's height, so a taller row (the spacing) keeps the circles' size.
    let from_h = scale(CH) * 0.3884 / 2.0;
    let ceil_w = cw() * 0.44;
    (from_h.min(ceil_w) * node_factor())
        .min(cw() * 0.5)
        .max(hw() * 2.4)
}
/// [`connector_y`] at 100 %: the centre line of the ref connector, in the Graph and the Ref column.
pub const CONNECTOR_Y: f32 = CH / 2.0;
/// Node radius when the node holds an author avatar (a lane is two cells, 18 px, wide): 19 px across at
/// 100 %, so the picture is a little larger than the plain nodes' lane width and still leaves the row
/// (22 px) a 1.5 px margin above and below.
pub const AVATAR_NODE_R: f32 = 9.5;
/// Breathing room between the Graph column's edge and the first lane's node.
pub const EDGE_PAD: f32 = 2.0;
/// Left offset of every lane: the first node (centre `CW / 2` into its cell) keeps its whole circle
/// plus [`EDGE_PAD`] inside the column instead of being clipped by it.
pub const PAD_X: f32 = AVATAR_NODE_R + EDGE_PAD - CW / 2.0;

/// How a merge commit's node is drawn (`desktop.ui.log_node_style`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MergeLook {
    /// A small dot with a ring around it, at the plain node size.
    Ringed,
    /// One filled dot in the lane's colour ([`merge_r`]).
    #[default]
    Dot,
    /// The author's picture in a large ring, as the other commits hold it. Only while the other
    /// commits hold theirs ([`NodeLook::new`] makes it [`MergeLook::Dot`] otherwise).
    Avatar,
}

/// How a commit that is not a merge is drawn while it holds no picture (`desktop.ui.log_commit_style`),
/// at the plain node size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CommitLook {
    /// The small hollow ring (default).
    #[default]
    Ring,
    /// A small disc filled with the lane's colour, as wide as the ring.
    Dot,
    /// A small dot with a ring around it, as [`MergeLook::Ringed`].
    Ringed,
}

/// How the commit nodes are drawn: `ui.avatars = graph` puts the authors' pictures in the commit and
/// ref circles (`avatars`), else they are the small circles; `merge` is the merge commits' look
/// (`desktop.ui.log_node_style`, `panels::log::rows::node_look`), `commit` the other commits' look while
/// they hold no picture (`desktop.ui.log_commit_style`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NodeLook {
    pub avatars: bool,
    pub merge: MergeLook,
    pub commit: CommitLook,
}

impl NodeLook {
    /// The small circles, the merges as filled dots.
    pub const DOTS: NodeLook = NodeLook {
        avatars: false,
        merge: MergeLook::Dot,
        commit: CommitLook::Ring,
    };

    /// `merge` as asked, except a merge avatar without the avatars in the graph: the filled dot.
    pub fn new(avatars: bool, merge: MergeLook) -> Self {
        let merge = match merge {
            MergeLook::Avatar if !avatars => MergeLook::Dot,
            m => m,
        };
        NodeLook {
            avatars,
            merge,
            commit: CommitLook::Ring,
        }
    }

    /// The same look with the commits that hold no picture drawn as `commit`.
    pub fn with_commit(self, commit: CommitLook) -> Self {
        NodeLook { commit, ..self }
    }

    /// Whether a node of `kind` holds its author's picture: a commit and a ref with the avatars in the
    /// graph, a merge too when its look is [`MergeLook::Avatar`]. The work-in-progress and stash
    /// markers carry no author.
    pub fn holds_picture(self, kind: NodeKind) -> bool {
        match kind {
            NodeKind::Commit | NodeKind::Ref => self.avatars,
            NodeKind::Merge => self.avatars && self.merge == MergeLook::Avatar,
            NodeKind::Wip | NodeKind::Stash => false,
        }
    }
}

impl From<bool> for NodeLook {
    /// `true`: avatars in the circles, as `ui.avatars = graph` draws them; `false`: the small dots.
    /// The merges are the filled dots either way.
    fn from(avatars: bool) -> Self {
        NodeLook::new(avatars, MergeLook::Dot)
    }
}

/// The nodes drawn at the large size in `look`: the ones holding a picture, and the work-in-progress
/// circle beside them while the avatars are in the graph.
fn grows(kind: NodeKind, look: NodeLook) -> bool {
    look.holds_picture(kind) || (kind == NodeKind::Wip && look.avatars)
}

/// The radius of a merge commit's filled dot ([`MergeLook::Dot`]): 1.3 times the plain node (about
/// 5.1 px at 100 %, scaling with the zoom), so a bit larger than the small circles and clearly smaller
/// than an avatar circle (never over 0.7 of it).
pub(super) fn merge_r() -> f32 {
    (node_r() * 1.3).min(avatar_r() * 0.7)
}

/// One circle of a commit node: a ring (its centre line's radius and half its width) or a filled disc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Ring { r: f32, half_w: f32 },
    Disc { r: f32 },
}

/// The node's radius: large to hold a picture (a node that takes one), the filled merge dot's
/// ([`merge_r`]), else the plain size. The work-in-progress marker's dashed circle takes the avatar size
/// too while avatars are in the nodes, so it is exactly as wide as the commit circles under it.
pub(super) fn node_radius(kind: NodeKind, look: impl Into<NodeLook>) -> f32 {
    let look = look.into();
    if grows(kind, look) {
        avatar_r()
    } else if kind == NodeKind::Merge && look.merge == MergeLook::Dot {
        merge_r()
    } else {
        node_r()
    }
}

/// The circles of a commit, ref or merge node (the work-in-progress and stash markers are drawn apart):
/// a commit is a ring, a disc or a ringed dot as `look.commit` says, a ref a disc, and either a ring
/// around its picture when it holds one. A merge is the filled dot of [`merge_r`], the ringed dot (a
/// ring and a centre dot that leaves air inside it), or a ring around its picture, as `look.merge` says.
pub(super) fn node_marks(kind: NodeKind, look: impl Into<NodeLook>) -> Vec<Mark> {
    let look = look.into();
    let (r, rhw) = (node_radius(kind, look), ring_hw());
    let ring = Mark::Ring {
        r: r - rhw,
        half_w: rhw,
    };
    let ringed = || {
        vec![
            ring,
            Mark::Disc {
                r: ((r - rhw * 2.0) * 0.55).max(0.6),
            },
        ]
    };
    match kind {
        _ if look.holds_picture(kind) => vec![ring],
        NodeKind::Commit => match look.commit {
            CommitLook::Ring => vec![ring],
            CommitLook::Dot => vec![Mark::Disc { r }],
            CommitLook::Ringed => ringed(),
        },
        NodeKind::Ref => vec![Mark::Disc { r }],
        NodeKind::Merge if look.merge == MergeLook::Ringed => ringed(),
        NodeKind::Merge => vec![Mark::Disc { r }],
        NodeKind::Wip | NodeKind::Stash => Vec::new(),
    }
}

/// Where the avatar of a row sits inside its graph cell: the centre of the node and the diameter of
/// the picture, which fills the ring's inside. `None` when the row's node holds no picture in `look`.
pub(super) fn avatar_circle(row: &GraphRow, look: NodeLook) -> Option<(f32, f32, f32)> {
    let ix = row.lane * 2;
    let cell = row.cells.get(ix)?;
    let TreePart::Node { kind, .. } = cell.part else {
        return None;
    };
    look.holds_picture(kind).then(|| {
        let diameter = 2.0 * (avatar_r() - 2.0 * ring_hw() + 0.5);
        (
            pad_x() + ix as f32 * cw() + cw() / 2.0,
            ch() / 2.0,
            diameter,
        )
    })
}

fn ring_hw() -> f32 {
    (hw() * 0.80).max(0.6 * live_factor())
}
fn corner_r() -> f32 {
    (cw() / 2.0).min(ch() / 2.0) * 0.85
}
/// The corner of an edge that leaves a commit for another lane (a fork or a merge: the corner's
/// horizontal arm is a run from the commit's row): a quarter circle of half the lane spacing (one cell,
/// a lane being two), capped by half the row's height so the curve stays inside the commit's row. It
/// scales with the zoom: 9 px at 100 %, over twice [`corner_r`]. A lane only passing through stays
/// straight.
pub(super) fn fork_corner_r() -> f32 {
    cw().min(ch() / 2.0)
}
/// Stroke width of every lane line, run and corner: one value, so a junction is exactly as thick as
/// its lane.
pub(super) fn lane_w() -> f32 {
    hw() * 2.0
}

type P = (f32, f32);

/// One straight line handed to the window, as the tests read it back.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Line {
    /// A piece of the ref-to-commit connector (else a lane line or run).
    pub connector: bool,
    /// The stroke width the path was built with.
    pub width: f32,
    pub a: (f32, f32),
    pub b: (f32, f32),
}

#[cfg(test)]
thread_local! {
    /// Every straight line `paint_row` and [`paint_ref_link`] handed to the window, in absolute pixels.
    static LINES: std::cell::RefCell<Vec<Line>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The same lines with their colour.
    static COLORED: std::cell::RefCell<Vec<(Line, Hsla)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Takes the lines painted since the last call, with their colour (and clears [`take_lines`]'s too).
#[cfg(test)]
pub(crate) fn take_colored_lines() -> Vec<(Line, Hsla)> {
    LINES.with(|l| l.borrow_mut().clear());
    COLORED.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// Takes the lines painted since the last call (see [`Line`]).
#[cfg(test)]
pub(crate) fn take_lines() -> Vec<Line> {
    COLORED.with(|l| l.borrow_mut().clear());
    LINES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// One piece of a horizontal run, collected by [`Ctx::hrun`] and drawn by [`Ctx::flush_runs`].
#[derive(Debug, Clone, Copy)]
struct RunPiece {
    p: f32,
    q: f32,
    y: f32,
    color: Hsla,
    dash: bool,
    /// The piece's ends may join or overlap a neighbour (they were not clipped by the node or a curve).
    p_open: bool,
    q_open: bool,
}

struct Ctx<'a> {
    ox: f32,
    oy: f32,
    /// absolute y of this row's top, in cell pixels, for a dash phase continuous across rows
    phase_y: f32,
    /// x span of the row's node circle: horizontal runs never paint inside it.
    hole: Option<(f32, f32)>,
    /// x spans a wide fork corner curves through outside its own cell: the straight runs of the
    /// neighbouring cells leave them to the curve.
    fillets: Vec<(f32, f32)>,
    /// The radius of the next corner [`paint_cell`] draws.
    corner: f32,
    /// The x of the row's commit node, where its runs start.
    node_x: Option<f32>,
    /// The runs pass of [`paint_row`]: only the horizontal runs are collected (into `runs`), nothing is
    /// drawn. Outside it the runs are skipped.
    runs_pass: bool,
    runs: Vec<RunPiece>,
    /// Inside [`Ctx::dashes`]: its pieces are not solid lane pieces.
    in_dash: bool,
    /// The direction a crossed junction curves (towards the commit), for the next [`paint_cell`].
    crossed_sx: f32,
    /// Who owns each stretch of the row's runs ([`run_owners`]): a run is painted in its owner's colour.
    owners: Vec<(f32, f32, Hsla)>,
    /// The row's index, for what the tests read back.
    #[cfg(debug_assertions)]
    row: usize,
    /// How the commit nodes are drawn.
    look: NodeLook,
    window: &'a mut Window,
}

impl Ctx<'_> {
    fn pt(&self, p: P) -> Point<Pixels> {
        point(px(self.ox + p.0), px(self.oy + p.1))
    }

    fn stroke(
        &mut self,
        color: Hsla,
        width: f32,
        f: impl FnOnce(&mut PathBuilder, &dyn Fn(P) -> Point<Pixels>),
    ) {
        if self.runs_pass {
            return;
        }
        let (ox, oy) = (self.ox, self.oy);
        let map = move |p: P| point(px(ox + p.0), px(oy + p.1));
        let mut b = PathBuilder::stroke(px(width));
        f(&mut b, &map);
        if let Ok(path) = b.build() {
            self.window.paint_path(path, color);
        }
    }

    fn segment(&mut self, color: Hsla, a: P, b: P) {
        self.line(color, a, b, lane_w(), false);
    }

    /// A straight stroked line: a lane's piece, or (`connector`) a piece of the ref-to-commit
    /// connector. Both go through here with [`lane_w`], so they share width, anti-aliasing and
    /// (no) snapping.
    fn line(&mut self, color: Hsla, a: P, b: P, width: f32, connector: bool) {
        if self.runs_pass {
            return;
        }
        #[cfg(test)]
        {
            let (pa, pb) = (self.pt(a), self.pt(b));
            let line = Line {
                connector,
                width,
                a: (pa.x.as_f32(), pa.y.as_f32()),
                b: (pb.x.as_f32(), pb.y.as_f32()),
            };
            LINES.with(|l| l.borrow_mut().push(line));
            COLORED.with(|l| l.borrow_mut().push((line, color)));
        }
        #[cfg(not(test))]
        let _ = connector;
        let (a, b) = if connector || self.in_dash || color.a < 0.999 {
            (a, b)
        } else {
            (past_edge(a, b), past_edge(b, a))
        };
        #[cfg(debug_assertions)]
        if !self.in_dash {
            self.note_vertical(a, b);
        }
        self.stroke(color, width, |pb, m| {
            pb.move_to(m(a));
            pb.line_to(m(b));
        });
    }

    /// Notes a solid vertical piece from `a` to `b` (row pixels) as it shows: in window pixels, cut to
    /// the content mask it is painted under ([`take_drawn_lane_spans`]).
    #[cfg(debug_assertions)]
    fn note_vertical(&mut self, a: P, b: P) {
        if (a.0 - b.0).abs() > 1e-3 || (a.1 - b.1).abs() < 1e-3 {
            return;
        }
        let mask = self.window.content_mask().bounds;
        let (pa, pb) = (self.pt(a), self.pt(b));
        let x = pa.x.as_f32();
        if x < mask.left().as_f32() || x > mask.right().as_f32() {
            return;
        }
        let top = pa.y.as_f32().min(pb.y.as_f32()).max(mask.top().as_f32());
        let bottom = pa.y.as_f32().max(pb.y.as_f32()).min(mask.bottom().as_f32());
        if bottom > top {
            let row = self.row;
            LANE_SPANS.with(|s| {
                s.borrow_mut().push(LaneSpan {
                    row,
                    x,
                    top,
                    bottom,
                })
            });
        }
    }

    /// The same dash pattern as `push_dashes`: 4 px visible, 3.5 px gap, phase tied to the absolute
    /// position so consecutive rows continue the pattern.
    fn dashes(&mut self, color: Hsla, a: P, b: P) {
        let vertical = (b.1 - a.1).abs() >= (b.0 - a.0).abs();
        let (lo, hi) = if vertical {
            (a.1.min(b.1), a.1.max(b.1))
        } else {
            (a.0.min(b.0), a.0.max(b.0))
        };
        if hi - lo <= f32::EPSILON {
            return;
        }
        let off = if vertical { self.phase_y } else { 0.0 };
        let at = |u: f32| if vertical { (a.0, u) } else { (u, a.1) };
        let visible = 4.0 * live_factor();
        let period = visible + 3.5 * live_factor();
        let half = hw();
        let cap = half.min(visible / 2.0);
        let core = (visible - 2.0 * half).max(0.0);
        let mut k = ((lo + off) / period).floor() - 1.0;
        self.in_dash = true;
        loop {
            let core_start = k * period + cap - off;
            let core_end = core_start + core;
            if core_start - cap > hi {
                break;
            }
            let (s, e) = (core_start.max(lo), core_end.min(hi));
            if s <= e && core_end + cap >= lo {
                self.segment(color, at(s), at(e));
            }
            k += 1.0;
        }
        self.in_dash = false;
    }

    fn arc_cubic(
        pb: &mut PathBuilder,
        m: &dyn Fn(P) -> Point<Pixels>,
        center: P,
        r: f32,
        a0: f32,
        a1: f32,
    ) {
        // split into <= 90 degree pieces
        let n = (((a1 - a0).abs() / std::f32::consts::FRAC_PI_2).ceil()).max(1.0) as usize;
        let step = (a1 - a0) / n as f32;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        for i in 0..n {
            let t0 = a0 + step * i as f32;
            let t1 = t0 + step;
            let p0 = (center.0 + r * t0.cos(), center.1 + r * t0.sin());
            let p3 = (center.0 + r * t1.cos(), center.1 + r * t1.sin());
            let c1 = (p0.0 - k * r * t0.sin(), p0.1 + k * r * t0.cos());
            let c2 = (p3.0 + k * r * t1.sin(), p3.1 - k * r * t1.cos());
            if i == 0 {
                pb.move_to(m(p0));
            }
            pb.cubic_bezier_to(m(p3), m(c1), m(c2));
        }
    }

    fn ring(&mut self, color: Hsla, center: P, r: f32, half_w: f32) {
        self.stroke(color, half_w * 2.0, |pb, m| {
            Self::arc_cubic(pb, m, center, r, 0.0, std::f32::consts::TAU);
            pb.close();
        });
    }

    fn ring_arc(&mut self, color: Hsla, center: P, r: f32, half_w: f32, from: f32, to: f32) {
        self.stroke(color, half_w * 2.0, |pb, m| {
            Self::arc_cubic(pb, m, center, r, from, to)
        });
    }

    fn disc(&mut self, color: Hsla, center: P, r: f32) {
        if self.runs_pass {
            return;
        }
        let b = Bounds::new(
            self.pt((center.0 - r, center.1 - r)),
            size(px(r * 2.0), px(r * 2.0)),
        );
        self.window.paint_quad(fill(b, color).corner_radii(px(r)));
    }

    /// The ref-to-commit connector from `x0` to `x1`: a lane line (same stroke, width and centre
    /// line as a horizontal run), exactly as the Ref column draws its half ([`paint_ref_link`]), so
    /// the whole line from the pill to the node is one width at every zoom.
    fn connector(&mut self, color: Hsla, x0: f32, x1: f32) {
        if x1 > x0 {
            let y = connector_y();
            self.line(color, (x0, y), (x1, y), lane_w(), true);
        }
    }

    /// A horizontal run from `x0` to `x1` at `y`, solid or dashed, minus the row's node circle and the
    /// lone corners' curves, split where its owner changes ([`run_owners`]). Only collected (in the runs
    /// pass, see [`paint_row`]): [`Ctx::flush_runs`] joins and draws them under everything else.
    fn hrun(&mut self, color: Hsla, (x0, x1): (f32, f32), y: f32, dash: bool) {
        if !self.runs_pass {
            return;
        }
        let mut pieces = clip_run(x0, x1, self.hole);
        for f in &self.fillets {
            pieces = pieces
                .into_iter()
                .flat_map(|(a, b)| clip_run(a, b, Some(*f)))
                .collect();
        }
        for (a, b) in pieces {
            let mut cuts = vec![a];
            for &(o0, o1, _) in &self.owners {
                for x in [o0, o1] {
                    if x > a && x < b {
                        cuts.push(x);
                    }
                }
            }
            cuts.push(b);
            cuts.sort_by(f32::total_cmp);
            cuts.dedup();
            // An end where the run was clipped (the node, a curve) stays exactly there.
            let open = |x: f32| !((x == a || x == b) && x != x0 && x != x1);
            for w in cuts.windows(2) {
                let (p, q) = (w[0], w[1]);
                self.runs.push(RunPiece {
                    p,
                    q,
                    y,
                    color: owner_at(&self.owners, (p + q) / 2.0, color),
                    dash,
                    p_open: open(p),
                    q_open: open(q),
                });
            }
        }
    }

    /// Draws the runs collected by [`Ctx::hrun`]. Solid pieces of one colour meeting end to end (at a
    /// cell's edge) are joined into one line, so no seam and no doubled edge shows where they meet.
    /// Where the owner changes (a curve's tangent point on the run, [`run_owners`]) the outer piece
    /// starts exactly at that point and never reaches back before it; the inner piece runs on a little
    /// past it, outwards, and the outer piece is drawn after, over that overlap, so the joint has no
    /// seam and no foreign colour.
    fn flush_runs(&mut self) {
        let mut pieces = std::mem::take(&mut self.runs);
        for r in pieces.iter().filter(|r| r.dash) {
            self.dashes(dim(r.color), (r.p, r.y), (r.q, r.y));
        }
        pieces.retain(|r| !r.dash);
        pieces.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.p.total_cmp(&b.p)));
        let mut joined: Vec<RunPiece> = Vec::new();
        for r in pieces {
            match joined.last_mut() {
                Some(l)
                    if l.color == r.color
                        && l.y == r.y
                        && l.q_open
                        && r.p_open
                        && (r.p - l.q).abs() < 1e-3 =>
                {
                    l.q = l.q.max(r.q);
                    l.q_open = r.q_open;
                }
                _ => joined.push(r),
            }
        }
        // A whole pixel and more, so under the outer piece's anti-aliased first pixel there is the inner
        // colour, never the background (a dark notch at the colour change).
        let seam = 1.5 * live_factor();
        let cuts: Vec<f32> = self.owners.iter().flat_map(|o| [o.0, o.1]).collect();
        let node = self.node_x;
        // Runs on past `x` in the direction `dir` (+1 right, -1 left): only at an owner change, and only
        // away from the commit (the inner piece, under the next one).
        let runs_on = |x: f32, open: bool, dir: f32| {
            open && cuts.contains(&x) && node.is_some_and(|n| (x - n) * dir > 0.0)
        };
        if let Some(n) = node {
            joined.sort_by(|s, t| {
                let d = |r: &RunPiece| ((r.p + r.q) / 2.0 - n).abs();
                d(s).total_cmp(&d(t))
            });
        }
        for r in joined {
            let p = if runs_on(r.p, r.p_open, -1.0) {
                r.p - seam
            } else {
                r.p
            };
            let q = if runs_on(r.q, r.q_open, 1.0) {
                r.q + seam
            } else {
                r.q
            };
            self.segment(r.color, (p, r.y), (q, r.y));
        }
    }

    /// A corner: a vertical arm, a quarter-circle fillet, a horizontal arm, all in `color` and
    /// all `lane_w()` wide; `dash` says which arm is dashed (see [`elbow_geom`]).
    fn elbow(&mut self, color: Hsla, e: &ElbowGeom, (dash_v, dash_h): (bool, bool)) {
        if self.runs_pass {
            return;
        }
        #[cfg(debug_assertions)]
        note_corner(self.row, e.arc_end.0 - e.arc_start.0);
        if !dash_v && !dash_h {
            let v_far = if color.a < 0.999 {
                e.v_far
            } else {
                past_edge(e.v_far, e.arc_start)
            };
            #[cfg(debug_assertions)]
            self.note_vertical(v_far, e.arc_start);
            // one stroked path: no joint to double-draw
            self.stroke(color, lane_w(), |pb, m| {
                pb.move_to(m(v_far));
                pb.line_to(m(e.v_far));
                pb.line_to(m(e.arc_start));
                pb.cubic_bezier_to(m(e.arc_end), m(e.c1), m(e.c2));
                pb.line_to(m(e.h_far));
            });
        } else {
            let pend = dim(color);
            if dash_v {
                self.dashes(pend, e.arc_start, e.v_far);
            } else {
                self.segment(color, e.arc_start, e.v_far);
            }
            if dash_h {
                self.dashes(pend, e.arc_end, e.h_far);
            } else {
                self.segment(color, e.arc_end, e.h_far);
            }
            self.stroke(color, lane_w(), |pb, m| {
                pb.move_to(m(e.arc_start));
                pb.cubic_bezier_to(m(e.arc_end), m(e.c1), m(e.c2));
            });
        }
    }
}

/// The pieces of a junction cell's corner: the vertical arm from the cell's top or bottom edge
/// (`v_far`) to where the fillet starts (`arc_start`), the fillet (a cubic to `arc_end`), the
/// horizontal arm from there to the cell's side edge (`h_far`). The pieces join end to end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ElbowGeom {
    pub v_far: P,
    pub arc_start: P,
    pub c1: P,
    pub c2: P,
    pub arc_end: P,
    pub h_far: P,
}

/// `center` is the cell's centre, `cell` its origin and size, `(sx, sy)` the direction the arms point,
/// `rr` the fillet's radius. A fillet wider than half the cell ends past the cell's side edge: the
/// horizontal arm is then empty and the curve runs on into the neighbouring cell (see [`fillet_span`]).
pub(super) fn elbow_geom(center: P, cell: (P, P), (sx, sy): P, rr: f32) -> ElbowGeom {
    let (cx, cy) = center;
    let ((x0, y0), (cw, ch)) = cell;
    let arc_start = (cx, cy + sy * rr);
    let arc_end = (cx + sx * rr, cy);
    let k = 0.5523 * rr;
    ElbowGeom {
        v_far: (cx, if sy > 0.0 { y0 + ch } else { y0 }),
        arc_start,
        c1: (arc_start.0, arc_start.1 - sy * k),
        c2: (arc_end.0 - sx * k, arc_end.1),
        arc_end,
        h_far: (
            if sx > 0.0 {
                (x0 + cw).max(arc_end.0)
            } else {
                x0.min(arc_end.0)
            },
            cy,
        ),
    }
}

/// One corner of a row: where an edge of the row's commit turns between the commit's run and another
/// lane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Corner {
    /// The cell index.
    pub c: usize,
    /// The direction of its horizontal arm (towards the commit).
    pub sx: f32,
    /// Its radius.
    pub rr: f32,
    /// A junction another run of the row passes straight over (`BranchOutCrossed`, `MergeInCrossed`):
    /// that run goes on under the curve instead of stopping at it.
    pub crossed: bool,
}

/// A fork corner's curve (radius `rr` over the small fillet) leaves the run at its tangent point; its
/// stroke goes on a pixel and a half along the run towards the commit (`sx`), over the run of its own
/// colour there, so the tangent point's pixel is the curve's colour whole: the run piece of the next
/// lane, which starts exactly at that point under the curve, never shows through its anti-aliased end.
/// It stops at the node circle's span (`hole`).
pub(super) fn lead_in(e: &mut ElbowGeom, sx: f32, rr: f32, hole: Option<(f32, f32)>) {
    if rr <= corner_r() + 1e-3 {
        return;
    }
    let mut x = e.arc_end.0 + sx * 1.5 * live_factor();
    if let Some((h0, h1)) = hole {
        x = if sx > 0.0 { x.min(h0) } else { x.max(h1) };
    }
    e.h_far.0 = if sx > 0.0 {
        e.h_far.0.max(x)
    } else {
        e.h_far.0.min(x)
    };
}

/// The corner cells of a row whose commit is at cell `node_ix`. A corner whose arm meets a run (the
/// neighbour on that side is a horizontal connector: an edge from the row's commit) is a fork corner
/// ([`fork_corner_r`]); any other keeps the small fillet. A crossed junction curves the same way, towards
/// the commit.
pub(super) fn corners(cells: &[TreeCell], node_ix: usize) -> Vec<Corner> {
    cells
        .iter()
        .enumerate()
        .filter_map(|(c, cell)| {
            let (sx, crossed) = match cell.part {
                TreePart::BranchOutLeft
                | TreePart::BranchOutRight
                | TreePart::MergeInLeft
                | TreePart::MergeInRight => {
                    (if cell.part.sides().right { 1.0 } else { -1.0 }, false)
                }
                TreePart::BranchOutCrossed | TreePart::MergeInCrossed if c != node_ix => {
                    (if node_ix > c { 1.0 } else { -1.0 }, true)
                }
                _ => return None,
            };
            let next = if sx > 0.0 {
                cells.get(c + 1)
            } else {
                c.checked_sub(1).and_then(|n| cells.get(n))
            };
            let fork = next.is_some_and(|n| n.part == TreePart::Horizontal);
            Some(Corner {
                c,
                sx,
                rr: if fork { fork_corner_r() } else { corner_r() },
                crossed,
            })
        })
        .collect()
}

/// Who owns each stretch of a row's runs (x spans in row pixels, and the colour). A run several edges of
/// the commit share is one line, and at each corner along it an edge curves in or out: past that point
/// (towards the commit) the line belongs to that corner's lane, not to the edges further out that only
/// ran through it. So the stretch from the commit to the nearest corner takes that corner's colour, the
/// stretch from there to the next corner the next one's, and so on outwards on each side. Each colour
/// changes exactly at its curve's tangent point on the run (the lane's centre less the radius, towards
/// the commit): under the arc the straight run is the next lane's, which passes there; before the
/// tangent point no outer colour shows ([`Ctx::hrun`] draws the outer piece on top, from that point).
pub(super) fn run_owners(
    cells: &[TreeCell],
    corners: &[Corner],
    node_ix: usize,
    pal: &Palette,
) -> Vec<(f32, f32, Hsla)> {
    let node_x = node_ix as f32 * cw() + cw() / 2.0;
    let mut out = Vec::new();
    for side in [1.0f32, -1.0] {
        // The corners on this side of the commit, nearest first.
        let mut here: Vec<&Corner> = corners
            .iter()
            .filter(|k| (k.c as f32 - node_ix as f32) * side > 0.0)
            .collect();
        here.sort_by_key(|k| k.c.abs_diff(node_ix));
        let mut from = node_x;
        for k in here {
            let lane_x = k.c as f32 * cw() + cw() / 2.0;
            // The curve's tangent point on the run: the lane's centre less the radius, towards the
            // commit.
            let meet = lane_x + k.sx * k.rr;
            let color = pal.color(cells[k.c].color);
            out.push((from.min(meet), from.max(meet), color));
            from = meet;
        }
    }
    out
}

/// The colour of a run at `x`: its owner in `owners` (see [`run_owners`]), else `fallback`.
pub(super) fn owner_at(owners: &[(f32, f32, Hsla)], x: f32, fallback: Hsla) -> Hsla {
    owners
        .iter()
        .find(|(a, b, _)| x >= *a && x < *b)
        .map_or(fallback, |o| o.2)
}

/// The x span (in row pixels) a corner of cell `c` with radius `rr` curves through outside its cell, on
/// its arm's side `sx`; `None` when the curve stays inside the cell.
pub(super) fn fillet_span(c: usize, sx: f32, rr: f32) -> Option<(f32, f32)> {
    let x0 = c as f32 * cw();
    let end = x0 + cw() / 2.0 + sx * rr;
    if sx > 0.0 {
        (end > x0 + cw()).then_some((x0 + cw(), end))
    } else {
        (end < x0).then_some((end, x0))
    }
}

#[cfg(debug_assertions)]
thread_local! {
    /// The corners drawn since the last [`take_drawn_corners`]: (row index, radius).
    static CORNERS: std::cell::RefCell<Vec<(usize, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(debug_assertions)]
fn note_corner(row: usize, r: f32) {
    CORNERS.with(|c| c.borrow_mut().push((row, r.abs())));
}

#[cfg(debug_assertions)]
thread_local! {
    /// The commit nodes drawn since the last [`take_drawn_nodes`]: (row index, circles, colour).
    static NODES: std::cell::RefCell<Vec<(usize, Vec<Mark>, Hsla)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(debug_assertions)]
fn note_node(row: usize, marks: Vec<Mark>, color: Hsla) {
    NODES.with(|n| n.borrow_mut().push((row, marks, color)));
}

/// The commit, ref and merge nodes painted since the last call: (row index, its circles, the lane
/// colour they were filled or stroked with), for the tests.
#[cfg(debug_assertions)]
pub fn take_drawn_nodes() -> Vec<(usize, Vec<Mark>, Hsla)> {
    NODES.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// The corners of the graph painted since the last call: (row index, radius in pixels), for the tests.
#[cfg(debug_assertions)]
pub fn take_drawn_corners() -> Vec<(usize, f32)> {
    CORNERS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// One solid vertical piece of a lane as it shows on screen: its window x and the y span it covers,
/// both in window pixels, already cut to the content mask it was painted under.
#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneSpan {
    pub row: usize,
    pub x: f32,
    pub top: f32,
    pub bottom: f32,
}

#[cfg(debug_assertions)]
thread_local! {
    static LANE_SPANS: std::cell::RefCell<Vec<LaneSpan>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The solid vertical lane pieces painted since the last call (see [`LaneSpan`]), for the tests.
#[cfg(debug_assertions)]
pub fn take_drawn_lane_spans() -> Vec<LaneSpan> {
    LANE_SPANS.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// How far a solid vertical lane piece that ends on its row's top or bottom edge goes on past it, into
/// the neighbouring row's box (the graph cell paints [`OVERLAP`] beyond the row on each side).
///
/// Each row paints its lanes inside its own box, and the boxes' edges reach the screen through the
/// layout's and the scroll's own roundings: at some scroll offsets and display scales two rows left a
/// device pixel between them that neither painted, a thin break across every lane. With each piece
/// running a little into the next row, the two rows' pieces overlap and no rounding can open a gap.
/// Only opaque solid pieces go on: a translucent one would show the overlap darker, and the dashes of a
/// pending lane have gaps anyway.
pub const OVERLAP: f32 = 1.0;

/// `p`, moved [`OVERLAP`] past the row's edge when it ends a vertical piece from `other` on that edge.
fn past_edge(p: P, other: P) -> P {
    if (p.0 - other.0).abs() > 1e-3 {
        return p;
    }
    let over = OVERLAP;
    if p.1.abs() < 1e-3 && other.1 > p.1 {
        (p.0, -over)
    } else if (p.1 - ch()).abs() < 1e-3 && other.1 < p.1 {
        (p.0, ch() + over)
    } else {
        p
    }
}

/// The parts of the run `x0..x1` outside `hole` (the node circle's x span).
pub(super) fn clip_run(x0: f32, x1: f32, hole: Option<(f32, f32)>) -> Vec<(f32, f32)> {
    let Some((h0, h1)) = hole else {
        return vec![(x0, x1)];
    };
    let mut out = Vec::new();
    if x0 < h0.min(x1) {
        out.push((x0, h0.min(x1)));
    }
    if x1 > h1.max(x0) {
        out.push((h1.max(x0), x1));
    }
    out
}

/// A crossing's horizontal run, in two pieces that end inside the vertical lane's stroke (a quarter
/// of the stroke in), so the run passes under the lane with no gap and no colour bleed: the lane
/// is painted after it, in its own colour.
pub(super) fn crossing_run(x0: f32, cx: f32, x1: f32) -> [(f32, f32); 2] {
    let tuck = lane_w() / 4.0;
    [(x0, cx - tuck), (cx + tuck, x1)]
}

fn dim(c: Hsla) -> Hsla {
    c.opacity(0.62)
}

/// Colours of the horizontal runs on each side of a cell (they belong to the lane being forked or
/// merged, not to the cell's own lane).
type Runs = (Hsla, Hsla);

fn paint_cell(ctx: &mut Ctx, cell: &TreeCell, x0: f32, color: Hsla, (left, right): Runs) {
    let (cw, ch) = (cw(), ch());
    let y0 = 0.0;
    let (cx, cy) = (x0 + cw / 2.0, y0 + ch / 2.0);
    let d = cell.dashed;
    let pend = dim(color);
    let vert_dashed = d.up || d.down;

    let seg = |ctx: &mut Ctx, a: P, b: P, dash: bool| {
        if dash {
            ctx.dashes(pend, a, b);
        } else {
            ctx.segment(color, a, b);
        }
    };
    // A full-width run under a lane or corner: each half in its own side's colour, painted first
    // so the vertical goes on top in its own colour.
    let pass_under = |ctx: &mut Ctx| {
        let dash = d.left || d.right;
        let [l, r] = crossing_run(x0, cx, x0 + cw);
        ctx.hrun(left, l, cy, dash);
        ctx.hrun(right, r, cy, dash);
    };

    match cell.part {
        TreePart::Empty => {}
        TreePart::Vertical => seg(ctx, (cx, y0), (cx, y0 + ch), vert_dashed),
        TreePart::Horizontal => ctx.hrun(color, (x0, x0 + cw), cy, d.left || d.right),
        TreePart::Crossing => {
            pass_under(ctx);
            seg(ctx, (cx, y0), (cx, y0 + ch), vert_dashed);
        }
        TreePart::BranchOutCrossed | TreePart::MergeInCrossed => {
            // The run another edge passes over goes on straight, under the curve; this lane curves
            // into it towards the commit (`ctx.crossed_sx`), as a lone corner does. No lane crosses the
            // run here, so it is one piece with no tuck under a vertical.
            let dash = d.left || d.right;
            ctx.hrun(left, (x0, cx), cy, dash);
            ctx.hrun(right, (cx, x0 + cw), cy, dash);
            let down = cell.part == TreePart::BranchOutCrossed;
            let sy = if down { 1.0 } else { -1.0 };
            let mut e = elbow_geom(
                (cx, cy),
                ((x0, y0), (cw, ch)),
                (ctx.crossed_sx, sy),
                ctx.corner,
            );
            lead_in(&mut e, ctx.crossed_sx, ctx.corner, ctx.hole);
            ctx.elbow(color, &e, (if down { d.down } else { d.up }, false));
        }
        TreePart::BranchOutLeft
        | TreePart::BranchOutRight
        | TreePart::MergeInLeft
        | TreePart::MergeInRight => {
            let s: Sides = cell.part.sides();
            let sx = if s.right { 1.0 } else { -1.0 };
            let sy = if s.down { 1.0 } else { -1.0 };
            let mut e = elbow_geom((cx, cy), ((x0, y0), (cw, ch)), (sx, sy), ctx.corner);
            lead_in(&mut e, sx, ctx.corner, ctx.hole);
            let dv = d.up || d.down;
            let dh = d.left || d.right;
            ctx.elbow(color, &e, (dv, dh));
        }
        TreePart::Node { kind, sides } => {
            let r = node_radius(kind, ctx.look);
            let rhw = ring_hw();
            let stop = r - rhw * 0.5;
            if sides.up {
                seg(ctx, (cx, y0), (cx, cy - stop), d.up);
            }
            if sides.down {
                seg(ctx, (cx, cy + stop), (cx, y0 + ch), d.down);
            }
            // The arms take the colour of the run they start (the branch being forked or merged).
            if sides.left {
                ctx.hrun(left, (x0, cx - stop), cy, d.left);
            }
            if sides.right {
                ctx.hrun(right, (cx + stop, x0 + cw), cy, d.right);
            }
            match kind {
                NodeKind::Commit | NodeKind::Ref | NodeKind::Merge => {
                    #[cfg(debug_assertions)]
                    if !ctx.runs_pass {
                        note_node(ctx.row, node_marks(kind, ctx.look), color);
                    }
                    for mark in node_marks(kind, ctx.look) {
                        match mark {
                            Mark::Ring { r, half_w } => ctx.ring(color, (cx, cy), r, half_w),
                            Mark::Disc { r } => ctx.disc(color, (cx, cy), r),
                        }
                    }
                }
                NodeKind::Wip => {
                    let step = std::f32::consts::TAU / 8.0;
                    let half = step * 0.55 / 2.0;
                    for k in 0..8 {
                        let mid = std::f32::consts::FRAC_PI_2 + step * k as f32;
                        ctx.ring_arc(pend, (cx, cy), r - rhw, rhw, mid - half, mid + half);
                    }
                }
                NodeKind::Stash => {
                    let h = r - rhw;
                    let c = [
                        (cx - h, cy - h),
                        (cx + h, cy - h),
                        (cx + h, cy + h),
                        (cx - h, cy + h),
                    ];
                    ctx.stroke(color, rhw * 2.0, |pb, m| {
                        pb.move_to(m(c[0]));
                        pb.line_to(m(c[1]));
                        pb.line_to(m(c[2]));
                        pb.line_to(m(c[3]));
                        pb.close();
                    });
                }
            }
        }
    }
}

/// The Ref column's half of the ref-to-commit connector: from the pill to the column's right edge,
/// across `bounds` (whose top is the row's top), stroked as the Graph column's half is.
pub fn paint_ref_link(window: &mut Window, bounds: Bounds<Pixels>, color: Hsla) {
    let mut ctx = Ctx {
        ox: bounds.origin.x.as_f32(),
        oy: bounds.origin.y.as_f32(),
        phase_y: 0.0,
        hole: None,
        fillets: Vec::new(),
        corner: corner_r(),
        owners: Vec::new(),
        crossed_sx: 1.0,
        node_x: None,
        runs_pass: false,
        runs: Vec::new(),
        in_dash: false,
        #[cfg(debug_assertions)]
        row: 0,
        look: NodeLook::DOTS,
        window,
    };
    ctx.connector(color, 0.0, bounds.size.width.as_f32());
}

/// Paints one row's graph into `bounds` (clipped by the caller's overflow). With `connector`, the
/// ref-to-commit connector is laid after the cells: a lane-wide line in the node's lane colour from
/// the left edge (where the Ref column's pill ends) to the node, as `draw_ref_connector` does.
pub(super) fn paint_row(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    row: &GraphRow,
    row_index: usize,
    connector: bool,
    look: impl Into<NodeLook>,
    pal: &Palette,
) {
    crate::open_trace::mark(crate::open_trace::Mark::GraphDrawn);
    let look = look.into();
    let mut ctx = Ctx {
        ox: bounds.origin.x.as_f32() + pad_x(),
        oy: bounds.origin.y.as_f32(),
        phase_y: row_index as f32 * ch(),
        hole: None,
        fillets: Vec::new(),
        corner: corner_r(),
        owners: Vec::new(),
        crossed_sx: 1.0,
        node_x: None,
        runs_pass: false,
        runs: Vec::new(),
        in_dash: false,
        #[cfg(debug_assertions)]
        row: row_index,
        look,
        window,
    };
    let node_ix = row.lane * 2;
    let corners = corners(&row.cells, node_ix);
    // Only a lone corner's curve replaces the run beside it; a crossed junction's run goes on under it.
    ctx.fillets = corners
        .iter()
        .filter(|k| !k.crossed)
        .filter_map(|k| fillet_span(k.c, k.sx, k.rr))
        .collect();
    ctx.owners = run_owners(&row.cells, &corners, node_ix, pal);
    ctx.node_x = Some(node_ix as f32 * cw() + cw() / 2.0);
    // The ref-to-commit line, laid after the cells: it is one constant-width line in the node's colour
    // that the lanes crossing it interrupt, never thicken or tint.
    let mut link: Option<(Hsla, Vec<(f32, f32)>)> = None;
    if let Some(cell) = row.cells.get(node_ix) {
        if let TreePart::Node { kind, .. } = cell.part {
            let r = node_radius(kind, look);
            let cx = node_ix as f32 * cw() + cw() / 2.0;
            ctx.hole = Some((cx - r + ring_hw() * 0.5, cx + r - ring_hw() * 0.5));
            if connector {
                let end = cx - r + ring_hw();
                if end > -pad_x() {
                    link = Some((
                        pal.color(cell.color),
                        connector_spans(&row.cells, node_ix, end),
                    ));
                }
            }
        }
    }
    // Two passes over the cells: the horizontal runs first (collected, then joined and drawn by
    // `flush_runs`), then everything else on top of them (lanes, curves, nodes).
    for runs_pass in [true, false] {
        ctx.runs_pass = runs_pass;
        for (c, cell) in row.cells.iter().enumerate() {
            if cell.part == TreePart::Empty {
                continue;
            }
            let x0 = c as f32 * cw();
            if x0 > bounds.size.width.as_f32() - pad_x() {
                break;
            }
            let own = pal.color(cell.color);
            let runs = run_colors(&row.cells, c, pal);
            let corner = corners.iter().find(|k| k.c == c);
            ctx.corner = corner.map_or(corner_r(), |k| k.rr);
            ctx.crossed_sx = corner.map_or(1.0, |k| k.sx);
            paint_cell(&mut ctx, cell, x0, own, runs);
        }
        if runs_pass {
            ctx.runs_pass = false;
            ctx.flush_runs();
        }
    }
    if let Some((color, spans)) = link {
        // Where a fork corner curves, the curve shows: the straight connector leaves it.
        let mut spans = spans;
        for f in &ctx.fillets {
            spans = spans
                .into_iter()
                .flat_map(|(a, b)| clip_run(a, b, Some(*f)))
                .collect();
        }
        for (a, b) in spans {
            ctx.connector(color, a, b);
        }
    }
}

/// The pieces of the ref-to-commit line from the column's left edge to `end`: broken only where another
/// lane's vertical stroke crosses it (a gap as wide as that stroke), so what is painted is the same one
/// pixel row, at every point, with nothing else laid over it. Fork and merge arms of the node's own row
/// are horizontal, run under the line and do not interrupt it.
pub(super) fn connector_spans(cells: &[TreeCell], node_ix: usize, end: f32) -> Vec<(f32, f32)> {
    let half = lane_w() / 2.0;
    let mut gaps: Vec<(f32, f32)> = Vec::new();
    for (c, cell) in cells.iter().enumerate().take(node_ix) {
        let s = cell.part.sides();
        if s.up || s.down {
            let x = c as f32 * cw() + cw() / 2.0;
            gaps.push((x - half, x + half));
        }
    }
    let mut spans = Vec::new();
    let mut from = -pad_x();
    for (g0, g1) in gaps {
        if g0 > from {
            spans.push((from, g0.min(end)));
        }
        from = from.max(g1);
    }
    if from < end {
        spans.push((from, end));
    }
    spans.retain(|(a, b)| b > a);
    spans
}

/// Colours of the runs on each side of cell `c`: those of the neighbouring connector cells, which
/// carry the colour of the lane being forked or merged.
fn run_colors(cells: &[TreeCell], c: usize, pal: &Palette) -> Runs {
    let own = pal.color(cells[c].color);
    let side = |n: Option<&TreeCell>| match n {
        Some(n) if n.part == TreePart::Horizontal => pal.color(n.color),
        _ => own,
    };
    (
        side(c.checked_sub(1).and_then(|i| cells.get(i))),
        side(cells.get(c + 1)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(part: TreePart) -> TreeCell {
        TreeCell::new(part, ColorRef::Lane(1))
    }

    /// A row with the commit on lane 2 (cell 4) and other lanes' verticals at lanes 0 and 1.
    fn crossed_row() -> GraphRow {
        let node = TreePart::Node {
            kind: NodeKind::Ref,
            sides: Sides::VERTICAL,
        };
        GraphRow {
            cells: vec![
                cell(TreePart::Vertical),
                cell(TreePart::Empty),
                cell(TreePart::Vertical),
                cell(TreePart::Empty),
                cell(node),
            ],
            lane: 2,
            color: ColorRef::Lane(1),
        }
    }

    #[test]
    fn the_connector_is_interrupted_only_where_a_lane_crosses_it() {
        let row = crossed_row();
        let end = 4.0 * CW + CW / 2.0 - node_r() + ring_hw();
        let spans = connector_spans(&row.cells, 4, end);
        assert_eq!(spans.len(), 3, "{spans:?}");
        // The gaps are the lanes' strokes, centred on their cells.
        let half = lane_w() / 2.0;
        assert!((spans[0].1 - (CW / 2.0 - half)).abs() < 1e-4);
        assert!((spans[1].0 - (CW / 2.0 + half)).abs() < 1e-4);
        assert!((spans[2].1 - end).abs() < 1e-4);
        // A row without crossings is one piece from the edge to the dot.
        let free = connector_spans(&[cell(TreePart::Empty), cell(TreePart::Empty)], 2, 30.0);
        assert_eq!(free, [(-PAD_X, 30.0)]);
    }

    fn palette() -> Palette {
        Palette {
            lanes: Arc::new(vec![Hsla::default(); 4]),
            wip: Hsla::default(),
            stash: Hsla::default(),
        }
    }

    /// Paints `crossed_row` with its connector, and a Ref column half beside it, at the zoom `f`;
    /// returns the lines the window was handed.
    fn painted_lines(cx: &mut gpui_kit::TestAppContext, f: f32) -> Vec<Line> {
        use gpui_kit::{canvas, div, point as pt, size as sz, ParentElement as _, Styled as _};
        crate::zoom::set_factor_for_tests(f);
        let row = crossed_row();
        let pal = palette();
        take_lines();
        let cx = cx.add_empty_window();
        cx.draw(pt(px(0.0), px(0.0)), sz(px(400.0), px(ch())), |_, _| {
            div()
                .flex()
                .size_full()
                .child(
                    canvas(
                        |_, _, _| (),
                        |bounds, _, window, _| paint_ref_link(window, bounds, Hsla::default()),
                    )
                    .w(px(100.0))
                    .h_full(),
                )
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            paint_row(window, bounds, &row, 0, true, false, &pal)
                        },
                    )
                    .flex_1()
                    .h_full(),
                )
        });
        let lines = take_lines();
        crate::zoom::set_factor_for_tests(1.0);
        lines
    }

    /// The owner's rule: the line from the pill to the node is exactly as wide as the lane lines it
    /// meets, at every zoom, in the Ref column and in the Graph column, on the lanes' centre line.
    #[gpui_kit::test]
    fn the_ref_connector_is_stroked_as_wide_as_the_lanes_at_every_zoom(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        for f in [1.0, 1.5, 2.0] {
            let lines = painted_lines(cx, f);
            crate::zoom::set_factor_for_tests(f);
            let (lane, y_mid) = (lane_w(), ch() / 2.0);
            crate::zoom::set_factor_for_tests(1.0);
            let lanes: Vec<_> = lines.iter().filter(|l| !l.connector).collect();
            let links: Vec<_> = lines.iter().filter(|l| l.connector).collect();
            assert!(!lanes.is_empty(), "lanes painted at {f}");
            // The Ref column's half plus the Graph column's three pieces.
            assert_eq!(links.len(), 4, "connector pieces at {f}: {links:?}");
            for l in &lanes {
                assert!((l.width - lane).abs() < 1e-4, "lane width at {f}: {l:?}");
            }
            for l in &links {
                assert!(
                    (l.width - lane).abs() < 1e-4,
                    "connector width {} vs lane {lane} at {f}",
                    l.width
                );
                assert_eq!(l.a.1, y_mid, "the row's centre line at {f}");
                assert_eq!(l.b.1, y_mid, "the row's centre line at {f}");
                assert!(l.b.0 > l.a.0);
            }
            // The Ref column's half ends where the Graph column starts.
            assert_eq!((links[0].a.0, links[0].b.0), (0.0, 100.0));
            // Between two Graph pieces there is a gap exactly as wide as a lane's stroke.
            let gap = links[2].a.0 - links[1].b.0;
            assert!((gap - lane).abs() < 1e-3, "{gap} at {f}");
        }
    }

    /// A `kind` node (a commit, the WIP marker) with its lane going up and down, on lane 1 (cell 2).
    fn avatar_row_of(kind: NodeKind) -> GraphRow {
        GraphRow {
            cells: vec![
                cell(TreePart::Vertical),
                cell(TreePart::Empty),
                cell(TreePart::Node {
                    kind,
                    sides: Sides::VERTICAL,
                }),
            ],
            lane: 1,
            color: ColorRef::Lane(1),
        }
    }

    /// The lane lines `paint_row` hands the window for [`avatar_row_of`] with avatars in the nodes, at the
    /// zoom `f`, the row drawn at the window's top left.
    fn avatar_row_lines(cx: &mut gpui_kit::TestAppContext, kind: NodeKind, f: f32) -> Vec<Line> {
        use gpui_kit::{canvas, point as pt, size as sz, Styled as _};
        crate::zoom::set_factor_for_tests(f);
        let (row, pal) = (avatar_row_of(kind), palette());
        take_lines();
        let cx = cx.add_empty_window();
        cx.draw(pt(px(0.0), px(0.0)), sz(px(200.0), px(ch())), |_, _| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint_row(window, bounds, &row, 0, false, true, &pal),
            )
            .size_full()
        });
        let lines = take_lines();
        crate::zoom::set_factor_for_tests(1.0);
        lines
    }

    /// The avatar in a commit circle is 2 px wider than it was (8.5 px node radius) at 100 %, scaled
    /// with the zoom; the circle stays centred on its lane, leaves the row a clear margin above and
    /// below, the lane's line still ends inside its ring, and a plain node keeps its size.
    #[gpui_kit::test]
    fn an_avatar_node_is_a_little_larger_and_still_fits_its_row(cx: &mut gpui_kit::TestAppContext) {
        let picture_at = |r: f32| 2.0 * (r - 2.0 * ring_hw() + 0.5);
        let (_, _, d1) = avatar_circle(&avatar_row_of(NodeKind::Commit), true.into()).unwrap();
        let grew = d1 - picture_at(8.5);
        assert!((2.0..=3.0).contains(&grew), "the picture grew by {grew} px");
        for f in [1.0, 1.5, 2.0] {
            crate::zoom::set_factor_for_tests(f);
            let (x, y, d) = avatar_circle(&avatar_row_of(NodeKind::Commit), true.into()).unwrap();
            let (r, rhw, plain) = (avatar_r(), ring_hw(), node_r());
            let commit_plain = node_radius(NodeKind::Commit, false);
            let (wip_big, wip_plain) = (
                node_radius(NodeKind::Wip, true),
                node_radius(NodeKind::Wip, false),
            );
            let (cw, ch, pad) = (cw(), ch(), pad_x());
            crate::zoom::set_factor_for_tests(1.0);
            // The circle scales exactly; the picture inside it about as much (the ring's width and the
            // half pixel the picture runs under it do not follow the zoom exactly).
            assert!(d > d1 * (f - 0.1), "the picture scales at {f}: {d} vs {d1}");
            assert!(
                (r - AVATAR_NODE_R * f).abs() < 1e-3,
                "the circle scales at {f}"
            );
            assert!(d < 2.0 * r, "the picture sits inside the ring at {f}");
            assert_eq!(
                (x, y),
                (pad + 2.0 * cw + cw / 2.0, ch / 2.0),
                "centred at {f}"
            );
            let margin = (ch - 2.0 * r) / 2.0;
            assert!(margin >= 1.0 * f, "a clear margin at {f}: {margin}");
            assert_eq!(commit_plain, plain, "a plain node at {f}");
            assert!(plain < r);
            // The WIP marker's dashed circle is exactly as wide as an avatar circle (and as a plain
            // node when the avatars are not in the graph).
            assert_eq!(
                wip_big, r,
                "the WIP circle is the avatar circle's size at {f}"
            );
            assert_eq!(wip_plain, plain, "a plain WIP circle at {f}");
            // The lane's two pieces through the node: from the row's edges to inside the ring, for a
            // commit and for the WIP marker (same centre on the lane).
            for kind in [NodeKind::Commit, NodeKind::Wip] {
                let at_node: Vec<Line> = avatar_row_lines(cx, kind, f)
                    .into_iter()
                    .filter(|l| (l.a.0 - x).abs() < 1e-3 && (l.b.0 - x).abs() < 1e-3)
                    .collect();
                assert_eq!(
                    at_node.len(),
                    2,
                    "{kind:?}: the lane above and below at {f}: {at_node:?}"
                );
                for l in &at_node {
                    let (top, bottom) = (l.a.1.min(l.b.1), l.a.1.max(l.b.1));
                    assert!(
                        bottom - top > 0.5,
                        "{kind:?}: a visible piece at {f}: {l:?}"
                    );
                    let inner = if top <= 0.0 { y - bottom } else { top - y };
                    assert!(
                        inner > r - 2.0 * rhw && inner < r,
                        "{kind:?}: the line ends inside the ring at {f}: {inner} vs r {r}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_first_lane_keeps_its_whole_node_inside_the_column() {
        let node_x = PAD_X + CW / 2.0;
        assert!(node_x >= AVATAR_NODE_R + EDGE_PAD, "{node_x}");
    }

    #[test]
    fn a_corner_is_orthogonal_and_its_pieces_join_end_to_end() {
        let (x0, y0) = (18.0, 0.0);
        let c = (x0 + CW / 2.0, y0 + CH / 2.0);
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            let e = elbow_geom(c, ((x0, y0), (CW, CH)), (sx, sy), corner_r());
            // vertical arm on the lane's centre line, from the cell edge to the fillet
            assert_eq!(e.v_far.0, c.0);
            assert_eq!(e.arc_start.0, c.0);
            assert_eq!(e.v_far.1, if sy > 0.0 { y0 + CH } else { y0 });
            // horizontal arm on the row's centre line, from the fillet to the cell edge
            assert_eq!(e.arc_end.1, c.1);
            assert_eq!(e.h_far.1, c.1);
            assert_eq!(e.h_far.0, if sx > 0.0 { x0 + CW } else { x0 });
            // the fillet starts vertical and ends horizontal (a quarter circle, no slant)
            assert_eq!(e.c1.0, e.arc_start.0);
            assert_eq!(e.c2.1, e.arc_end.1);
            // arms have positive length, so nothing overlaps
            assert!((e.v_far.1 - e.arc_start.1) * sy > 0.0);
            assert!((e.h_far.0 - e.arc_end.0) * sx > 0.0);
        }
    }

    #[test]
    fn corner_and_runs_are_as_thick_as_the_lane() {
        // every lane line, run and corner is stroked with lane_w()
        assert_eq!(lane_w(), hw() * 2.0);
        assert!(lane_w() > 1.0 && lane_w() < 3.0);
    }

    #[test]
    fn a_run_stops_at_the_node_circle() {
        let hole = Some((10.0, 28.0));
        assert_eq!(clip_run(18.0, 27.0, hole), vec![]);
        assert_eq!(clip_run(27.0, 36.0, hole), vec![(28.0, 36.0)]);
        assert_eq!(clip_run(0.0, 9.0, hole), vec![(0.0, 9.0)]);
        assert_eq!(clip_run(0.0, 36.0, None), vec![(0.0, 36.0)]);
    }

    #[test]
    fn a_crossing_run_ends_inside_the_lane_stroke_not_past_it() {
        let cx = 22.5;
        let [l, r] = crossing_run(18.0, cx, 27.0);
        assert_eq!((l.0, r.1), (18.0, 27.0));
        // inside the lane's stroke (cx +- lane_w/2) so the vertical, painted after, hides the end
        assert!(l.1 < cx && l.1 > cx - lane_w() / 2.0);
        assert!(r.0 > cx && r.0 < cx + lane_w() / 2.0);
    }

    #[test]
    fn the_ref_connector_is_on_the_lanes_centre_line() {
        // Horizontal runs are stroked at the cell's middle; the connector is one of them.
        assert_eq!(CONNECTOR_Y, CH / 2.0);
        assert_eq!(connector_y(), ch() / 2.0);
    }

    /// The zoom scales the whole picture uniformly: the cell, the lane width, the node and the
    /// connector row all follow it, so a line keeps one width and the Ref column's half still meets
    /// the graph's.
    #[test]
    fn the_graph_geometry_scales_uniformly_with_the_zoom() {
        let at = |f: f32| {
            crate::zoom::set_factor_for_tests(f);
            (
                cw(),
                ch(),
                lane_w(),
                node_r(),
                pad_x(),
                connector_y(),
                ring_hw(),
            )
        };
        let one = at(1.0);
        for f in [1.5, 2.0, 3.0] {
            let z = at(f);
            assert!((z.0 - one.0 * f).abs() <= 0.5, "cell width at {f}");
            assert!((z.1 - one.1 * f).abs() <= 0.5, "cell height at {f}");
            assert!(
                (z.2 - one.2 * f).abs() < 1e-3,
                "lane width at {f}: {} {}",
                z.2,
                one.2
            );
            assert!((z.3 / one.3 - f).abs() < 0.08, "node radius at {f}");
            assert!((z.4 - one.4 * f).abs() <= 1.0, "left pad at {f}");
            assert_eq!(
                z.5,
                z.1 / 2.0,
                "the connector line is the row's middle at {f}"
            );
            assert!((z.6 - one.6 * f).abs() < 1e-3, "ring width at {f}");
        }
        crate::zoom::set_factor_for_tests(1.0);
    }

    /// A fork row: a lane passing through at lane 0, the commit at lane 2 (cell 4) with a run to the left
    /// to the corner at lane 1 (cell 2) that turns down, and a lane passing through at lane 3 (cell 6).
    fn fork_row() -> GraphRow {
        let node = TreePart::Node {
            kind: NodeKind::Commit,
            sides: Sides::new(true, true, true, false),
        };
        GraphRow {
            cells: vec![
                cell(TreePart::Vertical),
                cell(TreePart::Empty),
                cell(TreePart::BranchOutLeft),
                cell(TreePart::Horizontal),
                cell(node),
                cell(TreePart::Empty),
                cell(TreePart::Vertical),
            ],
            lane: 2,
            color: ColorRef::Lane(1),
        }
    }

    /// The corner of an edge leaving a commit is a quarter circle of half the lane spacing (one cell),
    /// capped by half the row's height, so it scales with the zoom and stays inside the commit's row; a
    /// corner that meets no run keeps the small fillet.
    #[test]
    fn a_fork_corner_is_half_the_lane_spacing_and_scales_with_the_zoom() {
        for f in [1.0, 1.5, 2.0] {
            crate::zoom::set_factor_for_tests(f);
            let row = fork_row();
            let found = corners(&row.cells, 4);
            assert_eq!(found.len(), 1, "one corner at {f}: {found:?}");
            let k = found[0];
            assert_eq!(
                (k.c, k.sx, k.crossed),
                (2, 1.0, false),
                "the arm points at the commit"
            );
            let half_lane = 2.0 * cw() / 2.0;
            assert!(
                (k.rr - half_lane.min(ch() / 2.0)).abs() < 1e-4,
                "fork radius {} vs half the lane spacing {half_lane} at {f}",
                k.rr
            );
            assert!(k.rr > 2.0 * corner_r(), "{} vs {} at {f}", k.rr, corner_r());
            assert!(k.rr <= ch() / 2.0, "the curve stays inside its row at {f}");
            // A corner next to no run (an elbow alone) keeps the small fillet.
            let lone = corners(&[cell(TreePart::BranchOutLeft), cell(TreePart::Empty)], 4);
            assert_eq!(lone.len(), 1);
            assert_eq!((lone[0].c, lone[0].rr), (0, corner_r()));
        }
        crate::zoom::set_factor_for_tests(1.0);
        let one = corners(&fork_row().cells, 4)[0].rr;
        assert!((one - CW).abs() < 1e-4, "9 px at 100 %: {one}");
        crate::zoom::set_factor_for_tests(2.0);
        let two = corners(&fork_row().cells, 4)[0].rr;
        crate::zoom::set_factor_for_tests(1.0);
        assert!((two / one - 2.0).abs() < 0.08, "{one} -> {two}");
    }

    /// A fork corner's stroke runs on a pixel and a half past its tangent point, towards the commit, so
    /// the tangent point's pixel is the curve's colour; a small fillet keeps its arm to the cell's edge.
    #[test]
    fn a_fork_curve_runs_on_past_its_tangent_point_towards_the_commit() {
        for f in [1.0, 2.0] {
            crate::zoom::set_factor_for_tests(f);
            let (x0, cw, ch) = (18.0 * f, cw(), ch());
            let c = (x0 + cw / 2.0, ch / 2.0);
            for sx in [1.0f32, -1.0] {
                let rr = fork_corner_r();
                let mut e = elbow_geom(c, ((x0, 0.0), (cw, ch)), (sx, -1.0), rr);
                assert_eq!(e.h_far, e.arc_end, "no arm before the lead-in at {f}");
                lead_in(&mut e, sx, rr, None);
                let past = (e.h_far.0 - e.arc_end.0) * sx;
                assert!((past - 1.5 * f).abs() < 1e-3, "{past} px past at {f}");
                assert_eq!(e.h_far.1, e.arc_end.1, "along the run");
                let small = elbow_geom(c, ((x0, 0.0), (cw, ch)), (sx, -1.0), corner_r());
                let mut kept = small;
                lead_in(&mut kept, sx, corner_r(), None);
                assert_eq!(kept, small, "a small fillet is unchanged");
                // It stops at the node circle.
                let mut near = elbow_geom(c, ((x0, 0.0), (cw, ch)), (sx, -1.0), rr);
                let edge = near.arc_end.0 + sx * 0.5;
                let hole = if sx > 0.0 {
                    (edge, edge + 10.0)
                } else {
                    (edge - 10.0, edge)
                };
                lead_in(&mut near, sx, rr, Some(hole));
                assert_eq!(near.h_far.0, edge, "stops at the node at {f}");
            }
        }
        crate::zoom::set_factor_for_tests(1.0);
    }

    /// Lane colours 0..4 told apart, for the colour-ownership tests.
    fn rainbow() -> Palette {
        let c = |h: f32| Hsla {
            h,
            s: 0.8,
            l: 0.5,
            a: 1.0,
        };
        Palette {
            lanes: Arc::new(vec![c(0.0), c(0.2), c(0.4), c(0.6), c(0.8)]),
            wip: c(0.1),
            stash: c(0.3),
        }
    }

    /// A merge commit at lane 0 (cell 0) on lane colour 0, with three edges sharing one run to the right:
    /// lane 1 (colour 1) merges in from above over the run (a crossed junction), lane 2 (colour 2)
    /// branches out below over the run (crossed), lane 3 (colour 3) merges in from above at the run's end.
    /// The model colours every connector cell with the innermost edge's colour (1), as the terminal UI
    /// draws it.
    fn shared_run_row() -> GraphRow {
        let node = TreePart::Node {
            kind: NodeKind::Merge,
            sides: Sides::new(true, true, false, true),
        };
        let c = |part, n| TreeCell::new(part, ColorRef::Lane(n));
        GraphRow {
            cells: vec![
                c(node, 0),
                c(TreePart::Horizontal, 1),
                c(TreePart::MergeInCrossed, 1),
                c(TreePart::Horizontal, 1),
                c(TreePart::BranchOutCrossed, 2),
                c(TreePart::Horizontal, 1),
                c(TreePart::MergeInRight, 3),
            ],
            lane: 0,
            color: ColorRef::Lane(0),
        }
    }

    /// Past the point where an edge curves into (or out of) a shared run, towards the commit, the line
    /// belongs to that edge's lane: the stretch from the commit to the first curve is lane 1's, from
    /// there to the second lane 2's, then lane 3's, whichever way each edge goes (merging in from above,
    /// branching out below); the colour changes exactly where each curve meets the run. Mirrored on the
    /// left.
    #[test]
    fn a_shared_run_takes_the_colour_of_the_lane_that_curves_in_past_each_junction() {
        let pal = rainbow();
        let row = shared_run_row();
        let found = corners(&row.cells, 0);
        assert_eq!(
            found
                .iter()
                .map(|k| (k.c, k.sx, k.crossed))
                .collect::<Vec<_>>(),
            vec![(2, -1.0, true), (4, -1.0, true), (6, -1.0, false)],
            "every junction curves towards the commit"
        );
        for k in &found {
            assert_eq!(k.rr, fork_corner_r(), "cell {}: a fork corner", k.c);
        }
        let owners = run_owners(&row.cells, &found, 0, &pal);
        let lane_x = |c: usize| c as f32 * cw() + cw() / 2.0;
        let meet = |c: usize| lane_x(c) - fork_corner_r();
        let col = |n: usize| pal.lanes[n];
        assert_eq!(
            owners,
            vec![
                (lane_x(0), meet(2), col(1)),
                (meet(2), meet(4), col(2)),
                (meet(4), meet(6), col(3)),
            ]
        );
        // The colour changes exactly at each curve's tangent point: before it (towards the commit) the
        // curve's lane, from it on (under the arc) the next lane's run.
        let fallback = col(4);
        for (c, n) in [(2usize, 1usize), (4, 2), (6, 3)] {
            assert_eq!(
                owner_at(&owners, meet(c) - 0.5, fallback),
                col(n),
                "before {c}"
            );
        }
        assert_eq!(owner_at(&owners, meet(2) + 0.5, fallback), col(2));
        assert_eq!(owner_at(&owners, meet(4) + 0.5, fallback), col(3));
        // The mirror: the commit at lane 3, the same edges on its left.
        let mut cells = row.cells.clone();
        cells.reverse();
        for c in &mut cells {
            if c.part == TreePart::MergeInRight {
                c.part = TreePart::MergeInLeft;
            }
        }
        let found = corners(&cells, 6);
        let owners = run_owners(&cells, &found, 6, &pal);
        let meet_l = |c: usize| lane_x(c) + fork_corner_r();
        assert_eq!(
            owners,
            vec![
                (meet_l(4), lane_x(6), col(1)),
                (meet_l(2), meet_l(4), col(2)),
                (meet_l(0), meet_l(2), col(3)),
            ]
        );
    }

    /// Painted: each piece of the shared run is stroked in its owner's colour (no straight piece in the
    /// model's single colour reaches past a curve), and every junction draws a curve of the fork radius.
    #[gpui_kit::test]
    fn the_shared_run_is_painted_in_its_owners_colours(cx: &mut gpui_kit::TestAppContext) {
        let right = shared_run_row();
        let mut left = right.clone();
        left.cells.reverse();
        for c in &mut left.cells {
            if c.part == TreePart::MergeInRight {
                c.part = TreePart::MergeInLeft;
            }
            if let TreePart::Node { kind, .. } = c.part {
                c.part = TreePart::Node {
                    kind,
                    sides: Sides::new(true, true, true, false),
                };
            }
        }
        left.lane = 3;
        check_shared_run(cx, right, 0);
        check_shared_run(cx, left, 6);
    }

    /// Paints `row` (its commit at cell `node_ix`) and checks its runs against [`run_owners`].
    fn check_shared_run(cx: &mut gpui_kit::TestAppContext, row: GraphRow, node_ix: usize) {
        use gpui_kit::{canvas, point as pt, size as sz, Styled as _};
        let pal = rainbow();
        let cells = row.cells.clone();
        let found = corners(&cells, node_ix);
        let owners = run_owners(&cells, &found, node_ix, &pal);
        take_colored_lines();
        #[cfg(debug_assertions)]
        take_drawn_corners();
        let cx = cx.add_empty_window();
        let p2 = pal.clone();
        cx.draw(pt(px(0.0), px(0.0)), sz(px(200.0), px(ch())), |_, _| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint_row(window, bounds, &row, 0, false, true, &p2),
            )
            .size_full()
        });
        let lines = take_colored_lines();
        #[cfg(debug_assertions)]
        {
            let drawn = take_drawn_corners();
            assert_eq!(drawn.len(), 3, "a curve at every junction: {drawn:?}");
            for (_, r) in drawn {
                assert!((r - fork_corner_r()).abs() < 1e-3);
            }
        }
        let (y, ox) = (ch() / 2.0, pad_x());
        // The run pieces in the order they were drawn.
        let runs: Vec<_> = lines
            .iter()
            .filter(|(l, _)| l.a.1 == y && l.b.1 == y && (l.b.0 - l.a.0).abs() > 0.01)
            .collect();
        assert!(runs.len() >= 3, "{runs:?}");
        for (l, color) in &runs {
            let mid = (l.a.0 + l.b.0) / 2.0 - ox;
            let want = owner_at(&owners, mid, pal.lanes[4]);
            assert_eq!(*color, want, "run piece {l:?}");
        }
        // At each curve's tangent point the colour changes: the outer (next) piece starts exactly there
        // and never reaches back before it, towards the commit; the inner piece may run a little past
        // it, but only under the outer piece, drawn after it.
        let node_x = ox + node_ix as f32 * cw() + cw() / 2.0;
        for k in &found {
            let lane = ox + k.c as f32 * cw() + cw() / 2.0;
            let meet = lane + k.sx * k.rr;
            // `towards`: the direction from the tangent point to the commit.
            let towards = if node_x < meet { -1.0 } else { 1.0 };
            let inner = pal.color(cells[k.c].color);
            for (i, (l, c)) in runs.iter().enumerate() {
                let (lo, hi) = (l.a.0.min(l.b.0), l.a.0.max(l.b.0));
                let reach = if towards < 0.0 { meet - lo } else { hi - meet };
                let away = if towards < 0.0 { hi - meet } else { meet - lo };
                if *c != inner && away > 1e-3 {
                    // A piece of another colour on the outer side of the tangent point.
                    assert!(
                        reach <= 1e-3,
                        "a {c:?} piece {lo}..{hi} reaches {reach} px before the curve of cell {} \
                         (tangent point {meet})",
                        k.c
                    );
                }
                if *c == inner && away > 1e-3 && reach > 1e-3 {
                    // The inner piece's overlap past the tangent point: some piece of the outer colour
                    // drawn later covers it.
                    let covered = runs[i + 1..].iter().any(|(m, mc)| {
                        *mc != inner
                            && m.a.0.min(m.b.0) <= meet + 1e-3
                            && m.a.0.max(m.b.0) >= meet - 1e-3
                    });
                    assert!(
                        covered,
                        "the inner piece {lo}..{hi} overlaps past the tangent point {meet} of cell {} \
                         and nothing is drawn over it",
                        k.c
                    );
                }
            }
        }
        // One colour's stretch is one line: no two pieces of it meet or overlap (a doubled joint shows
        // as a seam).
        for (i, (l, c)) in runs.iter().enumerate() {
            for (m, mc) in &runs[i + 1..] {
                if c == mc {
                    let (lo, hi) = (l.a.0.min(l.b.0), l.a.0.max(l.b.0));
                    let (mlo, mhi) = (m.a.0.min(m.b.0), m.a.0.max(m.b.0));
                    assert!(
                        hi < mlo - 1e-3 || mhi < lo - 1e-3,
                        "two {c:?} pieces meet: {lo}..{hi} and {mlo}..{mhi}"
                    );
                }
            }
        }
        // Every owner's stretch is painted.
        for &(a, b, color) in &owners {
            let (a, b) = (a + ox, b + ox);
            assert!(
                runs.iter()
                    .any(|(l, c)| *c == color && l.a.0.min(l.b.0) < b && l.a.0.max(l.b.0) > a),
                "the stretch {a}..{b} is painted in its colour"
            );
        }
    }

    /// The filled merge dot (the default merge look, with or without the avatars in the graph) is
    /// larger than the plain small circle, smaller than an avatar circle, scaling with the zoom; a merge
    /// avatar without the avatars in the graph is that dot too.
    #[test]
    fn a_merge_is_a_filled_dot_between_the_small_and_the_large_circles() {
        let one = merge_r();
        for f in [1.0, 2.0] {
            crate::zoom::set_factor_for_tests(f);
            for look in [
                NodeLook::DOTS,
                NodeLook::new(true, MergeLook::Dot),
                NodeLook::new(false, MergeLook::Avatar),
            ] {
                let r = merge_r();
                assert_eq!(
                    node_marks(NodeKind::Merge, look),
                    vec![Mark::Disc { r }],
                    "{look:?} at {f}"
                );
                assert_eq!(node_radius(NodeKind::Merge, look), r);
                assert!(
                    r > node_r() * 1.2,
                    "bigger than the small circle at {f}: {r}"
                );
                assert!(
                    r < avatar_r() * 0.75,
                    "smaller than the large circle at {f}: {r}"
                );
                assert!(r < node_radius(NodeKind::Commit, true));
            }
            assert!((merge_r() / one - f).abs() < 0.08, "scales at {f}");
        }
        crate::zoom::set_factor_for_tests(1.0);
    }

    /// The merge looks: the ringed dot is a ring at the plain node size around a centre dot; the avatar
    /// is a large ring holding the picture, only with the avatars in the graph. The other commits follow
    /// the avatars alone, whatever the merge look.
    #[test]
    fn the_merge_look_changes_the_merge_node_only() {
        let (plain, big, rhw) = (node_r(), avatar_r(), ring_hw());
        let ringed = NodeLook::new(false, MergeLook::Ringed);
        assert_eq!(node_radius(NodeKind::Merge, ringed), plain);
        assert_eq!(
            node_marks(NodeKind::Merge, ringed),
            vec![
                Mark::Ring {
                    r: plain - rhw,
                    half_w: rhw
                },
                Mark::Disc {
                    r: ((plain - rhw * 2.0) * 0.55).max(0.6)
                },
            ]
        );
        let avatar = NodeLook::new(true, MergeLook::Avatar);
        assert!(avatar.holds_picture(NodeKind::Merge));
        assert_eq!(node_radius(NodeKind::Merge, avatar), big);
        assert_eq!(
            node_marks(NodeKind::Merge, avatar),
            vec![Mark::Ring {
                r: big - rhw,
                half_w: rhw
            }]
        );
        assert!(!NodeLook::new(true, MergeLook::Dot).holds_picture(NodeKind::Merge));
        assert!(!NodeLook::new(false, MergeLook::Avatar).holds_picture(NodeKind::Merge));
        for merge in [MergeLook::Ringed, MergeLook::Dot, MergeLook::Avatar] {
            for avatars in [false, true] {
                let look = NodeLook::new(avatars, merge);
                assert_eq!(look.holds_picture(NodeKind::Commit), avatars);
                assert_eq!(
                    node_radius(NodeKind::Commit, look),
                    if avatars { big } else { plain }
                );
                assert_eq!(
                    node_marks(NodeKind::Commit, look),
                    node_marks(NodeKind::Commit, avatars)
                );
            }
        }
    }

    /// The commit looks without a picture, all at the plain node size: the hollow ring (default), the
    /// filled disc as wide as the ring, the ringed dot as the merge's. With the avatars in the graph the
    /// commit holds its picture whatever the look; refs and merges do not follow it.
    #[test]
    fn the_commit_look_changes_the_commits_without_a_picture_only() {
        let (plain, big, rhw) = (node_r(), avatar_r(), ring_hw());
        let ring = Mark::Ring {
            r: plain - rhw,
            half_w: rhw,
        };
        assert_eq!(NodeLook::DOTS.commit, CommitLook::Ring);
        assert_eq!(
            NodeLook::new(false, MergeLook::Dot).commit,
            CommitLook::Ring
        );
        let of = |c| NodeLook::new(false, MergeLook::Dot).with_commit(c);
        assert_eq!(
            node_marks(NodeKind::Commit, of(CommitLook::Ring)),
            vec![ring]
        );
        assert_eq!(
            node_marks(NodeKind::Commit, of(CommitLook::Dot)),
            vec![Mark::Disc { r: plain }]
        );
        assert_eq!(
            node_marks(NodeKind::Commit, of(CommitLook::Ringed)),
            node_marks(NodeKind::Merge, NodeLook::new(false, MergeLook::Ringed))
        );
        for c in [CommitLook::Ring, CommitLook::Dot, CommitLook::Ringed] {
            assert_eq!(node_radius(NodeKind::Commit, of(c)), plain);
            assert_eq!(
                node_marks(NodeKind::Ref, of(c)),
                node_marks(NodeKind::Ref, NodeLook::DOTS)
            );
            assert_eq!(
                node_marks(NodeKind::Merge, of(c)),
                node_marks(NodeKind::Merge, NodeLook::DOTS)
            );
            let pictured = NodeLook::new(true, MergeLook::Dot).with_commit(c);
            assert!(pictured.holds_picture(NodeKind::Commit));
            assert_eq!(
                node_marks(NodeKind::Commit, pictured),
                vec![Mark::Ring {
                    r: big - rhw,
                    half_w: rhw
                }]
            );
        }
    }

    /// Painted: the fork corner's curve runs on into the connector cell and the run there stops where
    /// the curve starts, while the lanes passing through stay straight, full-height lines.
    #[gpui_kit::test]
    fn the_fork_corner_curves_into_the_run_and_passing_lanes_stay_straight(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::{canvas, point as pt, size as sz, Styled as _};
        let row = fork_row();
        let pal = palette();
        take_lines();
        #[cfg(debug_assertions)]
        take_drawn_corners();
        let cx = cx.add_empty_window();
        cx.draw(pt(px(0.0), px(0.0)), sz(px(200.0), px(ch())), |_, _| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint_row(window, bounds, &row, 3, false, false, &pal),
            )
            .size_full()
        });
        let lines = take_lines();
        let rr = fork_corner_r();
        #[cfg(debug_assertions)]
        {
            let drawn = take_drawn_corners();
            assert_eq!(drawn.len(), 1, "{drawn:?}");
            assert_eq!(drawn[0].0, 3, "noted under the row's index");
            assert!((drawn[0].1 - rr).abs() < 1e-3, "{drawn:?} vs {rr}");
        }
        let (y_mid, ox) = (ch() / 2.0, pad_x());
        // The curve ends at the corner's centre plus the radius, inside the connector cell (cell 3).
        let curve_end = ox + 2.0 * cw() + cw() / 2.0 + rr;
        assert!(curve_end > ox + 3.0 * cw(), "the curve runs into cell 3");
        let runs: Vec<_> = lines
            .iter()
            .filter(|l| l.a.1 == y_mid && l.b.1 == y_mid)
            .collect();
        assert!(!runs.is_empty(), "{lines:?}");
        for l in &runs {
            let lo = l.a.0.min(l.b.0);
            assert!(
                lo >= curve_end - 1e-3,
                "no straight run under the curve: {l:?} (curve ends at {curve_end})"
            );
        }
        // The lanes at cells 0 and 6 pass through: one straight vertical line each, top to bottom.
        for c in [0usize, 6] {
            let x = ox + c as f32 * cw() + cw() / 2.0;
            let lane: Vec<_> = lines
                .iter()
                .filter(|l| (l.a.0 - x).abs() < 1e-3 && (l.b.0 - x).abs() < 1e-3)
                .collect();
            assert_eq!(lane.len(), 1, "cell {c}: {lines:?}");
            assert_eq!(
                (lane[0].a.1.min(lane[0].b.1), lane[0].a.1.max(lane[0].b.1)),
                (0.0, ch()),
                "cell {c} is one straight line"
            );
        }
    }
}
