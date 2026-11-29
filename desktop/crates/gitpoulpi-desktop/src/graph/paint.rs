//! Vector painter for the TUI's graph cells (from `gitpoulpi-app`). The geometry is a port of
//! `crates/gitpoulpi-tui/src/graph/raster/{metrics,shape}.rs` and of `shapes_for` in `raster.rs`:
//! same stroke width, node radius, ring thickness, dash pattern and pending alpha (junctions are one
//! smooth cubic curve here, not the terminal's straight arms and fillet),
//! with the cell size (9 x 22 px here) standing where the terminal's cell pixels stood. A lane takes
//! two cells (glyph + connector), exactly as in the TUI.

use std::sync::Arc;

use gpui_kit::{fill, point, px, size, Bounds, Hsla, PathBuilder, Pixels, Point, Window};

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

fn hw() -> f32 {
    (CW / 7.0).clamp(0.85, 9.0 / 7.0)
}
fn node_r() -> f32 {
    let from_h = CH * 0.3884 / 2.0;
    let ceil_w = CW * 0.44;
    from_h.min(ceil_w).max(hw() * 2.4)
}
/// Node radius when the node holds an author avatar (a lane is two cells, 18 px, wide).
pub const AVATAR_NODE_R: f32 = 8.5;
/// Breathing room between the Graph column's edge and the first lane's node.
pub const EDGE_PAD: f32 = 2.0;
/// Left offset of every lane: the first node (centre `CW / 2` into its cell) keeps its whole circle
/// plus [`EDGE_PAD`] inside the column instead of being clipped by it.
pub const PAD_X: f32 = AVATAR_NODE_R + EDGE_PAD - CW / 2.0;

/// Commits carry an author; the work-in-progress and stash markers do not.
pub(super) fn avatarable(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::Commit | NodeKind::Ref | NodeKind::Merge)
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
        let diameter = 2.0 * (AVATAR_NODE_R - 2.0 * ring_hw() + 0.5);
        (PAD_X + ix as f32 * CW + CW / 2.0, CH / 2.0, diameter)
    })
}

fn ring_hw() -> f32 {
    (hw() * 0.80).max(0.6)
}

type P = (f32, f32);

struct Ctx<'a> {
    ox: f32,
    oy: f32,
    /// absolute y of this row's top, in cell pixels, for a dash phase continuous across rows
    phase_y: f32,
    /// Commit nodes are drawn large enough to hold an author avatar.
    big: bool,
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

    fn segment(&mut self, color: Hsla, a: P, b: P) {
        self.stroke(color, hw() * 2.0, |pb, m| {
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
        let visible = 4.0;
        let period = visible + 3.5;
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

    /// A lane junction: ONE cubic curve from the row's node to the other lane's cell edge, spanning
    /// the whole horizontal distance (see [`junction_curve`]). Only the part outside the node's
    /// circle is painted, so the curve never overlaps the node.
    fn junction(&mut self, color: Hsla, j: &Junction, node_stop: f32) {
        let full = junction_curve(j.node, j.lane_x, j.edge_y);
        let c = full.split_off_circle(node_stop);
        self.stroke(color, hw() * 2.0, |pb, m| {
            pb.move_to(m(c.start));
            pb.cubic_bezier_to(m(c.end), m(c.c1), m(c.c2));
        });
    }
}

/// One lane junction of a row: from the node at `node` to the lane at x `lane_x`, which the curve
/// reaches at the row's top or bottom edge `edge_y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Junction {
    pub node: P,
    pub lane_x: f32,
    pub edge_y: f32,
}

/// A cubic Bezier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cubic {
    pub start: P,
    pub c1: P,
    pub c2: P,
    pub end: P,
}

fn lerp(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

impl Cubic {
    pub(super) fn at(&self, t: f32) -> P {
        let (a, b) = (lerp(self.start, self.c1, t), lerp(self.c1, self.c2, t));
        let c = lerp(self.c2, self.end, t);
        lerp(lerp(a, b, t), lerp(b, c, t), t)
    }

    /// The part of the curve from parameter `t` to the end (de Casteljau): the same curve.
    fn tail(&self, t: f32) -> Cubic {
        let (a, b) = (lerp(self.start, self.c1, t), lerp(self.c1, self.c2, t));
        let c = lerp(self.c2, self.end, t);
        let (d, e) = (lerp(a, b, t), lerp(b, c, t));
        Cubic {
            start: lerp(d, e, t),
            c1: e,
            c2: c,
            end: self.end,
        }
    }

    /// The tail of the curve that starts where it leaves the circle of radius `r` around its start.
    pub(super) fn split_off_circle(&self, r: f32) -> Cubic {
        let dist = |t: f32| {
            let p = self.at(t);
            ((p.0 - self.start.0).powi(2) + (p.1 - self.start.1).powi(2)).sqrt()
        };
        if dist(1.0) <= r {
            return *self;
        }
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if dist(mid) < r {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.tail(hi)
    }
}

/// The curve of a junction: a single cubic from the node's centre to the lane's centre line at the
/// row's edge, with vertical tangents at both ends (the lanes' own direction), so it blends from the
/// child lane to the parent lane over the row height with no horizontal run and no corner, and
/// lanes stay continuous with the rows above and below.
pub(super) fn junction_curve(node: P, lane_x: f32, edge_y: f32) -> Cubic {
    let k = (edge_y - node.1) * 0.5;
    Cubic {
        start: node,
        c1: (node.0, node.1 + k),
        c2: (lane_x, edge_y - k),
        end: (lane_x, edge_y),
    }
}

fn is_junction_cell(part: TreePart) -> bool {
    matches!(
        part,
        TreePart::BranchOutLeft
            | TreePart::BranchOutRight
            | TreePart::MergeInLeft
            | TreePart::MergeInRight
            | TreePart::BranchOutCrossed
            | TreePart::MergeInCrossed
    )
}

fn dim(c: Hsla) -> Hsla {
    c.opacity(0.62)
}

fn paint_cell(ctx: &mut Ctx, cell: &TreeCell, x0: f32, color: Hsla, jrow: bool) {
    let (cw, ch) = (CW, CH);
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

    // In a row with junctions, the horizontal runs and the elbows are replaced by the junction
    // curves (painted by `paint_row`); only the lanes passing vertically stay.
    match cell.part {
        TreePart::Empty => {}
        TreePart::Vertical => seg(ctx, (cx, y0), (cx, y0 + ch), vert_dashed),
        TreePart::Horizontal if jrow => {}
        TreePart::Horizontal => seg(ctx, (x0, cy), (x0 + cw, cy), d.left || d.right),
        TreePart::Crossing => {
            seg(ctx, (cx, y0), (cx, y0 + ch), vert_dashed);
            if !jrow {
                seg(ctx, (x0, cy), (x0 + cw, cy), d.left || d.right);
            }
        }
        TreePart::BranchOutLeft
        | TreePart::BranchOutRight
        | TreePart::MergeInLeft
        | TreePart::MergeInRight
        | TreePart::BranchOutCrossed
        | TreePart::MergeInCrossed => {
            if !jrow {
                // A junction without a node on its row: keep the arm.
                seg(ctx, (x0, cy), (x0 + cw, cy), d.left || d.right);
            }
        }
        TreePart::Node { kind, sides } => {
            let r = if ctx.big && avatarable(kind) {
                AVATAR_NODE_R
            } else {
                node_r()
            };
            let rhw = ring_hw();
            let stop = r - rhw * 0.5;
            if sides.up {
                seg(ctx, (cx, y0), (cx, cy - stop), d.up);
            }
            if sides.down {
                seg(ctx, (cx, cy + stop), (cx, y0 + ch), d.down);
            }
            if sides.left && !jrow {
                seg(ctx, (x0, cy), (cx - stop, cy), d.left);
            }
            if sides.right && !jrow {
                seg(ctx, (cx + stop, cy), (x0 + cw, cy), d.right);
            }
            match kind {
                NodeKind::Commit => ctx.ring(color, (cx, cy), r - rhw, rhw),
                NodeKind::Ref if avatarable(kind) && ctx.big => {
                    ctx.ring(color, (cx, cy), r - rhw, rhw)
                }
                NodeKind::Ref => ctx.disc(color, (cx, cy), r),
                NodeKind::Merge => {
                    ctx.ring(color, (cx, cy), r - rhw, rhw);
                    ctx.disc(color, (cx, cy), ((r - rhw * 2.0) * 0.55).max(0.6));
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

/// Paints one row's graph into `bounds` (clipped by the caller's overflow). With `connector`, the
/// ref-to-commit connector is laid first: a one-pixel line in the node's lane colour from the left
/// edge (where the Ref column's pill ends) to the node, as `draw_ref_connector` does.
pub(super) fn paint_row(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    row: &GraphRow,
    row_index: usize,
    connector: bool,
    big: bool,
    pal: &Palette,
) {
    let mut ctx = Ctx {
        ox: bounds.origin.x.as_f32() + PAD_X,
        oy: bounds.origin.y.as_f32(),
        phase_y: row_index as f32 * CH,
        big,
        window,
    };
    if connector {
        let node = row.lane * 2;
        if let Some(cell) = row.cells.get(node) {
            let cx = node as f32 * CW + CW / 2.0;
            let r = match cell.part {
                TreePart::Node { kind, .. } if big && avatarable(kind) => AVATAR_NODE_R,
                _ => node_r(),
            };
            let end = cx - r + ring_hw();
            let cy = (CH / 2.0).floor() + 0.5;
            if end > -PAD_X {
                let color = pal.color(cell.color);
                ctx.stroke(color, 1.0, |pb, m| {
                    pb.move_to(m((-PAD_X, cy)));
                    pb.line_to(m((end, cy)));
                });
            }
        }
    }
    let node_ix = row.lane * 2;
    let node_cell = row
        .cells
        .get(node_ix)
        .filter(|c| matches!(c.part, TreePart::Node { .. }));
    let mut jrow = false;
    if let Some(nc) = node_cell {
        let stop = match nc.part {
            TreePart::Node { kind, .. } => {
                let r = if big && avatarable(kind) {
                    AVATAR_NODE_R
                } else {
                    node_r()
                };
                r - ring_hw() * 0.5
            }
            _ => 0.0,
        };
        let node = (node_ix as f32 * CW + CW / 2.0, CH / 2.0);
        for (c, cell) in row.cells.iter().enumerate() {
            if !is_junction_cell(cell.part) {
                continue;
            }
            jrow = true;
            let edge_y = if cell.part.sides().down { CH } else { 0.0 };
            let d = cell.dashed;
            let color = pal.color(cell.color);
            let color = if d.up || d.down || d.left || d.right {
                dim(color)
            } else {
                color
            };
            let j = Junction {
                node,
                lane_x: c as f32 * CW + CW / 2.0,
                edge_y,
            };
            ctx.junction(color, &j, stop);
        }
    }
    for (c, cell) in row.cells.iter().enumerate() {
        if cell.part == TreePart::Empty {
            continue;
        }
        let x0 = c as f32 * CW;
        if x0 > bounds.size.width.as_f32() - PAD_X {
            break;
        }
        paint_cell(&mut ctx, cell, x0, pal.color(cell.color), jrow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_lane_keeps_its_whole_node_inside_the_column() {
        let node_x = PAD_X + CW / 2.0;
        assert!(node_x >= AVATAR_NODE_R + EDGE_PAD, "{node_x}");
    }

    #[test]
    fn a_junction_is_one_cubic_between_the_two_lane_centres_with_vertical_ends() {
        let node = (PAD_X + CW / 2.0, CH / 2.0);
        for (lane_x, edge_y) in [
            (node.0 + 4.0 * CW, CH),
            (node.0 + CW * 2.0, 0.0),
            (node.0 + 30.0 * CW, CH),
        ] {
            let c = junction_curve(node, lane_x, edge_y);
            assert_eq!(c.start, node);
            assert_eq!(c.end, (lane_x, edge_y));
            // Vertical tangents: each control point shares its end point's x.
            assert_eq!(c.c1.0, c.start.0);
            assert_eq!(c.c2.0, c.end.0);
            assert_ne!(c.c1.1, c.start.1);
            assert_ne!(c.c2.1, c.end.1);
            // No horizontal run: y is monotonic from the node to the edge.
            let mut prev = c.start.1;
            for i in 1..=40 {
                let y = c.at(i as f32 / 40.0).1;
                assert!((y - prev) * (edge_y - node.1) >= -1e-3, "y reverses at {i}");
                prev = y;
            }
        }
    }

    #[test]
    fn the_painted_part_starts_on_the_node_circle_and_is_the_same_curve() {
        let node = (PAD_X + CW / 2.0, CH / 2.0);
        let c = junction_curve(node, node.0 + 2.0 * CW, CH);
        let t = c.split_off_circle(AVATAR_NODE_R - 1.0);
        let d = ((t.start.0 - node.0).powi(2) + (t.start.1 - node.1).powi(2)).sqrt();
        assert!((d - (AVATAR_NODE_R - 1.0)).abs() < 0.05, "{d}");
        assert_eq!(t.end, c.end);
    }
}
