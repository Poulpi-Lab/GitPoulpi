//! Cascading submenus: when a submenu opens or closes under a moving pointer.
//!
//! The rules of a desktop context menu, without the drawing:
//!
//! - A submenu opens beside its parent row after the pointer rests [`HOVER_DELAY`] on that row; a
//!   click (or Right / Enter) opens it at once. The parent stays.
//! - The pointer may cross other rows of the parent on its way to an open submenu: while each move
//!   stays inside the triangle from where the pointer was to the submenu's near edge ([`aiming`]),
//!   nothing changes, and the row under the pointer takes over only once the pointer rests on it.
//! - A row of the parent the pointer rests on (away from the open submenu) closes that submenu after
//!   the delay, and opens its own when it has one.
//! - Leaving the menus closes nothing: a click outside, or Esc, does.
//!
//! Coordinates are plain `f32`, in whatever unit the frontend draws in: pixels for the desktop, cells
//! for the terminal. A terminal pointer is a whole cell, so the pointer's last position is an
//! [`Area`] (a cell; a point is an empty area) and every corner of it may be the triangle's apex: a
//! one-cell diagonal step would otherwise always fall outside a triangle whose apex is a single point.
//!
//! The state ([`Hover`]) is pure: the frontend tells it where the pointer moved and what is under it
//! ([`Under`]), asks it for its next deadline, and when that deadline passes takes the row that must
//! act ([`Hover::due`]) and opens or closes levels itself.

use std::time::{Duration, Instant};

/// How long the pointer rests on a row before its submenu opens (or before a row crossed on the way
/// to an open submenu takes over).
pub const HOVER_DELAY: Duration = Duration::from_millis(250);

/// A point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

/// A rectangle, `left <= x < right`, `top <= y < bottom`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Area {
    /// The empty area at `p` (a desktop pointer).
    pub fn point(p: Pt) -> Self {
        Area {
            left: p.x,
            top: p.y,
            right: p.x,
            bottom: p.y,
        }
    }

    /// The cell at column `col`, row `row` (a terminal pointer, or a terminal rect of `w` x `h`).
    pub fn cells(col: u16, row: u16, w: u16, h: u16) -> Self {
        Area {
            left: f32::from(col),
            top: f32::from(row),
            right: f32::from(col) + f32::from(w),
            bottom: f32::from(row) + f32::from(h),
        }
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    pub fn center(&self) -> Pt {
        Pt {
            x: (self.left + self.right) / 2.0,
            y: (self.top + self.bottom) / 2.0,
        }
    }

    fn corners(&self) -> [Pt; 4] {
        let p = |x, y| Pt { x, y };
        [
            p(self.left, self.top),
            p(self.right, self.top),
            p(self.left, self.bottom),
            p(self.right, self.bottom),
        ]
    }
}

/// Whether the pointer, moving from `from` to `to`, heads for `panel` (an open submenu): `to` is
/// inside the triangle from a corner of `from` to the panel's near edge, or inside the panel.
pub fn aiming(from: Area, to: Pt, panel: Area) -> bool {
    if panel.contains(to) {
        return true;
    }
    let edge_x = if panel.left >= from.right {
        panel.left
    } else if panel.right <= from.left {
        panel.right
    } else {
        return false;
    };
    let (b, c) = (
        Pt {
            x: edge_x,
            y: panel.top,
        },
        Pt {
            x: edge_x,
            y: panel.bottom,
        },
    );
    from.corners()
        .into_iter()
        .any(|a| a != to && in_triangle(to, a, b, c))
}

/// Whether `p` is inside the triangle `a b c` (its edges count as inside).
fn in_triangle(p: Pt, a: Pt, b: Pt, c: Pt) -> bool {
    let side = |p: Pt, q: Pt, r: Pt| (p.x - r.x) * (q.y - r.y) - (q.x - r.x) * (p.y - r.y);
    let d1 = side(p, a, b);
    let d2 = side(p, b, c);
    let d3 = side(p, c, a);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// What the frontend's menu tells the cascade about its levels, as they were last drawn.
pub trait Levels {
    /// How many levels are open (1: no submenu).
    fn open(&self) -> usize;
    /// The row of level `depth` whose submenu is open.
    fn opened_from(&self, depth: usize) -> Option<usize>;
    /// Whether row `row` of level `depth` opens a submenu.
    fn is_submenu(&self, depth: usize, row: usize) -> bool;
    /// Where level `depth` was drawn.
    fn panel(&self, depth: usize) -> Option<Area>;
}

/// What the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    /// Row `row` of level `depth`.
    Row { depth: usize, row: usize },
    /// Level `depth`, but none of its rows (its frame).
    Level(usize),
    /// None of the levels.
    Outside,
}

/// A row that acts once the pointer has rested on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending {
    pub depth: usize,
    pub row: usize,
    pub due: Instant,
}

/// The hover state of a cascading menu.
#[derive(Debug, Clone, Default)]
pub struct Hover {
    /// The pointer's last position over the menu.
    last: Option<Area>,
    pending: Option<Pending>,
}

impl Hover {
    /// The pointer moved to `at`, over `under`.
    pub fn moved(&mut self, at: Area, under: Under, levels: &impl Levels, now: Instant) {
        let from = self.last.replace(at);
        let (depth, row) = match under {
            Under::Outside | Under::Level(_) => {
                self.pending = None;
                return;
            }
            Under::Row { depth, row } => (depth, row),
        };
        let child_open = levels.open() > depth + 1;
        if child_open && levels.opened_from(depth) == Some(row) {
            // Back on the row whose submenu is open: nothing to change.
            self.pending = None;
            return;
        }
        let restart = |due| Some(Pending { depth, row, due });
        if child_open {
            let heading = from
                .zip(levels.panel(depth + 1))
                .is_some_and(|(from, panel)| aiming(from, at.center(), panel));
            if heading {
                // On the way to the open submenu: the row crossed acts only once the pointer
                // stops moving.
                self.pending = restart(now + HOVER_DELAY);
                return;
            }
        } else if !levels.is_submenu(depth, row) {
            self.pending = None;
            return;
        }
        if self.pending.map(|p| (p.depth, p.row)) != Some((depth, row)) {
            self.pending = restart(now + HOVER_DELAY);
        }
    }

    /// When the pending row acts, if one does.
    pub fn deadline(&self) -> Option<Instant> {
        self.pending.map(|p| p.due)
    }

    /// The row that acts now, `(depth, row)`: the frontend closes every level under `depth`, then
    /// opens that row's submenu when it has one. `None` before the deadline, or when the row has
    /// nothing to do (its submenu is already the open one, or its level is closed).
    pub fn due(&mut self, now: Instant, levels: &impl Levels) -> Option<(usize, usize)> {
        let p = self.pending.filter(|p| p.due <= now)?;
        self.pending = None;
        if p.depth >= levels.open() {
            return None;
        }
        let child_open = levels.open() > p.depth + 1;
        if child_open && levels.opened_from(p.depth) == Some(p.row) {
            return None;
        }
        if !child_open && !levels.is_submenu(p.depth, p.row) {
            return None;
        }
        Some((p.depth, p.row))
    }

    /// Forgets the pending row (a click or a key acted instead).
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// Forgets everything (another menu).
    pub fn reset(&mut self) {
        *self = Hover::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Pt {
        Pt { x, y }
    }

    fn b(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    /// The desktop's case, with a point for a pointer.
    #[test]
    fn a_move_toward_the_submenu_is_aiming_and_one_away_from_it_is_not() {
        let sub = b(300.0, 100.0, 200.0, 200.0);
        let from = Area::point(p(200.0, 110.0));
        assert!(aiming(from, p(220.0, 130.0), sub), "down-right, toward it");
        assert!(!aiming(from, p(200.0, 140.0), sub), "straight down");
        assert!(!aiming(from, p(180.0, 112.0), sub), "left");
        assert!(aiming(from, p(310.0, 250.0), sub), "inside it");
        let left = b(0.0, 100.0, 150.0, 200.0);
        assert!(aiming(from, p(180.0, 130.0), left), "a submenu on the left");
        assert!(!aiming(from, p(220.0, 130.0), left));
    }

    /// In cells: a one-cell diagonal step toward the submenu aims, a step straight down does not.
    #[test]
    fn a_one_cell_diagonal_step_toward_the_submenu_aims_in_a_terminal() {
        // Parent row at y 5, pointer at column 30; the submenu at columns 40..60, rows 4..10.
        let sub = Area::cells(40, 4, 20, 6);
        let from = Area::cells(30, 5, 1, 1);
        assert!(aiming(from, Area::cells(31, 6, 1, 1).center(), sub));
        assert!(
            aiming(from, Area::cells(31, 5, 1, 1).center(), sub),
            "along the row"
        );
        assert!(
            !aiming(from, Area::cells(30, 6, 1, 1).center(), sub),
            "straight down"
        );
        assert!(
            !aiming(from, Area::cells(29, 6, 1, 1).center(), sub),
            "away"
        );
        assert!(
            !aiming(from, Area::cells(31, 9, 1, 1).center(), sub),
            "too steep"
        );
    }

    /// Two levels: rows 0..4 of level 0, row 2 a submenu, open or not.
    struct Two {
        open: bool,
    }

    impl Levels for Two {
        fn open(&self) -> usize {
            1 + usize::from(self.open)
        }
        fn opened_from(&self, depth: usize) -> Option<usize> {
            (self.open && depth == 0).then_some(2)
        }
        fn is_submenu(&self, depth: usize, row: usize) -> bool {
            depth == 0 && (row == 2 || row == 3)
        }
        fn panel(&self, depth: usize) -> Option<Area> {
            match depth {
                0 => Some(Area::cells(10, 0, 20, 6)),
                1 if self.open => Some(Area::cells(30, 2, 15, 6)),
                _ => None,
            }
        }
    }

    fn cell(col: u16, row: u16) -> Area {
        Area::cells(col, row, 1, 1)
    }

    #[test]
    fn resting_on_a_submenu_row_opens_it_after_the_delay() {
        let t = Instant::now();
        let closed = Two { open: false };
        let mut h = Hover::default();
        h.moved(cell(15, 3), Under::Row { depth: 0, row: 2 }, &closed, t);
        assert_eq!(h.deadline(), Some(t + HOVER_DELAY));
        assert_eq!(h.due(t + HOVER_DELAY / 2, &closed), None, "too early");
        // Moving along the same row does not restart the wait.
        h.moved(
            cell(16, 3),
            Under::Row { depth: 0, row: 2 },
            &closed,
            t + HOVER_DELAY / 2,
        );
        assert_eq!(h.due(t + HOVER_DELAY, &closed), Some((0, 2)));
        assert_eq!(h.deadline(), None, "acted once");
    }

    #[test]
    fn an_action_row_with_nothing_open_does_nothing() {
        let t = Instant::now();
        let closed = Two { open: false };
        let mut h = Hover::default();
        h.moved(cell(15, 1), Under::Row { depth: 0, row: 0 }, &closed, t);
        assert_eq!(h.deadline(), None);
    }

    #[test]
    fn leaving_the_row_before_the_delay_cancels_it() {
        let t = Instant::now();
        let closed = Two { open: false };
        let mut h = Hover::default();
        h.moved(cell(15, 3), Under::Row { depth: 0, row: 2 }, &closed, t);
        h.moved(cell(15, 1), Under::Row { depth: 0, row: 0 }, &closed, t);
        assert_eq!(h.due(t + HOVER_DELAY * 2, &closed), None);
        h.moved(cell(15, 3), Under::Row { depth: 0, row: 2 }, &closed, t);
        h.moved(cell(5, 3), Under::Outside, &closed, t);
        assert_eq!(
            h.due(t + HOVER_DELAY * 2, &closed),
            None,
            "outside: nothing"
        );
    }

    #[test]
    fn resting_on_another_row_closes_the_open_submenu_after_the_delay() {
        let t = Instant::now();
        let open = Two { open: true };
        let mut h = Hover::default();
        h.moved(cell(20, 3), Under::Row { depth: 0, row: 2 }, &open, t);
        assert_eq!(h.deadline(), None, "on the open row: nothing pending");
        // Straight up, away from the submenu, onto an action row.
        h.moved(cell(20, 1), Under::Row { depth: 0, row: 0 }, &open, t);
        assert_eq!(h.due(t + HOVER_DELAY / 2, &open), None);
        assert_eq!(h.due(t + HOVER_DELAY, &open), Some((0, 0)), "closes it");
    }

    #[test]
    fn moving_inside_the_triangle_keeps_the_submenu_until_the_pointer_rests() {
        let t = Instant::now();
        let open = Two { open: true };
        let mut h = Hover::default();
        h.moved(cell(20, 3), Under::Row { depth: 0, row: 2 }, &open, t);
        // Diagonally down-right onto row 3 (another submenu row), then along it toward the submenu:
        // every move aims, so the wait restarts each time.
        let mut now = t;
        h.moved(cell(21, 4), Under::Row { depth: 0, row: 3 }, &open, now);
        for col in 22..26 {
            now += HOVER_DELAY / 2;
            assert_eq!(h.due(now, &open), None, "still travelling at column {col}");
            h.moved(cell(col, 4), Under::Row { depth: 0, row: 3 }, &open, now);
        }
        // Into the submenu: the crossed row is forgotten.
        h.moved(cell(31, 4), Under::Row { depth: 1, row: 1 }, &open, now);
        assert_eq!(h.due(now + HOVER_DELAY * 4, &open), None);
        // The same row reached by a move that does not aim (straight down) takes over after the
        // delay, while the pointer keeps moving along it.
        let mut h = Hover::default();
        h.moved(cell(20, 3), Under::Row { depth: 0, row: 2 }, &open, t);
        h.moved(cell(20, 4), Under::Row { depth: 0, row: 3 }, &open, t);
        h.moved(
            cell(19, 4),
            Under::Row { depth: 0, row: 3 },
            &open,
            t + HOVER_DELAY / 2,
        );
        assert_eq!(h.due(t + HOVER_DELAY, &open), Some((0, 3)));
    }

    #[test]
    fn the_frame_of_a_level_cancels() {
        let t = Instant::now();
        let closed = Two { open: false };
        let mut h = Hover::default();
        h.moved(cell(15, 3), Under::Row { depth: 0, row: 2 }, &closed, t);
        h.moved(cell(10, 3), Under::Level(0), &closed, t);
        assert_eq!(h.due(t + HOVER_DELAY, &closed), None);
    }
}
