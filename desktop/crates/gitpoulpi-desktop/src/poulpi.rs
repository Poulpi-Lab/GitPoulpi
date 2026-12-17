//! The smooth vector Poulpi of the desktop (the owner-approved exception to "the desktop draws like the
//! terminal UI": the terminal keeps its 16 x 16 sprite). Pure geometry and animation maths with no toolkit
//! in it, so it is unit-tested here and drawn twice: live by `info.rs` (GPUI paths) and once, static, by
//! `poulpi_icon.rs` (the title bar and the shortcut icons).
//!
//! Everything is in the units of the approved reference drawing (an SVG with a viewBox of about 160 units):
//! head, four tentacles with coloured tips, highlight, eyes, cheeks and mouth. A [`Scene`] is a list of
//! [`Layer`]s: one colour, one opacity, several closed polygons filled with the non-zero rule. A stroke is
//! turned into polygons here (quads along the flattened curve plus round caps and joins), BEFORE the pose
//! transform, so the squash of a spin thins the lines like the SVG transform did.
//!
//! The animation ([`Poulpi`]) is a state machine on a caller-supplied clock in milliseconds: idle swim
//! (bob, tilt, squash, tentacle sway), pupils gliding toward a target, the colour-change spin (800 ms,
//! eased, horizontal scale `|cos(pi e)|`, the colourway swaps at the half, the tentacles wave twice) and
//! the bubbles (every 6 to 10 s, the mouth becomes an "o").

use std::f32::consts::PI;

/// An sRGB colour.
pub type Rgb = (u8, u8, u8);
/// A point in drawing units.
pub type Pt = (f32, f32);

/// The area of the drawing the live About view shows (room for the bob and the bubbles).
pub const LIVE_VIEW: (f32, f32, f32, f32) = (-14.0, -14.0, 188.0, 188.0);
/// The area the static icons show.
pub const ICON_VIEW: (f32, f32, f32, f32) = (-8.0, -8.0, 176.0, 176.0);

/// How long the colour-change spin takes.
pub const SPIN_MS: f64 = 800.0;
/// Tentacle waves during one spin.
pub const WAVES: f32 = 2.0;
/// The largest distance a pupil leaves its rest place, in drawing units.
pub const LOOK_MAX: f32 = 4.6;
/// Pupil rest places (bottom right of each eye) and the eyes' centres.
pub const PUPIL_REST: [Pt; 2] = [(54.0, 64.5), (114.0, 64.5)];
pub const EYE_CENTRES: [Pt; 2] = [(50.0, 60.0), (110.0, 60.0)];
/// The easing of a pupil toward its target, per frame.
pub const LOOK_EASE: f32 = 0.25;

const TB: [[f32; 8]; 4] = [
    [36.0, 92.0, 32.0, 112.0, 18.0, 124.0, 15.0, 146.0],
    [60.0, 96.0, 60.0, 114.0, 53.0, 126.0, 52.0, 146.0],
    [100.0, 96.0, 100.0, 114.0, 107.0, 126.0, 108.0, 146.0],
    [124.0, 92.0, 128.0, 112.0, 142.0, 124.0, 145.0, 146.0],
];

/// The colours of one colourway (the shared table's `Way`, parsed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub body: Rgb,
    pub light: Rgb,
    pub ink: Rgb,
    pub cheek: Rgb,
    pub tips: [Rgb; 4],
}

impl Palette {
    pub fn from_way(way: &gitpoulpi_link::logo_colors::Way) -> Self {
        use gitpoulpi_link::logo_colors::hex;
        Self {
            body: hex(&way.body),
            light: hex(&way.light),
            ink: hex(&way.ink),
            cheek: hex(&way.cheek),
            tips: [
                hex(&way.tips[0]),
                hex(&way.tips[1]),
                hex(&way.tips[2]),
                hex(&way.tips[3]),
            ],
        }
    }
}

/// One colour, one opacity, closed polygons filled together with the non-zero rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub color: Rgb,
    pub alpha: f32,
    pub polys: Vec<Vec<Pt>>,
}

impl Layer {
    fn new(color: Rgb, alpha: f32) -> Self {
        Self {
            color,
            alpha,
            polys: Vec::new(),
        }
    }

    /// Adds a polygon, wound the one way every polygon of a layer is (opposite windings would cancel where
    /// the pieces of a stroke overlap).
    fn push(&mut self, mut poly: Vec<Pt>) {
        if poly.len() < 3 {
            return;
        }
        if signed_area(&poly) > 0.0 {
            poly.reverse();
        }
        self.polys.push(poly);
    }
}

fn signed_area(p: &[Pt]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x0, y0) = p[i];
        let (x1, y1) = p[(i + 1) % p.len()];
        a += x0 * y1 - x1 * y0;
    }
    a / 2.0
}

/// What to draw: the layers back to front and the area of the drawing they sit in.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub view: (f32, f32, f32, f32),
    pub layers: Vec<Layer>,
}

/// An affine map `(a b c d e f)` as in SVG: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f32; 6]);

impl Affine {
    pub const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn mul(self, o: Affine) -> Affine {
        let [a1, b1, c1, d1, e1, f1] = self.0;
        let [a2, b2, c2, d2, e2, f2] = o.0;
        Affine([
            a1 * a2 + c1 * b2,
            b1 * a2 + d1 * b2,
            a1 * c2 + c1 * d2,
            b1 * c2 + d1 * d2,
            a1 * e2 + c1 * f2 + e1,
            b1 * e2 + d1 * f2 + f1,
        ])
    }

    fn translate(x: f32, y: f32) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    fn rotate_deg(deg: f32) -> Affine {
        let (s, c) = deg.to_radians().sin_cos();
        Affine([c, s, -s, c, 0.0, 0.0])
    }

    fn scale(x: f32, y: f32) -> Affine {
        Affine([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    pub fn apply(&self, (x, y): Pt) -> Pt {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    /// The pose of the drawing: about its centre (80, 80), shifted by `bob`, tilted, squashed.
    pub fn pose(bob: f32, tilt_deg: f32, sx: f32, sy: f32) -> Affine {
        Affine::translate(80.0, 80.0 + bob)
            .mul(Affine::rotate_deg(tilt_deg))
            .mul(Affine::scale(sx, sy))
            .mul(Affine::translate(-80.0, -80.0))
    }
}

// ---- curves and strokes into polygons --------------------------------------------------------------

fn cubic(p: [Pt; 4], t: f32) -> Pt {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0,
        a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1,
    )
}

fn flatten(p: [Pt; 4], n: usize) -> Vec<Pt> {
    (0..=n).map(|i| cubic(p, i as f32 / n as f32)).collect()
}

fn quad_to_cubic(p0: Pt, c: Pt, p1: Pt) -> [Pt; 4] {
    let at = |a: Pt, b: Pt| (a.0 + (b.0 - a.0) * 2.0 / 3.0, a.1 + (b.1 - a.1) * 2.0 / 3.0);
    [p0, at(p0, c), at(p1, c), p1]
}

/// The polygon of an ellipse of radii `rx` and `ry` at `c`, turned by `deg`.
fn ellipse(c: Pt, rx: f32, ry: f32, deg: f32, n: usize) -> Vec<Pt> {
    let rot = Affine::rotate_deg(deg);
    (0..n)
        .map(|i| {
            let a = 2.0 * PI * i as f32 / n as f32;
            let (x, y) = rot.apply((rx * a.cos(), ry * a.sin()));
            (c.0 + x, c.1 + y)
        })
        .collect()
}

fn circle(c: Pt, r: f32) -> Vec<Pt> {
    ellipse(c, r, r, 0.0, 48)
}

/// Radius of a tentacle's round coloured tip, and how far its centre sits back from the tentacle's end:
/// a disc a little wider than the tentacle (15), inside the ink outline (30).
const TIP_R: f32 = 9.0;
const TIP_BACK: f32 = 2.5;

/// The round tip of a tentacle whose last segment is `tip` (`[inner point, end]`).
pub fn tip_disc(tip: [Pt; 2]) -> (Pt, f32) {
    let [a, e] = tip;
    let (dx, dy) = (e.0 - a.0, e.1 - a.1);
    let n = dx.hypot(dy).max(1e-6);
    ((e.0 - dx / n * TIP_BACK, e.1 - dy / n * TIP_BACK), TIP_R)
}

/// A line of `width` along `pts` with round caps and joins, as polygons: a quad per segment and a disc at
/// every vertex. Even a slight turn leaves a wedge-shaped notch between two quads on its outer side: a disc
/// at each vertex fills it, so a flattened curve keeps a smooth edge. `closed` joins the last point to the
/// first.
fn stroke(layer: &mut Layer, pts: &[Pt], width: f32, closed: bool) {
    let h = width / 2.0;
    let n = pts.len();
    if n == 0 {
        return;
    }
    let segs = if closed { n } else { n.saturating_sub(1) };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if len < 1e-6 {
            continue;
        }
        let (nx, ny) = (-dy / len * h, dx / len * h);
        layer.push(vec![
            (a.0 + nx, a.1 + ny),
            (b.0 + nx, b.1 + ny),
            (b.0 - nx, b.1 - ny),
            (a.0 - nx, a.1 - ny),
        ]);
    }
    for p in pts {
        layer.push(circle(*p, h));
    }
}

/// The head: a closed shape of cubics and one quadratic, flattened.
fn head() -> Vec<Pt> {
    let c = |a: [Pt; 4]| flatten(a, 24);
    let mut v = Vec::new();
    let mut part = |mut p: Vec<Pt>| {
        p.pop();
        v.extend(p);
    };
    part(c([(80.0, 6.0), (38.0, 6.0), (13.0, 36.0), (13.0, 72.0)]));
    part(c([
        (13.0, 72.0),
        (13.0, 88.0),
        (19.0, 100.0),
        (28.0, 106.0),
    ]));
    part(flatten(
        quad_to_cubic((28.0, 106.0), (80.0, 124.0), (132.0, 106.0)),
        32,
    ));
    part(c([
        (132.0, 106.0),
        (141.0, 100.0),
        (147.0, 88.0),
        (147.0, 72.0),
    ]));
    part(c([(147.0, 72.0), (147.0, 36.0), (122.0, 6.0), (80.0, 6.0)]));
    v
}

// ---- the scene ---------------------------------------------------------------------------------------

/// What `scene` draws.
#[derive(Clone, Debug)]
pub struct Frame {
    pub palette: Palette,
    /// The pose of the octopus (the bubbles are not in it).
    pub pose: Affine,
    /// Tentacle sway: time (radians), amplitude and phase, as the reference's `tentacles()`.
    pub sway: (f32, f32, f32),
    /// Pupil centres.
    pub pupils: [Pt; 2],
    /// The mouth is an "o" (blowing).
    pub mouth_open: bool,
    pub bubbles: Vec<BubbleDraw>,
    pub view: (f32, f32, f32, f32),
}

/// One bubble to draw: centre, radius, opacity of the whole bubble.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleDraw {
    pub at: Pt,
    pub r: f32,
    pub alpha: f32,
}

impl Frame {
    /// The octopus at rest: no sway, no pose, pupils at rest, closed mouth.
    pub fn rest(palette: Palette) -> Self {
        Self {
            palette,
            pose: Affine::IDENTITY,
            sway: (0.0, 0.0, 0.0),
            pupils: PUPIL_REST,
            mouth_open: false,
            bubbles: Vec::new(),
            view: ICON_VIEW,
        }
    }
}

/// The tentacle `i` curve and its tip segment for the sway `(time, amp, phase)`.
pub fn tentacle(i: usize, (time, amp, phase): (f32, f32, f32)) -> ([Pt; 4], [Pt; 2]) {
    let [x0, y0, c1x, c1y, c2x, c2y, ex, ey] = TB[i];
    let s = (time + phase + i as f32 * 1.3).sin();
    let s2 = (time * 1.1 + phase + i as f32 * 1.3 + 0.9).sin();
    let inward = if i < 2 { 1.0 } else { -1.0 } * amp * 0.35 * (1.0 + (time * 0.5 + phase).sin());
    let c2 = c2x + s * amp * 0.6 + inward * 0.5;
    let e = (ex + s2 * amp + inward, ey - s2.abs() * amp * 0.25);
    let curve = [(x0, y0), (c1x + s * amp * 0.2, c1y), (c2, c2y), e];
    let (dx, dy) = (e.0 - c2, e.1 - c2y);
    let n = dx.hypot(dy).max(1e-6);
    (curve, [(e.0 - dx / n * 10.0, e.1 - dy / n * 10.0), e])
}

/// The whole drawing of a frame.
pub fn scene(f: &Frame) -> Scene {
    let p = &f.palette;
    let mut ink = Layer::new(p.ink, 1.0);
    let mut body = Layer::new(p.body, 1.0);
    let mut tips: Vec<Layer> = p.tips.iter().map(|c| Layer::new(*c, 1.0)).collect();
    let mut light = Layer::new(p.light, 1.0);
    let mut white = Layer::new((255, 255, 255), 1.0);
    let mut eyes = Layer::new(p.ink, 1.0);
    let mut cheek = Layer::new(p.cheek, 1.0);
    let head = head();
    let mut curves = Vec::new();
    for i in 0..4 {
        let (curve, tip) = tentacle(i, f.sway);
        curves.push((flatten(curve, 20), tip));
    }
    // Outlines: the tentacles at 30, the head filled and stroked at 14, all in the ink.
    for (c, _) in &curves {
        stroke(&mut ink, c, 30.0, false);
    }
    ink.push(head.clone());
    stroke(&mut ink, &head, 14.0, true);
    // Fills: the tentacles at 15 and the head, in the body colour; the round tips over them.
    for (c, _) in &curves {
        stroke(&mut body, c, 15.0, false);
    }
    body.push(head);
    // Round tips: a disc each (a stroke along the last segment drew an oval).
    for (i, (_, tip)) in curves.iter().enumerate() {
        let (c, r) = tip_disc(*tip);
        tips[i].push(circle(c, r));
    }
    light.push(ellipse((48.0, 30.0), 13.0, 7.0, -38.0, 24));
    // Eyes: white, an ink ring of 3.5 over the edge, the pupils; cheeks; the mouth.
    for (i, c) in [(50.0, 60.0), (110.0, 60.0)].into_iter().enumerate() {
        let eye = ellipse(c, 11.0, 12.0, 0.0, 32);
        white.push(eye.clone());
        stroke(&mut eyes, &eye, 3.5, true);
        eyes.push(circle(f.pupils[i], 6.0));
    }
    cheek.push(ellipse((33.0, 78.0), 8.0, 5.0, 0.0, 20));
    cheek.push(ellipse((127.0, 78.0), 8.0, 5.0, 0.0, 20));
    if f.mouth_open {
        eyes.push(ellipse((80.0, 86.0), 3.6, 4.2, 0.0, 20));
    } else {
        stroke(
            &mut eyes,
            &flatten(quad_to_cubic((72.0, 84.0), (80.0, 90.0), (88.0, 84.0)), 8),
            3.5,
            false,
        );
    }
    let mut layers = vec![ink, body];
    layers.extend(tips);
    layers.extend([light, white, eyes, cheek]);
    for l in &mut layers {
        for poly in &mut l.polys {
            for pt in poly.iter_mut() {
                *pt = f.pose.apply(*pt);
            }
        }
    }
    // Bubbles sit outside the pose: a faint white disc, an ink ring, a highlight.
    for b in &f.bubbles {
        let mut disc = Layer::new((255, 255, 255), 0.35 * b.alpha);
        disc.push(circle(b.at, b.r));
        let mut ring = Layer::new(p.ink, b.alpha);
        stroke(&mut ring, &circle(b.at, b.r), 1.6, true);
        let mut spark = Layer::new((255, 255, 255), 0.9 * b.alpha);
        spark.push(circle(
            (b.at.0 - b.r * 0.35, b.at.1 - b.r * 0.35),
            b.r * 0.22,
        ));
        layers.extend([disc, ring, spark]);
    }
    Scene {
        view: f.view,
        layers,
    }
}

// ---- animation -----------------------------------------------------------------------------------------

/// A small deterministic generator (SplitMix64): the bubbles' randomness, seedable by the tests.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// `ease(t)`: in and out, quadratic.
pub fn ease(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

#[derive(Clone, Debug)]
struct Bubble {
    t0: f64,
    x: f32,
    side: f32,
    y0: Option<f32>,
    r: f32,
    ph: f32,
    life: f32,
}

#[derive(Clone, Copy, Debug)]
struct SpinRun {
    t0: f64,
    from: usize,
    to: usize,
}

/// What the last frame computed, for the view and the tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinView {
    /// The colourway on show (the one the spin comes from until the half, then the one it goes to).
    pub way: usize,
    /// Horizontal scale of the drawing.
    pub scale: f32,
    /// How far through the spin, 0 to 1.
    pub t: f32,
}

/// The animated Poulpi: the state a frame needs, on a clock in milliseconds.
#[derive(Clone, Debug)]
pub struct Poulpi {
    way: usize,
    spin: Option<SpinRun>,
    pupils: [Pt; 2],
    look_to: Option<[Pt; 2]>,
    bubbles: Vec<Bubble>,
    next_blow: f64,
    blowing: Option<f64>,
    rng: Rng,
    frame: Option<Frame>,
    spin_view: Option<SpinView>,
}

impl Poulpi {
    /// A Poulpi in colourway `way`; the first bubbles come 2.5 s after `now`.
    pub fn new(way: usize, now: f64, seed: u64) -> Self {
        Self {
            way,
            spin: None,
            pupils: PUPIL_REST,
            look_to: None,
            bubbles: Vec::new(),
            next_blow: now + 2500.0,
            blowing: None,
            rng: Rng::new(seed),
            frame: None,
            spin_view: None,
        }
    }

    /// The colourway on show now.
    pub fn way(&self) -> usize {
        self.way
    }

    pub fn spinning(&self) -> bool {
        self.spin.is_some()
    }

    pub fn spin_view(&self) -> Option<SpinView> {
        self.spin_view
    }

    pub fn pupils(&self) -> [Pt; 2] {
        self.pupils
    }

    pub fn bubble_count(&self) -> usize {
        self.bubbles.len()
    }

    pub fn mouth_open(&self) -> bool {
        self.blowing.is_some()
    }

    pub fn last_frame(&self) -> Option<&Frame> {
        self.frame.as_ref()
    }

    /// Shows colourway `way` outright (a spin running is cancelled).
    pub fn set_way(&mut self, way: usize) {
        self.way = way;
        self.spin = None;
        self.spin_view = None;
    }

    /// Starts a spin from the colourway on show to `to` (a spin already running is left alone).
    pub fn start_spin(&mut self, now: f64, to: usize) {
        if self.spin.is_none() {
            self.spin = Some(SpinRun {
                t0: now,
                from: self.way,
                to,
            });
        }
    }

    /// Where the pointer is, in drawing units (`None`: out of the window, the pupils go back to rest).
    pub fn look_at(&mut self, pointer: Option<Pt>) {
        self.look_to = pointer.map(|(px, py)| {
            let mut t = PUPIL_REST;
            for (i, (ex, ey)) in EYE_CENTRES.into_iter().enumerate() {
                let (dx, dy) = (px - ex, py - ey);
                let d = dx.hypot(dy).max(1e-6);
                let m = LOOK_MAX.min(d / 14.0);
                t[i] = (ex + dx / d * m, ey + dy / d * m * 1.1);
            }
            t
        });
    }

    /// Computes the frame at `now` (ms) and returns the colourway a finished spin landed on, if one did.
    pub fn frame(&mut self, now: f64, palette_of: &dyn Fn(usize) -> Palette) -> Option<usize> {
        let sec = (now / 1000.0) as f32;
        let (mut sx, mut wig, mut landed) = (1.0_f32, 0.0_f32, None);
        self.spin_view = None;
        if let Some(sp) = self.spin {
            let t = (((now - sp.t0) / SPIN_MS) as f32).clamp(0.0, 1.0);
            let e = ease(t);
            sx = (PI * e).cos().abs().max(0.02);
            self.way = if e < 0.5 { sp.from } else { sp.to };
            wig = (t * WAVES * 2.0 * PI).sin() * (1.0 - t * 0.3);
            self.spin_view = Some(SpinView {
                way: self.way,
                scale: sx,
                t,
            });
            if t >= 1.0 {
                self.way = sp.to;
                self.spin = None;
                landed = Some(sp.to);
            }
        }
        let bob = (sec * 2.2).sin() * 3.2;
        let tilt = (sec * 1.1).sin() * 2.0;
        let sy = 1.0 + (sec * 2.2 + 1.2).sin() * 0.015;
        let sway = (sec * 2.2, 3.4 + wig.abs() * 7.0, wig * 2.5);
        let bubbles = self.blow(now, bob);
        for (c, to) in self
            .pupils
            .iter_mut()
            .zip(self.look_to.unwrap_or(PUPIL_REST))
        {
            c.0 += (to.0 - c.0) * LOOK_EASE;
            c.1 += (to.1 - c.1) * LOOK_EASE;
        }
        self.frame = Some(Frame {
            palette: palette_of(self.way),
            pose: Affine::pose(bob, tilt, sx, sy),
            sway,
            pupils: self.pupils,
            mouth_open: self.blowing.is_some(),
            bubbles,
            view: LIVE_VIEW,
        });
        landed
    }

    /// The bubbles: starts a blow when it is time (never during a spin), keeps the mouth round while it
    /// lasts, and returns what to draw.
    fn blow(&mut self, now: f64, bob: f32) -> Vec<BubbleDraw> {
        if now >= self.next_blow && self.spin.is_none() {
            self.blowing = Some(now);
            self.next_blow = now + 6000.0 + f64::from(self.rng.next_f32()) * 4000.0;
            let n = 2 + (self.rng.next_f32() * 3.0) as usize;
            let side = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
            for i in 0..n {
                let t0 = now + 180.0 + i as f64 * (240.0 + f64::from(self.rng.next_f32()) * 160.0);
                let r = 3.6 + self.rng.next_f32() * 3.2;
                let ph = self.rng.next_f32() * 6.0;
                let life = 2600.0 + self.rng.next_f32() * 900.0;
                self.bubbles.push(Bubble {
                    t0,
                    x: 80.0 + side * 4.0,
                    side,
                    y0: None,
                    r,
                    ph,
                    life,
                });
            }
        }
        let open = self
            .blowing
            .is_some_and(|b| now - b < 900.0 + self.bubbles.len() as f64 * 120.0);
        if !open {
            self.blowing = None;
        }
        let mut draw = Vec::new();
        let mut i = self.bubbles.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.bubbles[i];
            let age = (now - b.t0) as f32;
            if age < 0.0 {
                continue;
            }
            let y0 = *b.y0.get_or_insert(86.0 + bob);
            let t = age / b.life;
            if t >= 1.0 {
                self.bubbles.remove(i);
                continue;
            }
            let y = y0 - age * 0.05;
            let x = b.x
                + b.side * (age * 0.04 + age * age * 0.000_006)
                + (age / 260.0 + b.ph).sin() * 2.4 * (t * 3.0).min(1.0);
            let pop = if t > 0.88 { (t - 0.88) / 0.12 } else { 0.0 };
            let r = b.r * (1.0 + t * 0.6) * (1.0 + pop * 0.6);
            draw.push(BubbleDraw {
                at: (x, y),
                r,
                alpha: (age / 150.0).min(1.0) * (1.0 - pop),
            });
        }
        draw
    }

    /// The scene of the last frame.
    pub fn scene(&self) -> Option<Scene> {
        self.frame.as_ref().map(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal(n: usize) -> Palette {
        let c = |k: u8| (k.wrapping_mul(n as u8 + 1), 10, 20);
        Palette {
            body: c(1),
            light: c(2),
            ink: c(3),
            cheek: c(4),
            tips: [c(5), c(6), c(7), c(8)],
        }
    }

    fn bounds(s: &Scene) -> (f32, f32, f32, f32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for l in &s.layers {
            for p in l.polys.iter().flatten() {
                b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
            }
        }
        b
    }

    #[test]
    fn the_rest_scene_fits_the_icon_view_and_uses_every_palette_colour() {
        let s = scene(&Frame::rest(pal(0)));
        let (x0, y0, x1, y1) = bounds(&s);
        let (vx, vy, vw, vh) = ICON_VIEW;
        assert!(
            x0 >= vx && y0 >= vy && x1 <= vx + vw && y1 <= vy + vh,
            "{:?}",
            (x0, y0, x1, y1)
        );
        // The tentacle outlines reach 15 - 15 = 0 on the left and 145 + 15 = 160 on the right.
        assert!(x0 < 1.0 && x1 > 159.0, "{x0} {x1}");
        let p = pal(0);
        for c in [
            p.body,
            p.light,
            p.ink,
            p.cheek,
            p.tips[0],
            p.tips[3],
            (255, 255, 255),
        ] {
            assert!(s.layers.iter().any(|l| l.color == c), "{c:?}");
        }
    }

    #[test]
    fn every_polygon_of_a_layer_winds_the_same_way() {
        for l in scene(&Frame::rest(pal(1))).layers {
            assert!(l.polys.iter().all(|p| signed_area(p) < 0.0));
        }
    }

    #[test]
    fn the_untouched_tentacles_are_the_reference_curves() {
        for (i, tb) in TB.iter().enumerate() {
            let (c, tip) = tentacle(i, (0.0, 0.0, 0.0));
            assert_eq!(c[0], (tb[0], tb[1]));
            assert_eq!(c[3], (tb[6], tb[7]));
            assert_eq!(tip[1], c[3]);
            // The tip is 10 units long and ends the curve.
            let d = (tip[1].0 - tip[0].0).hypot(tip[1].1 - tip[0].1);
            assert!((d - 10.0).abs() < 1e-3, "{d}");
        }
    }

    fn inside(p: Pt, poly: &[Pt]) -> bool {
        let mut hit = false;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                hit = !hit;
            }
        }
        hit
    }

    #[test]
    fn each_tip_is_a_round_disc() {
        let p = pal(0);
        let s = scene(&Frame::rest(p));
        for (i, colour) in p.tips.iter().enumerate() {
            let layer = s.layers.iter().find(|l| l.color == *colour).unwrap();
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for q in layer.polys.iter().flatten() {
                (x0, y0, x1, y1) = (x0.min(q.0), y0.min(q.1), x1.max(q.0), y1.max(q.1));
            }
            let (w, h) = (x1 - x0, y1 - y0);
            assert!((w - h).abs() < 0.2, "tip {i} is {w} x {h}: an oval");
        }
    }

    #[test]
    fn the_outlines_have_no_notches_where_the_curve_turns() {
        // Just inside the outer edge of the head's outline, along the outward bisector of each vertex: a
        // quad per segment alone leaves a wedge-shaped gap there.
        let s = scene(&Frame::rest(pal(0)));
        let ink = &s.layers[0];
        let head = head();
        let n = head.len();
        let mut gaps = Vec::new();
        for i in 0..n {
            let (prev, p, next) = (head[(i + n - 1) % n], head[i], head[(i + 1) % n]);
            let norm = |a: Pt, b: Pt| {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l = dx.hypot(dy).max(1e-6);
                (dx / l, dy / l)
            };
            let (d1, d2) = (norm(prev, p), norm(p, next));
            // Both sides of the bisector: the inner one is under the filled head anyway.
            let (bx, by) = (d1.1 + d2.1, -(d1.0 + d2.0));
            let bl = bx.hypot(by);
            if bl < 1e-3 {
                continue;
            }
            for side in [6.8, -6.8] {
                let probe = (p.0 + bx / bl * side, p.1 + by / bl * side);
                if !ink.polys.iter().any(|poly| inside(probe, poly)) {
                    gaps.push(i);
                }
            }
        }
        assert!(gaps.is_empty(), "notches at vertices {gaps:?}");
    }

    #[test]
    fn the_sway_moves_the_tentacle_ends() {
        let (rest, _) = tentacle(0, (0.0, 0.0, 0.0));
        let (moved, _) = tentacle(0, (1.0, 3.4, 0.0));
        assert_ne!(rest[3], moved[3]);
    }

    #[test]
    fn ease_runs_from_zero_to_one_through_a_half() {
        assert_eq!(ease(0.0), 0.0);
        assert!((ease(0.5) - 0.5).abs() < 1e-6);
        assert!((ease(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_spin_squashes_to_nothing_swaps_the_colour_at_the_half_and_lands() {
        let mut p = Poulpi::new(3, 0.0, 1);
        p.start_spin(1000.0, 4);
        assert!(p.frame(1000.0, &pal).is_none());
        let v = p.spin_view().unwrap();
        assert_eq!((v.way, v.scale), (3, 1.0));
        p.frame(1399.0, &pal);
        assert_eq!(p.spin_view().unwrap().way, 3);
        p.frame(1400.0, &pal);
        let v = p.spin_view().unwrap();
        assert_eq!(v.way, 4);
        assert!((v.scale - 0.02).abs() < 1e-3, "{}", v.scale);
        assert!(p.frame(1799.0, &pal).is_none());
        assert!(p.spinning());
        assert_eq!(p.frame(1800.0, &pal), Some(4));
        assert!(!p.spinning());
        assert_eq!(p.way(), 4);
    }

    #[test]
    fn a_spin_started_while_one_runs_is_ignored() {
        let mut p = Poulpi::new(0, 0.0, 1);
        p.start_spin(0.0, 1);
        p.start_spin(10.0, 2);
        assert_eq!(p.frame(800.0, &pal), Some(1));
    }

    #[test]
    fn the_tentacles_wave_more_during_a_spin() {
        let mut p = Poulpi::new(0, 0.0, 1);
        p.frame(0.0, &pal);
        let rest = p.last_frame().unwrap().sway.1;
        p.start_spin(100.0, 1);
        p.frame(200.0, &pal);
        assert!(p.last_frame().unwrap().sway.1 > rest + 1.0);
    }

    #[test]
    fn the_pupils_glide_toward_the_pointer_and_stop_within_the_limit() {
        let mut p = Poulpi::new(0, 0.0, 1);
        p.look_at(Some((-14.0, -14.0)));
        let first = p.pupils();
        p.frame(0.0, &pal);
        let one = p.pupils();
        // One frame moves a quarter of the way.
        let want = PUPIL_REST[0].0 + (target_x(-14.0, 0) - PUPIL_REST[0].0) * LOOK_EASE;
        assert!((one[0].0 - want).abs() < 1e-3, "{one:?} {want}");
        assert!(
            one[0].0 < first[0].0 && one[0].1 < first[0].1,
            "up and left"
        );
        for k in 1..60 {
            p.frame(k as f64 * 16.0, &pal);
        }
        let end = p.pupils();
        for (i, c) in EYE_CENTRES.into_iter().enumerate() {
            let off = (end[i].0 - c.0).hypot((end[i].1 - c.1) / 1.1);
            assert!(off <= LOOK_MAX + 0.01, "{off}");
        }
        // Out of the window the pupils return to the bottom right.
        p.look_at(None);
        for k in 0..60 {
            p.frame(2000.0 + k as f64 * 16.0, &pal);
        }
        let back = p.pupils();
        assert!(
            (back[0].0 - PUPIL_REST[0].0).abs() < 0.01
                && (back[1].1 - PUPIL_REST[1].1).abs() < 0.01
        );
    }

    fn target_x(px: f32, eye: usize) -> f32 {
        let (ex, ey) = EYE_CENTRES[eye];
        let (dx, dy) = (px - ex, -14.0 - ey);
        let d = dx.hypot(dy);
        ex + dx / d * LOOK_MAX.min(d / 14.0)
    }

    #[test]
    fn a_pointer_close_to_an_eye_moves_the_pupil_less_than_the_limit() {
        let mut p = Poulpi::new(0, 0.0, 1);
        p.look_at(Some((52.0, 60.0)));
        for k in 0..60 {
            p.frame(k as f64 * 16.0, &pal);
        }
        // Close to the eye's centre the pupil only leans: d / 14 of a unit toward the pointer.
        assert!(
            (p.pupils()[0].0 - (50.0 + 2.0 / 14.0)).abs() < 0.05,
            "{:?}",
            p.pupils()
        );
    }

    #[test]
    fn the_first_bubbles_come_after_two_and_a_half_seconds_and_the_mouth_rounds() {
        let mut p = Poulpi::new(0, 0.0, 7);
        p.frame(2400.0, &pal);
        assert_eq!(p.bubble_count(), 0);
        assert!(!p.mouth_open());
        p.frame(2500.0, &pal);
        let n = p.bubble_count();
        assert!((2..=4).contains(&n), "{n}");
        assert!(p.mouth_open());
        // Later they are drawn, rising; after their life they are gone and the mouth is closed again.
        p.frame(3300.0, &pal);
        let drawn = p.last_frame().unwrap().bubbles.clone();
        assert!(!drawn.is_empty());
        assert!(drawn.iter().all(|b| b.at.1 < 86.0 + 4.0));
        p.frame(7000.0, &pal);
        assert_eq!(p.bubble_count(), 0);
        assert!(!p.mouth_open());
    }

    #[test]
    fn bubbles_rise_toward_one_side_and_come_every_six_to_ten_seconds() {
        let mut p = Poulpi::new(0, 0.0, 3);
        p.frame(2500.0, &pal);
        let gap = p.next_blow - 2500.0;
        assert!((6000.0..=10000.0).contains(&gap), "{gap}");
        let mut xs = Vec::new();
        for t in [2900.0, 3400.0, 4000.0] {
            p.frame(t, &pal);
            for b in &p.last_frame().unwrap().bubbles {
                xs.push(b.at.0 - 80.0);
            }
        }
        assert!(
            xs.iter().all(|x| *x > 0.0) || xs.iter().all(|x| *x < 0.0),
            "{xs:?}"
        );
    }

    #[test]
    fn no_bubbles_start_during_a_spin() {
        let mut p = Poulpi::new(0, 0.0, 7);
        p.start_spin(2000.0, 1);
        p.frame(2600.0, &pal);
        assert_eq!(p.bubble_count(), 0);
        p.frame(2800.0, &pal);
        p.frame(2900.0, &pal);
        assert!(
            p.bubble_count() > 0,
            "the blow that was due starts once it landed"
        );
    }

    #[test]
    fn the_open_mouth_and_the_bubbles_change_the_scene() {
        let mut f = Frame::rest(pal(0));
        let closed = scene(&f);
        f.mouth_open = true;
        f.bubbles.push(BubbleDraw {
            at: (90.0, 70.0),
            r: 5.0,
            alpha: 1.0,
        });
        let open = scene(&f);
        assert_ne!(closed, open);
        assert_eq!(open.layers.len(), closed.layers.len() + 3);
    }

    #[test]
    fn the_pose_squashes_the_scene_horizontally() {
        let mut f = Frame::rest(pal(0));
        let wide = bounds(&scene(&f));
        f.pose = Affine::pose(0.0, 0.0, 0.02, 1.0);
        let thin = bounds(&scene(&f));
        assert!((thin.2 - thin.0) < (wide.2 - wide.0) * 0.05);
        assert!(((thin.3 - thin.1) - (wide.3 - wide.1)).abs() < 1.0);
    }
}
