//! Cascading submenus, shared by every context menu of the window (the ref menu, which also serves the
//! pane, file, hosting and toolbar menus, the commit menu and the tab menu). Desktop only, the owner's call:
//! the terminal UI keeps its drill-in.
//!
//! - A submenu opens beside its parent, right of it or left when the window has no room there, after the
//!   pointer rests [`HOVER_DELAY`] on its row; a click (or Right / Enter) opens it at once. The parent
//!   stays, its row lit.
//! - The pointer may cross other rows of the parent on its way to the submenu: while it moves inside the
//!   triangle from where it was to the submenu's near edge ([`aiming`]) nothing changes; a row it rests on
//!   takes over after the delay.
//! - Leaving the menus closes nothing: a click outside every level, or Esc (deepest level first), does.
//!
//! A menu view keeps its levels as it likes and implements [`Cascading`]; [`row_moved`] and
//! [`panel_moved`] are called from its rows' and levels' mouse moves, [`beside`] places a level.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    anchored, canvas, deferred, point, px, Anchor, AnyElement, Bounds, Context, IntoElement,
    ParentElement as _, Pixels, Point, Styled as _, Task,
};

use crate::zoom::zpx;

/// How long the pointer rests on a row before its submenu opens (or before a row crossed on the way to
/// an open submenu takes over).
pub const HOVER_DELAY: Duration = Duration::from_millis(250);

type Drawn<K> = Rc<RefCell<HashMap<K, Bounds<Pixels>>>>;

/// The hover state of a cascading menu.
#[derive(Default)]
pub struct Cascade {
    /// Where each row was drawn, by (level, row).
    rows: Drawn<(usize, usize)>,
    /// Where each level's panel was drawn.
    panels: Drawn<usize>,
    /// The level the pointer is over, and its row (`None` over the level's padding or caption).
    hovered: Option<(usize, Option<usize>)>,
    /// The pointer's last position over a level.
    last: Option<Point<Pixels>>,
    /// The row a resting pointer acts on, and the timer that does it.
    pending: Option<((usize, usize), Task<()>)>,
}

impl Cascade {
    /// Whether `at` is on one of the levels (a press there is not a click outside).
    pub fn contains(&self, at: Point<Pixels>) -> bool {
        self.panels.borrow().values().any(|b| b.contains(&at))
    }

    /// Where level `depth` was drawn last.
    pub fn panel(&self, depth: usize) -> Option<Bounds<Pixels>> {
        self.panels.borrow().get(&depth).copied()
    }

    /// Forgets the levels under `depth` (closed): their bounds would still count as "on the menu".
    pub fn forget_below(&mut self, depth: usize) {
        self.panels.borrow_mut().retain(|d, _| *d <= depth);
        self.rows.borrow_mut().retain(|(d, _), _| *d <= depth);
        if self.pending.as_ref().is_some_and(|((d, _), _)| *d > depth) {
            self.pending = None;
        }
    }

    /// A probe recording where row `ix` of level `depth` is drawn: put it in the row, `absolute`.
    pub fn row_probe(&self, depth: usize, ix: usize) -> AnyElement {
        let drawn = self.rows.clone();
        canvas(
            move |b, _, _| {
                drawn.borrow_mut().insert((depth, ix), b);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// A probe recording where level `depth` is drawn: put it in the level's frame, `absolute`.
    pub fn panel_probe(&self, depth: usize) -> AnyElement {
        let drawn = self.panels.clone();
        canvas(
            move |b, _, _| {
                drawn.borrow_mut().insert(depth, b);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    /// Where the submenu of row `ix` of level `depth` hangs from: the parent level's width at the row's
    /// height, so the submenu sits outside the parent's frame. `None` before both were drawn.
    pub fn anchor_of(&self, depth: usize, ix: usize) -> Option<Bounds<Pixels>> {
        let row = self.rows.borrow().get(&(depth, ix)).copied()?;
        let panel = self.panel(depth).unwrap_or(row);
        Some(Bounds::from_corners(
            point(panel.left(), row.top()),
            point(panel.right(), row.bottom()),
        ))
    }
}

/// What a menu view tells the cascade about its levels.
pub trait Cascading: Sized + 'static {
    fn cascade(&mut self) -> &mut Cascade;
    /// How many levels are open (1: no submenu).
    fn levels_open(&self) -> usize;
    /// The row of level `depth` whose submenu is open.
    fn opened_from(&self, depth: usize) -> Option<usize>;
    fn is_submenu(&self, depth: usize, ix: usize) -> bool;
    /// Opens the submenu of row `ix` of level `depth` (closing whatever was open under `depth`).
    fn open_submenu(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>);
    /// Closes every level under `depth`.
    fn close_below(&mut self, depth: usize, cx: &mut Context<Self>);
}

/// The pointer moved to `at` over row `ix` of level `depth`.
pub fn row_moved<T: Cascading>(
    this: &mut T,
    depth: usize,
    ix: usize,
    at: Point<Pixels>,
    cx: &mut Context<T>,
) {
    let c = this.cascade();
    let from = c.last.replace(at);
    c.hovered = Some((depth, Some(ix)));
    let child = (this.levels_open() > depth + 1)
        .then(|| this.cascade().panel(depth + 1))
        .flatten();
    let open_here = this.opened_from(depth) == Some(ix) && this.levels_open() > depth + 1;
    if open_here {
        this.cascade().pending = None;
        return;
    }
    if let Some(child) = child {
        // On the way to the open submenu: nothing changes yet; the row the pointer rests on takes over.
        if from.is_some_and(|from| aiming(from, at, child)) {
            return schedule(this, depth, ix, cx);
        }
        this.close_below(depth, cx);
    }
    if this.is_submenu(depth, ix) {
        schedule(this, depth, ix, cx);
    } else {
        this.cascade().pending = None;
    }
}

/// The pointer moved to `at` over level `depth` but over none of its rows.
pub fn panel_moved<T: Cascading>(this: &mut T, depth: usize, at: Point<Pixels>) {
    let c = this.cascade();
    if c.hovered.map(|(d, _)| d) != Some(depth) {
        c.hovered = Some((depth, None));
        c.last = Some(at);
    }
}

/// The pointer left row `ix` of level `depth`.
pub fn row_left<T: Cascading>(this: &mut T, depth: usize, ix: usize) {
    let c = this.cascade();
    if c.hovered == Some((depth, Some(ix))) {
        c.hovered = Some((depth, None));
    }
}

fn schedule<T: Cascading>(this: &mut T, depth: usize, ix: usize, cx: &mut Context<T>) {
    if this
        .cascade()
        .pending
        .as_ref()
        .is_some_and(|(k, _)| *k == (depth, ix))
    {
        return;
    }
    let task = cx.spawn(async move |me, cx| {
        cx.background_executor().timer(HOVER_DELAY).await;
        let _ = me.update(cx, |this, cx| rest(this, depth, ix, cx));
    });
    this.cascade().pending = Some(((depth, ix), task));
}

/// The pointer rested: when it is still on row `ix` of level `depth`, that row's submenu opens (and any
/// other submenu of the level closes).
fn rest<T: Cascading>(this: &mut T, depth: usize, ix: usize, cx: &mut Context<T>) {
    let c = this.cascade();
    c.pending = None;
    if c.hovered != Some((depth, Some(ix))) {
        return;
    }
    if this.opened_from(depth) == Some(ix) && this.levels_open() > depth + 1 {
        return;
    }
    if this.levels_open() > depth + 1 {
        this.close_below(depth, cx);
    }
    if this.is_submenu(depth, ix) {
        this.open_submenu(depth, ix, cx);
    }
    cx.notify();
}

/// Whether the pointer, moving from `from` to `to`, heads for `panel` (an open submenu): `to` is inside
/// the triangle from `from` to the panel's near edge, or inside the panel.
pub fn aiming(from: Point<Pixels>, to: Point<Pixels>, panel: Bounds<Pixels>) -> bool {
    if panel.contains(&to) {
        return true;
    }
    let edge_x = if panel.left() >= from.x {
        panel.left()
    } else if panel.right() <= from.x {
        panel.right()
    } else {
        return false;
    };
    let f = |p: Point<Pixels>| (f32::from(p.x), f32::from(p.y));
    let (a, b, c, p) = (
        f(from),
        f(point(edge_x, panel.top())),
        f(point(edge_x, panel.bottom())),
        f(to),
    );
    if p == a {
        return false;
    }
    let side = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
        (p.0 - r.0) * (q.1 - r.1) - (q.0 - r.0) * (p.1 - r.1)
    };
    let d1 = side(p, a, b);
    let d2 = side(p, b, c);
    let d3 = side(p, c, a);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Level `panel` placed beside `anchor` (from [`Cascade::anchor_of`]): its first row level with the
/// parent's row, to the right, or to the left when the window has no room there.
pub fn beside(anchor: Bounds<Pixels>, priority: usize, panel: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .attach(anchor, Anchor::TopRight)
            .anchor(Anchor::TopLeft)
            // The level's top border and padding: its first row is level with the parent's row.
            .offset(point(px(0.0), -zpx(5.0)))
            .snap_to_window_with_margin(zpx(8.0))
            .child(panel),
    )
    .with_priority(priority)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), gpui_kit::size(px(w), px(h)))
    }

    #[test]
    fn a_move_toward_the_submenu_is_aiming_and_one_away_from_it_is_not() {
        let sub = b(300.0, 100.0, 200.0, 200.0);
        let from = point(px(200.0), px(110.0));
        // Down and to the right, toward the submenu's middle: across the rows under the parent row.
        assert!(aiming(from, point(px(220.0), px(130.0)), sub));
        // Straight down: away from the submenu.
        assert!(!aiming(from, point(px(200.0), px(140.0)), sub));
        // Left: away.
        assert!(!aiming(from, point(px(180.0), px(112.0)), sub));
        // Inside the submenu.
        assert!(aiming(from, point(px(310.0), px(250.0)), sub));
        // A submenu on the left works the same way.
        let left = b(0.0, 100.0, 150.0, 200.0);
        assert!(aiming(
            point(px(200.0), px(110.0)),
            point(px(180.0), px(130.0)),
            left
        ));
        assert!(!aiming(
            point(px(200.0), px(110.0)),
            point(px(220.0), px(130.0)),
            left
        ));
    }
}
