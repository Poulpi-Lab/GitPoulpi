//! Vector painter for the TUI's graph cells (from `gitpoulpi-app`). The geometry is a port of
//! `crates/gitpoulpi-tui/src/graph/raster/{metrics,shape}.rs` and of `shapes_for` in `raster.rs`:
//! same stroke width, node radius, ring thickness, dash pattern and pending alpha, with the cell size
//! (9 x 22 px here) standing where the terminal's cell pixels stood. A lane takes two cells (glyph +
//! connector), exactly as in the TUI.
//!
//! Two things are the desktop's own, so an edge from a commit never reads like a lane crossing it: the
//! corner where an edge turns into another lane is a quarter circle one lane spacing wide, which may run
//! on into the next row (that row draws its end, see [`tails`]), and a run crossing a lane leaves a
//! bridge on each side of it ([`bridge_gap`]).

use crate::zoom::{live_factor, scale};
use std::sync::Arc;

use gpui_kit::{
    fill, point, px, size, Bounds, ContentMask, Hsla, PathBuilder, Pixels, Point, Window,
};

use gitpoulpi_app::graph::{ColorRef, GraphRow, NodeKind, TreeCell, TreePart};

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
            ColorRef::Lane(n) => self.lanes[n % self.lanes.len().max(1)],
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

/// How the commit nodes are drawn: the Log's `desktop.ui.log_node_style`, where the avatars style is
/// [`NodeLook::Avatars`] only while `ui.avatars` is `graph` (`panels::log::rows::node_look`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NodeLook {
    /// The small circles: a ring for a commit, a disc for a ref, the bullseye for a merge.
    #[default]
    Dots,
    /// Large discs in the lane's colour (a merge keeps its bullseye, at the large size).
    LargeDots,
    /// Large rings holding the author's picture.
    Avatars,
}

impl From<bool> for NodeLook {
    /// `true`: avatars in the circles, as `ui.avatars = graph` draws them; `false`: the small dots.
    fn from(avatars: bool) -> Self {
        if avatars {
            NodeLook::Avatars
        } else {
            NodeLook::Dots
        }
    }
}

/// The nodes drawn at the large size in `look`: the ones holding a picture (and the work-in-progress
/// circle beside them) with avatars, every commit, ref and merge (and the work-in-progress circle) with
/// large dots.
fn grows(kind: NodeKind, look: NodeLook) -> bool {
    match look {
        NodeLook::Dots => false,
        NodeLook::Avatars => avatarable(kind) || kind == NodeKind::Wip,
        NodeLook::LargeDots => kind != NodeKind::Stash,
    }
}

/// The nodes that hold their author's picture: a commit and a ref. A merge keeps its double ring (the
/// bullseye, at the plain node size) and has no picture nor its hover, as the terminal UI's
/// (`takes_avatar`); the work-in-progress and stash markers carry no author.
pub(super) fn avatarable(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::Commit | NodeKind::Ref)
}

/// One circle of a commit node: a ring (its centre line's radius and half its width) or a filled disc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Ring { r: f32, half_w: f32 },
    Disc { r: f32 },
}

/// The node's radius: large to hold a picture (`big`, a node that takes one), else the plain size.
/// The work-in-progress marker's dashed circle takes the avatar size too while avatars are in the nodes,
/// so it is exactly as wide as the commit circles under it.
pub(super) fn node_radius(kind: NodeKind, look: impl Into<NodeLook>) -> f32 {
    if grows(kind, look.into()) {
        avatar_r()
    } else {
        node_r()
    }
}

/// The circles of a commit, ref or merge node (the work-in-progress and stash markers are drawn apart):
/// a commit is a ring, a ref a disc (a ring around its picture when it holds one), a merge the
/// bullseye of the terminal UI's raster (`NodeKind::Merge`): the ring and a centre dot that leaves air
/// inside it.
/// With large dots, a commit and a ref are one large disc in the lane's colour.
pub(super) fn node_marks(kind: NodeKind, look: impl Into<NodeLook>) -> Vec<Mark> {
    let look = look.into();
    let big = look == NodeLook::Avatars;
    let (r, rhw) = (node_radius(kind, look), ring_hw());
    let ring = Mark::Ring {
        r: r - rhw,
        half_w: rhw,
    };
    match kind {
        NodeKind::Commit | NodeKind::Ref if look == NodeLook::LargeDots => vec![Mark::Disc { r }],
        NodeKind::Commit => vec![ring],
        NodeKind::Ref if big && avatarable(kind) => vec![ring],
        NodeKind::Ref => vec![Mark::Disc { r }],
        NodeKind::Merge => vec![
            ring,
            Mark::Disc {
                r: ((r - rhw * 2.0) * 0.55).max(0.6),
            },
        ],
        NodeKind::Wip | NodeKind::Stash => Vec::new(),
    }
}

/// Where the avatar of a row sits inside its graph cell: the centre of the node and the diameter of
/// the picture, which fills the ring's inside. `None` when the row's node is not a commit.
pub(super) fn avatar_circle(row: &GraphRow) -> Option<(f32, f32, f32)> {
    let ix = row.lane * 2;
    let cell = row.cells.get(ix)?;
    let TreePart::Node { kind, .. } = cell.part else {
        return None;
    };
    avatarable(kind).then(|| {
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
/// The distance between two lanes' centre lines (a lane takes two cells): the radius of the curve an
/// edge takes where it leaves a commit's row for another lane.
pub(super) fn lane_spacing() -> f32 {
    2.0 * cw()
}
/// The clear space a horizontal run leaves on each side of a vertical lane it crosses: the lane stays
/// one unbroken line and the run visibly passes under it (a bridge), so a crossing never reads as a
/// joint.
pub(super) fn bridge_gap() -> f32 {
    lane_w() * 0.45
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

/// One edge curve handed to the window, as the tests read it back (absolute pixels).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DrawnCurve {
    /// Where the curve leaves the row's centre line (horizontal there).
    pub start: (f32, f32),
    /// Where it ends on the lane's centre line (vertical there).
    pub end: (f32, f32),
    pub r: f32,
    /// The x range the curve may show in (outside: a node circle or a crossing's bridge).
    pub clip_x: (f32, f32),
    /// The row's own corner (else the end of a neighbouring row's curve).
    pub own: bool,
}

#[cfg(test)]
thread_local! {
    /// Every straight line `paint_row` and [`paint_ref_link`] handed to the window, in absolute pixels.
    static LINES: std::cell::RefCell<Vec<Line>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Every curve `paint_row` handed to the window.
    static CURVES: std::cell::RefCell<Vec<DrawnCurve>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Takes the lines painted since the last call (see [`Line`]).
#[cfg(test)]
pub(crate) fn take_lines() -> Vec<Line> {
    LINES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// Takes the curves painted since the last call (see [`DrawnCurve`]).
#[cfg(test)]
pub(crate) fn take_curves() -> Vec<DrawnCurve> {
    CURVES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// A piece of horizontal run waiting to be stroked: the pieces of one colour that meet are stroked as
/// one line, so a run is not cut into cell-wide strokes whose anti-aliased ends show as seams.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RunPiece {
    a: f32,
    b: f32,
    y: f32,
    color: Hsla,
    dash: bool,
}

struct Ctx<'a> {
    ox: f32,
    oy: f32,
    /// The row's whole area, in window pixels: the curves are clipped to it.
    clip: Bounds<Pixels>,
    /// absolute y of this row's top, in cell pixels, for a dash phase continuous across rows
    phase_y: f32,
    /// x span of the row's node circle: horizontal runs never paint inside it.
    hole: Option<(f32, f32)>,
    /// x spans an edge's curve sweeps through: the straight runs leave them to the curve.
    fillets: Vec<(f32, f32)>,
    /// Per cell, how far a neighbouring row's curve reaches in from the top and from the bottom: the
    /// lane's straight line starts where the curve ends.
    trims: Vec<(f32, f32)>,
    /// Horizontal pieces, stroked together once the row's cells are laid out.
    runs: Vec<RunPiece>,
    /// Commit nodes, painted after the runs and curves so their circles stay on top.
    nodes: Vec<(NodeKind, P, Hsla)>,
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
        let (ox, oy) = (self.ox, self.oy);
        let map = move |p: P| point(px(ox + p.0), px(oy + p.1));
        let mut b = PathBuilder::stroke(px(width));
        f(&mut b, &map);
        if let Ok(path) = b.build() {
            self.window.paint_path(path, color);
        }
    }

    /// [`Self::stroke`] shown only inside the row and the x range `clip_x` (row pixels).
    fn stroke_clipped(
        &mut self,
        color: Hsla,
        clip_x: (f32, f32),
        f: impl FnOnce(&mut PathBuilder, &dyn Fn(P) -> Point<Pixels>),
    ) {
        let (ox, oy) = (self.ox, self.oy);
        let map = move |p: P| point(px(ox + p.0), px(oy + p.1));
        let mut b = PathBuilder::stroke(px(lane_w()));
        f(&mut b, &map);
        let row = self.clip;
        let x0 = (ox + clip_x.0).max(row.origin.x.as_f32());
        let x1 = (ox + clip_x.1).min(row.origin.x.as_f32() + row.size.width.as_f32());
        if x1 <= x0 {
            return;
        }
        let mask = Bounds::new(
            point(px(x0), row.origin.y),
            size(px(x1 - x0), row.size.height),
        );
        if let Ok(path) = b.build() {
            self.window
                .with_content_mask(Some(ContentMask { bounds: mask }), |w| {
                    w.paint_path(path, color)
                });
        }
    }

    fn segment(&mut self, color: Hsla, a: P, b: P) {
        self.line(color, a, b, lane_w(), false);
    }

    /// A straight stroked line: a lane's piece, or (`connector`) a piece of the ref-to-commit
    /// connector. Both go through here with [`lane_w`], so they share width, anti-aliasing and
    /// (no) snapping.
    fn line(&mut self, color: Hsla, a: P, b: P, width: f32, connector: bool) {
        #[cfg(test)]
        {
            let (pa, pb) = (self.pt(a), self.pt(b));
            LINES.with(|l| {
                l.borrow_mut().push(Line {
                    connector,
                    width,
                    a: (pa.x.as_f32(), pa.y.as_f32()),
                    b: (pb.x.as_f32(), pb.y.as_f32()),
                })
            });
        }
        #[cfg(not(test))]
        let _ = connector;
        self.stroke(color, width, |pb, m| {
            pb.move_to(m(a));
            pb.line_to(m(b));
        });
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
    /// spans the curves sweep through. Kept until [`Self::flush_runs`].
    fn hrun(&mut self, color: Hsla, (x0, x1): (f32, f32), y: f32, dash: bool) {
        let mut pieces = clip_run(x0, x1, self.hole);
        for f in &self.fillets {
            pieces = pieces
                .into_iter()
                .flat_map(|(a, b)| clip_run(a, b, Some(*f)))
                .collect();
        }
        for (a, b) in pieces {
            if b > a {
                self.runs.push(RunPiece {
                    a,
                    b,
                    y,
                    color,
                    dash,
                });
            }
        }
    }

    /// Strokes the kept runs, the pieces of one colour that meet joined into one line.
    fn flush_runs(&mut self) {
        for p in merge_runs(std::mem::take(&mut self.runs)) {
            if p.dash {
                self.dashes(dim(p.color), (p.a, p.y), (p.b, p.y));
            } else {
                self.segment(p.color, (p.a, p.y), (p.b, p.y));
            }
        }
    }

    /// An edge's curve `k`, `dy` below this row's centre line (0 for the row's own corner, a row up or
    /// down for the end of a neighbouring row's curve), clipped to this row and to `clip_x`.
    fn curve(&mut self, color: Hsla, k: &Corner, dy: f32, clip_x: (f32, f32)) {
        let g = curve_geom(k, dy);
        #[cfg(debug_assertions)]
        if dy == 0.0 {
            note_corner(self.row, k.r);
        }
        #[cfg(test)]
        {
            let (s, e) = (self.pt(g.start), self.pt(g.end));
            CURVES.with(|c| {
                c.borrow_mut().push(DrawnCurve {
                    start: (s.x.as_f32(), s.y.as_f32()),
                    end: (e.x.as_f32(), e.y.as_f32()),
                    r: k.r,
                    clip_x: (self.ox + clip_x.0, self.ox + clip_x.1),
                    own: dy == 0.0,
                })
            });
        }
        let arm = g.edge.filter(|_| !k.dashed);
        self.stroke_clipped(color, clip_x, |pb, m| {
            pb.move_to(m(g.start));
            pb.cubic_bezier_to(m(g.end), m(g.c1), m(g.c2));
            if let Some(edge) = arm {
                pb.line_to(m(edge));
            }
        });
        // A pending (stash) connector's corner keeps its vertical arm dashed.
        if let (true, Some(edge)) = (k.dashed, g.edge) {
            self.dashes(dim(color), g.end, edge);
        }
    }

    fn node(&mut self, kind: NodeKind, (cx, cy): P, color: Hsla) {
        let r = node_radius(kind, self.look);
        let rhw = ring_hw();
        match kind {
            NodeKind::Commit | NodeKind::Ref | NodeKind::Merge => {
                #[cfg(debug_assertions)]
                note_node(self.row, node_marks(kind, self.look), color);
                for mark in node_marks(kind, self.look) {
                    match mark {
                        Mark::Ring { r, half_w } => self.ring(color, (cx, cy), r, half_w),
                        Mark::Disc { r } => self.disc(color, (cx, cy), r),
                    }
                }
            }
            NodeKind::Wip => {
                let step = std::f32::consts::TAU / 8.0;
                let half = step * 0.55 / 2.0;
                for k in 0..8 {
                    let mid = std::f32::consts::FRAC_PI_2 + step * k as f32;
                    self.ring_arc(dim(color), (cx, cy), r - rhw, rhw, mid - half, mid + half);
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
                self.stroke(color, rhw * 2.0, |pb, m| {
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

/// The corner of an edge from the row's commit: where it turns from the row's centre line into another
/// lane (a fork to a new lane, a merge coming in from one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Corner {
    /// The cell of the lane the edge turns into.
    pub c: usize,
    /// The way the horizontal arm points: towards the commit.
    pub sx: f32,
    /// The way the lane goes on: 1 down, -1 up.
    pub sy: f32,
    /// The curve's radius: one lane spacing, less when the next row has no room for the curve's end.
    pub r: f32,
    /// Another edge's run goes on straight past this lane (the curve branches off it).
    pub through: bool,
    /// A pending (stash) connector: its curve stays inside its row.
    pub dashed: bool,
}

impl Corner {
    /// The x of the lane's centre line, in row pixels.
    pub fn x(&self) -> f32 {
        self.c as f32 * cw() + cw() / 2.0
    }
    /// Where the curve leaves the row's centre line.
    pub fn start_x(&self) -> f32 {
        self.x() + self.sx * self.r
    }
    /// The x span the curve sweeps through.
    pub fn span(&self) -> (f32, f32) {
        let (a, b) = (self.x(), self.start_x());
        (a.min(b), a.max(b))
    }
}

/// How far an edge's curve may run on into the next row through `next`, that row's cell in the curve's
/// lane: through a lane line, up to its middle; towards a node, up to a lane width short of its circle;
/// anything else (a run, another corner) keeps the curve in its own row.
fn tail_room(next: Option<&TreeCell>, look: NodeLook) -> f32 {
    let Some(n) = next else {
        return 0.0;
    };
    if n.dashed.up || n.dashed.down {
        return 0.0;
    }
    match n.part {
        TreePart::Vertical => ch() / 2.0,
        TreePart::Node { kind, .. } => (ch() / 2.0 - node_radius(kind, look) - lane_w()).max(0.0),
        _ => 0.0,
    }
}

/// The corners of `row`, with the rows drawn above and below it (where a curve may end). Each is a
/// quarter circle of one lane spacing ([`lane_spacing`]): it starts right where the edge leaves the
/// commit's row towards the lane and ends on that lane, so an edge from a commit is a wide sweep while a
/// lane that only passes through stays straight. The radius shrinks to what the rows leave: the half
/// row, plus the next row's room ([`tail_room`]).
pub(super) fn corners(
    row: &GraphRow,
    above: Option<&GraphRow>,
    below: Option<&GraphRow>,
    look: NodeLook,
) -> Vec<Corner> {
    let node_ix = row.lane * 2;
    row.cells
        .iter()
        .enumerate()
        .filter_map(|(c, cell)| {
            let through = match cell.part {
                TreePart::BranchOutLeft
                | TreePart::BranchOutRight
                | TreePart::MergeInLeft
                | TreePart::MergeInRight => false,
                TreePart::BranchOutCrossed | TreePart::MergeInCrossed => true,
                _ => return None,
            };
            let s = cell.part.sides();
            let sx = match (through, s.right, node_ix > c) {
                (true, _, true) | (false, true, _) => 1.0,
                _ => -1.0,
            };
            let sy = if s.down { 1.0 } else { -1.0 };
            let d = cell.dashed;
            let dashed = d.up || d.down || d.left || d.right;
            let next = if sy > 0.0 { below } else { above }.and_then(|r| r.cells.get(c));
            let room = if dashed { 0.0 } else { tail_room(next, look) };
            Some(Corner {
                c,
                sx,
                sy,
                r: lane_spacing().min(ch() / 2.0 + room),
                through,
                dashed,
            })
        })
        .collect()
}

/// The curves of the rows above and below that run on into `row`, each with its offset (a row up or
/// down) from this row's centre line.
pub(super) fn tails(
    row: &GraphRow,
    above: Option<&GraphRow>,
    below: Option<&GraphRow>,
    look: NodeLook,
) -> Vec<(Corner, f32)> {
    let half = ch() / 2.0;
    let mut out = Vec::new();
    if let Some(a) = above {
        out.extend(
            corners(a, None, Some(row), look)
                .into_iter()
                .filter(|k| k.sy > 0.0 && k.r > half + 1e-4)
                .map(|k| (k, -ch())),
        );
    }
    if let Some(b) = below {
        out.extend(
            corners(b, Some(row), None, look)
                .into_iter()
                .filter(|k| k.sy < 0.0 && k.r > half + 1e-4)
                .map(|k| (k, ch())),
        );
    }
    out
}

/// A curve's pieces in row pixels: the quarter circle from `start` (on the row's centre line,
/// horizontal) to `end` (on the lane's centre line, vertical), and, when the curve ends inside its row,
/// `edge`, where the lane's straight line from `end` leaves the row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CurveGeom {
    pub start: P,
    pub c1: P,
    pub c2: P,
    pub end: P,
    pub edge: Option<P>,
}

/// The geometry of corner `k`'s curve, `dy` below this row's centre line.
pub(super) fn curve_geom(k: &Corner, dy: f32) -> CurveGeom {
    let cy = ch() / 2.0 + dy;
    let x = k.x();
    let start = (k.start_x(), cy);
    let end = (x, cy + k.sy * k.r);
    let kk = 0.5523 * k.r;
    let edge_y = cy + k.sy * ch() / 2.0;
    CurveGeom {
        start,
        c1: (start.0 - k.sx * kk, start.1),
        c2: (end.0, end.1 - k.sy * kk),
        end,
        edge: ((edge_y - end.1) * k.sy > 1e-4).then_some((x, edge_y)),
    }
}

/// The x spans a horizontal line keeps clear in a row: the node circle, and a bridge around every lane
/// a run crosses ([`bridge_gap`] on each side of the lane's stroke).
pub(super) fn keep_clear(cells: &[TreeCell], hole: Option<(f32, f32)>) -> Vec<(f32, f32)> {
    let reach = lane_w() / 2.0 + bridge_gap();
    let mut out: Vec<(f32, f32)> = hole.into_iter().collect();
    for (c, cell) in cells.iter().enumerate() {
        if cell.part == TreePart::Crossing {
            let x = c as f32 * cw() + cw() / 2.0;
            out.push((x - reach, x + reach));
        }
    }
    out
}

/// The x range a corner's curve shows in: all of it, less the part of its start that lies in a span
/// the row keeps clear (it starts at the next lane over, which may be the commit's circle or a lane it
/// bridges).
pub(super) fn curve_clip(k: &Corner, clear: &[(f32, f32)]) -> (f32, f32) {
    let (x, start) = (k.x(), k.start_x());
    let far = 1e6;
    if k.sx > 0.0 {
        let hi = clear
            .iter()
            .filter(|(a, b)| *a < start + 1e-3 && *b > x)
            .map(|(a, _)| *a)
            .fold(far, f32::min);
        (-far, hi)
    } else {
        let lo = clear
            .iter()
            .filter(|(a, b)| *b > start - 1e-3 && *a < x)
            .map(|(_, b)| *b)
            .fold(-far, f32::max);
        (lo, far)
    }
}

/// Joins the pieces of one colour, dash and line that meet end to end.
fn merge_runs(mut pieces: Vec<RunPiece>) -> Vec<RunPiece> {
    pieces.sort_by(|p, q| p.y.total_cmp(&q.y).then(p.a.total_cmp(&q.a)));
    let mut out: Vec<RunPiece> = Vec::with_capacity(pieces.len());
    for p in pieces {
        match out.last_mut() {
            Some(l)
                if l.y == p.y && l.color == p.color && l.dash == p.dash && p.a <= l.b + 1e-3 =>
            {
                l.b = l.b.max(p.b)
            }
            _ => out.push(p),
        }
    }
    out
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
/// Only a row's own corners count, not the ends of a neighbouring row's curves.
#[cfg(debug_assertions)]
pub fn take_drawn_corners() -> Vec<(usize, f32)> {
    CORNERS.with(|c| std::mem::take(&mut *c.borrow_mut()))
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

/// A crossing's horizontal run, in two pieces that stop a [`bridge_gap`] short of the vertical lane's
/// stroke on each side: the lane stays one unbroken line and the run plainly passes under it.
pub(super) fn crossing_run(x0: f32, cx: f32, x1: f32) -> [(f32, f32); 2] {
    let reach = lane_w() / 2.0 + bridge_gap();
    [(x0, cx - reach), (cx + reach, x1)]
}

fn dim(c: Hsla) -> Hsla {
    c.opacity(0.62)
}

/// Colours of the horizontal runs on each side of a cell (they belong to the lane being forked or
/// merged, not to the cell's own lane).
type Runs = (Hsla, Hsla);

fn paint_cell(ctx: &mut Ctx, c: usize, cell: &TreeCell, x0: f32, color: Hsla, (left, right): Runs) {
    let (cw, ch) = (cw(), ch());
    let y0 = 0.0;
    let (cx, cy) = (x0 + cw / 2.0, y0 + ch / 2.0);
    let d = cell.dashed;
    let pend = dim(color);
    let vert_dashed = d.up || d.down;
    // Where a neighbouring row's curve ends in this lane, the straight line starts after it.
    let (top, bottom) = ctx.trims.get(c).copied().unwrap_or((0.0, 0.0));
    let (y_top, y_bottom) = (y0 + top, y0 + ch - bottom);

    let seg = |ctx: &mut Ctx, a: P, b: P, dash: bool| {
        if (b.1 - a.1).abs() <= 1e-4 && (b.0 - a.0).abs() <= 1e-4 {
            return;
        }
        if dash {
            ctx.dashes(pend, a, b);
        } else {
            ctx.segment(color, a, b);
        }
    };
    let dash_h = d.left || d.right;

    match cell.part {
        TreePart::Empty => {}
        TreePart::Vertical => seg(ctx, (cx, y_top), (cx, y_bottom), vert_dashed),
        TreePart::Horizontal => ctx.hrun(color, (x0, x0 + cw), cy, dash_h),
        TreePart::Crossing => {
            // The run passes under the lane with a bridge on each side; the lane stays whole.
            let [l, r] = crossing_run(x0, cx, x0 + cw);
            ctx.hrun(left, l, cy, dash_h);
            ctx.hrun(right, r, cy, dash_h);
            seg(ctx, (cx, y_top), (cx, y_bottom), vert_dashed);
        }
        TreePart::BranchOutCrossed | TreePart::MergeInCrossed => {
            // Another edge's run goes on straight past this lane; the lane's own curve (drawn with the
            // row's corners) branches off it.
            ctx.hrun(left, (x0, cx), cy, dash_h);
            ctx.hrun(right, (cx, x0 + cw), cy, dash_h);
        }
        // Drawn whole by the row's corners (`Ctx::curve`).
        TreePart::BranchOutLeft
        | TreePart::BranchOutRight
        | TreePart::MergeInLeft
        | TreePart::MergeInRight => {}
        TreePart::Node { kind, sides } => {
            let r = node_radius(kind, ctx.look);
            let rhw = ring_hw();
            let stop = r - rhw * 0.5;
            if sides.up {
                seg(ctx, (cx, y_top), (cx, cy - stop), d.up);
            }
            if sides.down {
                seg(ctx, (cx, cy + stop), (cx, y_bottom), d.down);
            }
            // The arms take the colour of the run they start (the branch being forked or merged).
            if sides.left {
                ctx.hrun(left, (x0, cx - stop), cy, d.left);
            }
            if sides.right {
                ctx.hrun(right, (cx + stop, x0 + cw), cy, d.right);
            }
            ctx.nodes.push((kind, (cx, cy), color));
        }
    }
}

/// The Ref column's half of the ref-to-commit connector: from the pill to the column's right edge,
/// across `bounds` (whose top is the row's top), stroked as the Graph column's half is.
pub fn paint_ref_link(window: &mut Window, bounds: Bounds<Pixels>, color: Hsla) {
    let mut ctx = Ctx {
        ox: bounds.origin.x.as_f32(),
        oy: bounds.origin.y.as_f32(),
        clip: bounds,
        phase_y: 0.0,
        hole: None,
        fillets: Vec::new(),
        trims: Vec::new(),
        runs: Vec::new(),
        nodes: Vec::new(),
        #[cfg(debug_assertions)]
        row: 0,
        look: NodeLook::Dots,
        window,
    };
    ctx.connector(color, 0.0, bounds.size.width.as_f32());
}

/// A row with the rows drawn just above and below it (`None` past the ends of what is loaded).
#[derive(Clone, Copy)]
pub(super) struct Around<'a> {
    pub row: &'a GraphRow,
    pub above: Option<&'a GraphRow>,
    pub below: Option<&'a GraphRow>,
}

impl<'a> Around<'a> {
    #[cfg(test)]
    pub(super) fn alone(row: &'a GraphRow) -> Self {
        Around {
            row,
            above: None,
            below: None,
        }
    }
}

/// Paints one row's graph into `bounds` (clipped by the caller's overflow). With `connector`, the
/// ref-to-commit connector is laid after the cells: a lane-wide line in the node's lane colour from
/// the left edge (where the Ref column's pill ends) to the node, as `draw_ref_connector` does.
///
/// Order: the lane lines, then the runs (joined), then the edges' curves (this row's corners, and the
/// ends of the curves the rows above and below turn into this one), then the nodes, then the connector.
pub(super) fn paint_row(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    around: Around<'_>,
    row_index: usize,
    connector: bool,
    look: impl Into<NodeLook>,
    pal: &Palette,
) {
    let look = look.into();
    let row = around.row;
    let mut ctx = Ctx {
        ox: bounds.origin.x.as_f32() + pad_x(),
        oy: bounds.origin.y.as_f32(),
        clip: bounds,
        phase_y: row_index as f32 * ch(),
        hole: None,
        fillets: Vec::new(),
        trims: vec![(0.0, 0.0); row.cells.len()],
        runs: Vec::new(),
        nodes: Vec::new(),
        #[cfg(debug_assertions)]
        row: row_index,
        look,
        window,
    };
    let corners = corners(row, around.above, around.below, look);
    let tails = tails(row, around.above, around.below, look);
    ctx.fillets = corners
        .iter()
        .filter(|k| !k.through)
        .map(Corner::span)
        .collect();
    let half = ch() / 2.0;
    for (k, dy) in &tails {
        if let Some(t) = ctx.trims.get_mut(k.c) {
            let reach = (k.r - half).max(0.0);
            if *dy < 0.0 {
                t.0 = t.0.max(reach);
            } else {
                t.1 = t.1.max(reach);
            }
        }
    }
    let node_ix = row.lane * 2;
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
    let width = bounds.size.width.as_f32();
    for (c, cell) in row.cells.iter().enumerate() {
        if cell.part == TreePart::Empty {
            continue;
        }
        let x0 = c as f32 * cw();
        if x0 > width - pad_x() {
            break;
        }
        let own = pal.color(cell.color);
        let runs = run_colors(&row.cells, c, pal);
        paint_cell(&mut ctx, c, cell, x0, own, runs);
    }
    ctx.flush_runs();
    let clear = keep_clear(&row.cells, ctx.hole);
    for k in &corners {
        if k.span().0 > width - pad_x() {
            continue;
        }
        let color = pal.color(row.cells[k.c].color);
        ctx.curve(color, k, 0.0, curve_clip(k, &clear));
    }
    for (k, dy) in &tails {
        let near = if *dy < 0.0 {
            around.above
        } else {
            around.below
        };
        if let Some(cell) = near.and_then(|r| r.cells.get(k.c)) {
            ctx.curve(pal.color(cell.color), k, *dy, (-1e6, 1e6));
        }
    }
    for (kind, at, color) in std::mem::take(&mut ctx.nodes) {
        ctx.node(kind, at, color);
    }
    if let Some((color, spans)) = link {
        // Where a curve sweeps, the curve shows: the straight connector leaves it.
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

/// The pieces of the ref-to-commit line from the column's left edge to `end`: broken where another
/// lane's vertical stroke crosses it, with a bridge on each side as every run has ([`crossing_run`]),
/// so what is painted is the same one pixel row, at every point, with nothing else laid over it. Fork and
/// merge arms of the node's own row are horizontal, run under the line and do not interrupt it.
pub(super) fn connector_spans(cells: &[TreeCell], node_ix: usize, end: f32) -> Vec<(f32, f32)> {
    let reach = lane_w() / 2.0 + bridge_gap();
    let mut gaps: Vec<(f32, f32)> = Vec::new();
    for (c, cell) in cells.iter().enumerate().take(node_ix) {
        let s = cell.part.sides();
        if s.up || s.down {
            let x = c as f32 * cw() + cw() / 2.0;
            gaps.push((x - reach, x + reach));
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
    use gitpoulpi_app::graph::Sides;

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
        // The gaps are the lanes' strokes and a bridge on each side, centred on their cells.
        let reach = lane_w() / 2.0 + bridge_gap();
        assert!((spans[0].1 - (CW / 2.0 - reach)).abs() < 1e-4);
        assert!((spans[1].0 - (CW / 2.0 + reach)).abs() < 1e-4);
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
                            paint_row(window, bounds, Around::alone(&row), 0, true, false, &pal)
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
            // Between two Graph pieces: the crossing lane's stroke and a bridge on each side of it.
            let gap = links[2].a.0 - links[1].b.0;
            crate::zoom::set_factor_for_tests(f);
            let bridge = bridge_gap();
            crate::zoom::set_factor_for_tests(1.0);
            assert!((gap - lane - 2.0 * bridge).abs() < 1e-3, "{gap} at {f}");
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
                move |bounds, _, window, _| {
                    paint_row(window, bounds, Around::alone(&row), 0, false, true, &pal)
                },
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
        let (_, _, d1) = avatar_circle(&avatar_row_of(NodeKind::Commit)).unwrap();
        let grew = d1 - picture_at(8.5);
        assert!((2.0..=3.0).contains(&grew), "the picture grew by {grew} px");
        for f in [1.0, 1.5, 2.0] {
            crate::zoom::set_factor_for_tests(f);
            let (x, y, d) = avatar_circle(&avatar_row_of(NodeKind::Commit)).unwrap();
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

    /// A curve is a quarter circle of its radius: it leaves the row's centre line horizontally `r` from
    /// the lane and joins the lane's centre line vertically `r` from the row's middle, in all four
    /// directions; inside its row the lane's straight line goes on to the row's edge.
    #[test]
    fn a_curve_is_a_quarter_circle_from_the_run_to_the_lane() {
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            for r in [lane_spacing(), ch() / 2.0 - 1.0] {
                let k = Corner {
                    c: 4,
                    sx,
                    sy,
                    r,
                    through: false,
                    dashed: false,
                };
                let g = curve_geom(&k, 0.0);
                let (x, cy) = (k.x(), ch() / 2.0);
                assert_eq!(g.start, (x + sx * r, cy));
                assert_eq!(g.end, (x, cy + sy * r));
                // tangents: horizontal at the start, vertical at the end
                assert_eq!(g.c1.1, g.start.1);
                assert_eq!(g.c2.0, g.end.0);
                assert!((g.c1.0 - g.start.0).abs() > 0.5 * r);
                // the curve's middle lies on the circle of radius r around (x + sx r, cy + sy r)
                let mid =
                    |a: f32, b: f32, c: f32, d: f32| 0.125 * a + 0.375 * b + 0.375 * c + 0.125 * d;
                let (mx, my) = (
                    mid(g.start.0, g.c1.0, g.c2.0, g.end.0),
                    mid(g.start.1, g.c1.1, g.c2.1, g.end.1),
                );
                let (ox, oy) = (x + sx * r, cy + sy * r);
                let d = ((mx - ox).powi(2) + (my - oy).powi(2)).sqrt();
                assert!((d - r).abs() < 0.01 * r, "{d} vs {r}");
                match g.edge {
                    Some(e) => {
                        assert!(r < ch() / 2.0);
                        assert_eq!(e, (x, if sy > 0.0 { ch() } else { 0.0 }));
                    }
                    None => assert!(r >= ch() / 2.0),
                }
            }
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

    /// A run crossing a lane stops a bridge short of the lane's stroke on each side: the lane is one
    /// unbroken line and the crossing never reads as a joint.
    #[test]
    fn a_crossing_run_leaves_a_bridge_on_each_side_of_the_lane() {
        let cx = 22.5;
        let [l, r] = crossing_run(18.0, cx, 27.0);
        assert_eq!((l.0, r.1), (18.0, 27.0));
        let edge = lane_w() / 2.0;
        assert!(bridge_gap() >= 1.0, "a visible gap: {}", bridge_gap());
        assert!((cx - edge - l.1 - bridge_gap()).abs() < 1e-4, "{l:?}");
        assert!((r.0 - (cx + edge) - bridge_gap()).abs() < 1e-4, "{r:?}");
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

    /// A row of lanes only, at the given cells.
    fn lanes_row(cells: usize, at: &[usize]) -> GraphRow {
        GraphRow {
            cells: (0..cells)
                .map(|c| {
                    cell(if at.contains(&c) {
                        TreePart::Vertical
                    } else {
                        TreePart::Empty
                    })
                })
                .collect(),
            lane: 0,
            color: ColorRef::Lane(1),
        }
    }

    /// A merge row: the commit on lane 0 (cell 0), its run to the right over lanes 1 and 2 (crossings at
    /// cells 2 and 4) to the corner at lane 3 (cell 6), where the merged lane comes in from above.
    fn merge_row() -> GraphRow {
        let node = TreePart::Node {
            kind: NodeKind::Merge,
            sides: Sides::new(true, true, false, true),
        };
        GraphRow {
            cells: vec![
                cell(node),
                cell(TreePart::Horizontal),
                cell(TreePart::Crossing),
                cell(TreePart::Horizontal),
                cell(TreePart::Crossing),
                cell(TreePart::Horizontal),
                cell(TreePart::MergeInRight),
            ],
            lane: 0,
            color: ColorRef::Lane(1),
        }
    }

    /// The curve where an edge leaves a commit's row for another lane is a quarter circle one lane
    /// spacing wide, scaling with the zoom, in both directions (a fork down, a merge up); it only shrinks
    /// when the next row has no room for its end (none loaded, or a node right there).
    #[test]
    fn a_curve_spans_one_lane_and_scales_with_the_zoom() {
        let mut at_one = 0.0;
        for f in [1.0, 1.5, 2.0] {
            crate::zoom::set_factor_for_tests(f);
            let below = lanes_row(7, &[0, 2, 6]);
            let fork = corners(&fork_row(), None, Some(&below), NodeLook::Dots);
            assert_eq!(fork.len(), 1, "one corner at {f}: {fork:?}");
            let k = fork[0];
            assert_eq!((k.c, k.sx, k.sy), (2, 1.0, 1.0), "towards the commit, down");
            assert!((k.r - lane_spacing()).abs() < 1e-4, "{} at {f}", k.r);
            assert!((k.r - 2.0 * cw()).abs() < 1e-4);
            assert!(
                k.r > ch() / 2.0,
                "the curve runs on into the next row at {f}"
            );
            if f == 1.0 {
                at_one = k.r;
            } else {
                assert!(
                    (k.r / at_one - f).abs() < 0.08,
                    "{} vs {at_one} at {f}",
                    k.r
                );
            }
            // The merge: the lane comes in from above, the curve points back at the commit on the left.
            let above = lanes_row(7, &[0, 2, 4, 6]);
            let merge = corners(&merge_row(), Some(&above), None, NodeLook::Dots);
            assert_eq!(merge.len(), 1);
            assert_eq!((merge[0].c, merge[0].sx, merge[0].sy), (6, -1.0, -1.0));
            assert!((merge[0].r - lane_spacing()).abs() < 1e-4);
            // Spanning several lanes: the run goes straight and the curve starts one lane before the end.
            assert!((merge[0].start_x() - (4.0 * cw() + cw() / 2.0)).abs() < 1e-4);
            // No next row: the curve ends inside its own.
            let alone = corners(&fork_row(), None, None, NodeLook::Dots);
            assert!((alone[0].r - ch() / 2.0).abs() < 1e-4);
            // A node right under the corner: the curve ends a lane width short of its circle.
            let mut with_node = lanes_row(7, &[0, 6]);
            with_node.cells[2] = cell(TreePart::Node {
                kind: NodeKind::Commit,
                sides: Sides::VERTICAL,
            });
            let near = corners(&fork_row(), None, Some(&with_node), NodeLook::Avatars);
            let room = ch() / 2.0 - avatar_r() - lane_w();
            assert!((near[0].r - (ch() / 2.0 + room.max(0.0)).min(lane_spacing())).abs() < 1e-4);
        }
        crate::zoom::set_factor_for_tests(1.0);
    }

    /// Paints `row` with the rows around it; returns the lines, the curves and the nodes drawn.
    fn paint_around(
        cx: &mut gpui_kit::TestAppContext,
        row: GraphRow,
        above: Option<GraphRow>,
        below: Option<GraphRow>,
    ) -> (Vec<Line>, Vec<DrawnCurve>, usize) {
        use gpui_kit::{canvas, point as pt, size as sz, Styled as _};
        let pal = palette();
        take_lines();
        take_curves();
        #[cfg(debug_assertions)]
        take_drawn_nodes();
        let cx = cx.add_empty_window();
        cx.draw(pt(px(0.0), px(0.0)), sz(px(200.0), px(ch())), |_, _| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let around = Around {
                        row: &row,
                        above: above.as_ref(),
                        below: below.as_ref(),
                    };
                    paint_row(window, bounds, around, 3, false, false, &pal)
                },
            )
            .size_full()
        });
        #[cfg(debug_assertions)]
        let nodes = take_drawn_nodes().len();
        #[cfg(not(debug_assertions))]
        let nodes = 0;
        (take_lines(), take_curves(), nodes)
    }

    /// Painted, a merge over two lanes: the run is one straight line from the commit to the crossing,
    /// leaves a bridge on each side of every lane it crosses (no run piece there, no node mark), the
    /// lanes it crosses are each one unbroken line from the row's top to its bottom, and the curve starts
    /// one lane before the merged lane, clipped clear of the last crossing's bridge.
    #[gpui_kit::test]
    fn a_merge_run_bridges_the_lanes_it_crosses_and_curves_into_its_lane(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let above = lanes_row(7, &[0, 2, 4, 6]);
        let below = lanes_row(7, &[0, 2, 4]);
        let (lines, curves, nodes) = paint_around(cx, merge_row(), Some(above), Some(below));
        let (ox, y_mid) = (pad_x(), ch() / 2.0);
        let lane_x = |c: usize| ox + c as f32 * cw() + cw() / 2.0;
        let reach = lane_w() / 2.0 + bridge_gap();
        let runs: Vec<_> = lines
            .iter()
            .filter(|l| l.a.1 == y_mid && l.b.1 == y_mid)
            .map(|l| (l.a.0.min(l.b.0), l.a.0.max(l.b.0)))
            .collect();
        // From the merge commit's circle to the first bridge: one line, not cell-sized pieces.
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!((runs[0].1 - (lane_x(2) - reach)).abs() < 1e-3, "{runs:?}");
        assert!((runs[1].0 - (lane_x(2) + reach)).abs() < 1e-3, "{runs:?}");
        assert!((runs[1].1 - (lane_x(4) - reach)).abs() < 1e-3, "{runs:?}");
        for c in [2usize, 4] {
            let x = lane_x(c);
            for r in &runs {
                assert!(
                    r.1 <= x - reach + 1e-3 || r.0 >= x + reach - 1e-3,
                    "a bridge around the lane at cell {c}: {r:?}"
                );
            }
            let lane: Vec<_> = lines
                .iter()
                .filter(|l| (l.a.0 - x).abs() < 1e-3 && (l.b.0 - x).abs() < 1e-3)
                .collect();
            assert_eq!(lane.len(), 1, "cell {c} is one line: {lane:?}");
            assert_eq!(
                (lane[0].a.1.min(lane[0].b.1), lane[0].a.1.max(lane[0].b.1)),
                (0.0, ch()),
                "cell {c} runs straight from the top to the bottom"
            );
        }
        #[cfg(debug_assertions)]
        assert_eq!(nodes, 1, "the merge commit is the row's only node mark");
        let _ = nodes;
        let own: Vec<_> = curves.iter().filter(|c| c.own).collect();
        assert_eq!(own.len(), 1, "{curves:?}");
        let k = own[0];
        assert!((k.r - lane_spacing()).abs() < 1e-4);
        assert_eq!(k.start, (lane_x(4), y_mid), "starts one lane before");
        assert_eq!(k.end, (lane_x(6), y_mid - k.r), "ends on the merged lane");
        assert!(
            (k.clip_x.0 - (lane_x(4) + reach)).abs() < 1e-3,
            "the curve shows from the bridge on: {k:?}"
        );
    }

    /// Painted, a fork: the curve's start under the commit's circle is clipped away, no straight run is
    /// left under the curve, the lanes passing through stay straight, full-height lines; the row below
    /// draws the end of the curve and its lane's straight line starts where the curve ends.
    #[gpui_kit::test]
    fn a_fork_curves_out_of_its_row_and_passing_lanes_stay_straight(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        #[cfg(debug_assertions)]
        take_drawn_corners();
        let below = lanes_row(7, &[0, 2, 4, 6]);
        let (lines, curves, _) = paint_around(cx, fork_row(), None, Some(below.clone()));
        #[cfg(debug_assertions)]
        {
            let drawn = take_drawn_corners();
            assert_eq!(drawn.len(), 1, "{drawn:?}");
            assert_eq!(drawn[0].0, 3, "noted under the row's index");
            assert!((drawn[0].1 - lane_spacing()).abs() < 1e-3, "{drawn:?}");
        }
        let (ox, y_mid) = (pad_x(), ch() / 2.0);
        let lane_x = |c: usize| ox + c as f32 * cw() + cw() / 2.0;
        assert_eq!(curves.len(), 1);
        let k = curves[0];
        assert_eq!(k.start, (lane_x(4), y_mid));
        assert!(
            k.clip_x.1 < lane_x(4),
            "clipped at the commit's circle: {k:?}"
        );
        let under: Vec<_> = lines
            .iter()
            .filter(|l| l.a.1 == y_mid && l.b.1 == y_mid)
            .collect();
        assert!(
            under.is_empty(),
            "no straight run under the curve: {under:?}"
        );
        for c in [0usize, 6] {
            let x = lane_x(c);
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
        // The row below: the curve's end, then the lane's straight line from where it ends.
        let (lines, curves, _) = paint_around(cx, below, Some(fork_row()), None);
        assert_eq!(curves.len(), 1, "{curves:?}");
        assert!(!curves[0].own);
        let reach = lane_spacing() - ch() / 2.0;
        assert!((curves[0].end.1 - reach).abs() < 1e-3, "{curves:?}");
        let x = lane_x(2);
        let lane: Vec<_> = lines
            .iter()
            .filter(|l| (l.a.0 - x).abs() < 1e-3 && (l.b.0 - x).abs() < 1e-3)
            .collect();
        assert_eq!(lane.len(), 1, "{lines:?}");
        assert!(
            (lane[0].a.1.min(lane[0].b.1) - reach).abs() < 1e-3,
            "{lane:?}"
        );
        for c in [0usize, 4, 6] {
            let x = lane_x(c);
            let l = lines
                .iter()
                .find(|l| (l.a.0 - x).abs() < 1e-3)
                .expect("lane");
            assert_eq!((l.a.1.min(l.b.1), l.a.1.max(l.b.1)), (0.0, ch()));
        }
    }
}
