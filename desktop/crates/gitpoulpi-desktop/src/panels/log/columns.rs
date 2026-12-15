//! The Log's column header: widths, drag resize, double-click auto-fit, which columns are shown and in what
//! order, the column the keys act on, and the `fit` / `scroll` layouts.
//!
//! The user's widths are preferences ([`ColumnWidths`]); what is drawn is `resolve(preferences, pane
//! width)`, so a narrow window squeezes Ref and Graph first and never rewrites the preference. A drag
//! starts from the width currently drawn and writes the preference of that one column. In the `scroll`
//! layout every shown column keeps its preferred width and the row is scrolled sideways instead.

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gitpoulpi_config::LogColumnsLayout;
use gitpoulpi_i18n::msg;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::avatar;
use super::cell_text;
use super::order::{self, LogColumn, Order};
use super::pills::{icons_width, pills_for};
use super::LogPanel;
use crate::graph::{CW, PAD_X};
use crate::prefs::{resolve_fit, scroll_layout, Col, ColumnLayout, ColumnWidths, PrefsStore};
use crate::theme::Skin;
use crate::zoom::live_factor;

/// Pane width assumed until the first frame measures it.
const ASSUMED_WIDTH: f32 = 900.0;

/// The Changes column's width: fixed, taken off the pane before the other columns share what is left.
pub const CHANGES_W: f32 = 150.0;

/// A column edge that can be held: a sized column's, or Message's own (the `scroll` layout only, where
/// Message keeps a width of its own once sized, as the terminal UI's scroll widths).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    Col(Col),
    Message,
}

impl Edge {
    /// The band's debug selector (`log-handle-<n>` for a sized column, `log-handle-message`).
    fn selector(self) -> String {
        match self {
            Edge::Col(col) => format!("log-handle-{}", col as usize),
            Edge::Message => "log-handle-message".to_string(),
        }
    }
}

/// A column edge held down: the edge follows the pointer, and only that edge moves (the terminal UI's
/// `boundary_drag_widths`): the two columns on either side of it trade width, so every other edge stays.
///
/// Positions are in screen pixels from the row's start. The held edge goes to its drawn place plus the
/// pointer's travel, snapped to a device pixel; the held column's other side and the partner's far side keep
/// their unsnapped places (`ColumnState::raw_spans`), so no other edge moves, not even by the fraction of a
/// device pixel a width of its own can carry.
#[derive(Clone, Copy, Debug)]
pub(super) struct Drag {
    edge: Edge,
    start_x: f32,
    /// The handle sits on the column's left edge (the column is right of Message), so the width grows
    /// against the pointer.
    left_edge: bool,
    /// Where the held edge was drawn at the press (a snapped edge).
    start_edge: f32,
    /// The held column's other side, unsnapped: its left for a right-edge handle, else its right.
    other_side: f32,
    /// The `fit` layout's sized column across the edge and its far side, unsnapped: it gives up what the
    /// held column takes and takes back what it frees. `None` when Message is across the edge (or the fixed
    /// Changes column, Message then absorbing the change), and in the `scroll` layout, where only the held
    /// column changes and the row grows or shrinks.
    partner: Option<(Col, f32)>,
    /// How far the held edge may go into Message while Message absorbs the change (screen pixels): what
    /// Message has past its share of the pane (`prefs::message_reservation`). Unbounded otherwise.
    room: f32,
    /// Past `room` (Message down to its share), the terminal UI's rule (`for_area_width` serving the
    /// dragged column first): the held column keeps growing and the sized column on its other side is
    /// squeezed, down to its least width (the Graph|Message edge dragged on squeezes Ref). That column, its
    /// drawn width at the press (screen pixels) and its preference then; `None` when there is none.
    squeeze: Option<(Col, f32, f32)>,
}

/// A header held down: past a few pixels it is carried, and released over a slot it is dropped there.
#[derive(Clone, Copy)]
pub(super) struct HeadDrag {
    pub col: LogColumn,
    start_x: f32,
    /// The pointer, in window coordinates.
    pub at_x: f32,
    pub started: bool,
    /// The insertion slot among the shown columns (`0..=n`), once started.
    pub slot: Option<usize>,
}

/// The `scroll` layout leaves this much room past the row's end, in screen pixels: the last column's own
/// edge (its band, kept inside the Log like every edge) stays clear of the vertical scrollbar over the
/// rows' right end, whether the row fills the pane or is scrolled to its end.
fn end_room() -> f32 {
    crate::zoom::scale(crate::util::splitter::GRIP) + SCROLLBAR_W
}

/// A scrollbar's track width (`gpui_kit`'s), in screen pixels: the vertical one over the rows, the
/// horizontal one under them.
const SCROLLBAR_W: f32 = 16.0;

/// How far the pointer must travel before a pressed header counts as carried.
const CARRY_PX: f32 = 4.0;

/// The header row's height, in pixels at 100 %.
const HEADER_H: f32 = 26.0;

pub(super) struct ColumnState {
    /// The user's preferred widths.
    pub widths: ColumnWidths,
    /// Width of the header row as last measured; read by the next render.
    avail: Rc<Cell<f32>>,
    pub drag: Option<Drag>,
    /// The column edge under the pointer: its line is lit (`util::splitter`).
    pub hovered_edge: Option<Edge>,
    pub head: Option<HeadDrag>,
    /// Left edge of the header row as last measured (window coordinates).
    origin: Rc<Cell<f32>>,
    /// Which columns are shown and in what order.
    pub order: Order,
    /// The column the keys act on (`Shift+C`), while one is picked.
    pub picked: Option<LogColumn>,
    /// The `scroll` layout is on, and how far the row is scrolled sideways (shared with the horizontal
    /// scrollbar, which moves it: [`SideScroll`]).
    pub scrolling: bool,
    hscroll: Rc<Cell<f32>>,
    /// The list's bounds as last painted (the horizontal scrollbar's viewport).
    viewport: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    /// The Date and SHA widths were fitted to their content once (the shared defaults are only a start).
    pub fitted_defaults: bool,
}

impl ColumnState {
    pub fn for_repo(repo: &str, cx: &App) -> Self {
        let mut this = Self {
            widths: PrefsStore::get(cx).columns_for(repo),
            avail: Rc::new(Cell::new(ASSUMED_WIDTH)),
            drag: None,
            hovered_edge: None,
            head: None,
            origin: Rc::new(Cell::new(0.0)),
            order: Order::default().drawing_changes(),
            picked: None,
            scrolling: false,
            hscroll: Rc::new(Cell::new(0.0)),
            viewport: Rc::new(Cell::new(gpui_kit::Bounds::default())),
            fitted_defaults: false,
        };
        this.read_layout(cx);
        this
    }

    /// Takes the order, the hidden columns and the layout from the settings.
    pub fn read_layout(&mut self, cx: &App) {
        let ui = PrefsStore::get(cx).ui();
        self.order =
            Order::from_lists(&ui.log_columns_order, &ui.log_columns_hidden).drawing_changes();
        self.scrolling = ui.log_columns_layout == LogColumnsLayout::Scroll;
        if self
            .picked
            .is_some_and(|c| !self.order.shown().contains(&c))
        {
            self.picked = None;
        }
    }

    /// The Changes column's width while it is shown and not given up for room, else nothing (screen
    /// pixels: the width follows the window's zoom, as every width the row draws and every hit test
    /// reads).
    pub fn changes_width(&self) -> f32 {
        self.snapped().1
    }

    /// The widths at 100 % zoom for the measured pane (what the preferences hold and the keys step).
    pub fn layout_base(&self) -> ColumnLayout {
        self.resolved_base().0
    }

    /// The widths and the Changes column's at 100 % zoom: the `scroll` layout keeps every shown column,
    /// the `fit` layout gives whole columns up when the pane is too narrow (`prefs::resolve_fit`).
    fn resolved_base(&self) -> (ColumnLayout, f32) {
        let f = live_factor();
        let show = self.order.shown_sized();
        let changes = self
            .order
            .shown()
            .contains(&LogColumn::Changes)
            .then_some(CHANGES_W);
        let pane = (self.avail.get() / f).max(0.0);
        if self.scrolling {
            let c = changes.unwrap_or(0.0);
            let room = (pane - c - end_room() / f).max(0.0);
            (scroll_layout(&self.widths, room, &show).0, c)
        } else {
            resolve_fit(&self.widths, pane, &show, changes)
        }
    }

    /// The shown columns the pane draws: a column given up for room (zero wide) is left out, as the
    /// terminal UI draws it at zero width. Message is always drawn.
    pub fn drawn(&self) -> Vec<LogColumn> {
        let (l, changes) = self.resolved_base();
        self.drawn_of(&l, changes)
    }

    /// [`drawn`](Self::drawn) for the widths `l` and the Changes width `changes` (any unit).
    fn drawn_of(&self, l: &ColumnLayout, changes: f32) -> Vec<LogColumn> {
        self.order
            .shown()
            .into_iter()
            .filter(|c| match (order::sized(*c), c) {
                (Some(s), _) => l.get(s) > 0.0,
                (None, LogColumn::Changes) => changes > 0.0,
                (None, _) => true,
            })
            .collect()
    }

    /// The widths to draw for the measured pane, in screen pixels (Changes, when shown, is taken off
    /// the pane first). The preferences are at 100 %: the pane is resolved in those units and the
    /// result scaled, so painting, hit tests and the drag all read the same geometry.
    ///
    /// Every column edge is snapped to a device pixel once (`zoom::snap_run`, in the drawn order), and each
    /// width is the difference of two snapped edges: the header's and the rows' cells (laid side by side),
    /// the row tint, the selection band, the edge's grab band and its line (each placed by one offset) then
    /// all meet the same device pixel at a fractional display scale, where the toolkit rounds a sum of
    /// widths and a single offset differently.
    pub fn layout(&self) -> ColumnLayout {
        self.snapped().0
    }

    /// [`layout`](Self::layout) and the Changes column's width, snapped together.
    fn snapped(&self) -> (ColumnLayout, f32) {
        let f = live_factor();
        let (base, changes_base) = self.resolved_base();
        let mut l = base.scaled(f);
        let mut changes = changes_base * f;
        let cols = self.drawn_of(&base, changes_base);
        let width = |l: &ColumnLayout, changes: f32, c: LogColumn| match (order::sized(c), c) {
            (Some(s), _) => l.get(s),
            (None, LogColumn::Changes) => changes,
            (None, _) => l.message_w,
        };
        let raw: Vec<f32> = cols.iter().map(|c| width(&l, changes, *c)).collect();
        let snapped = crate::zoom::snap_run(&raw, crate::zoom::device_scale());
        for (c, w) in cols.into_iter().zip(snapped) {
            match (order::sized(c), c) {
                (Some(s), _) => l.set(s, w),
                (None, LogColumn::Changes) => changes = w,
                (None, _) => l.message_w = w,
            }
        }
        (l, changes)
    }

    /// The whole row's width in the `scroll` layout (`None` while the columns fit the pane).
    /// The sum of the snapped widths (`layout`), so the row ends on the last snapped edge.
    pub fn content_width(&self) -> Option<f32> {
        self.scrolling
            .then(|| self.spans().last().map_or(0.0, |(_, at, w)| at + w))
    }

    /// Where each shown column starts in the row and how wide it is.
    pub fn spans(&self) -> Vec<(LogColumn, f32, f32)> {
        let l = self.layout();
        let mut x = 0.0;
        self.drawn()
            .into_iter()
            .map(|c| {
                let w = match (order::sized(c), c) {
                    (Some(s), _) => l.get(s),
                    (None, LogColumn::Changes) => self.changes_width(),
                    (None, _) => l.message_w,
                };
                let at = x;
                x += w;
                (c, at, w)
            })
            .collect()
    }

    /// The insertion slot for a pointer `x` pixels into the row: before the shown column whose left half
    /// holds it, else after the last.
    pub fn drop_slot(&self, x: f32) -> usize {
        let spans = self.spans();
        for (i, (_, at, w)) in spans.iter().enumerate() {
            if x < at + (w / 2.0).max(1.0) {
                return i;
            }
        }
        spans.len()
    }

    /// Where the insertion bar of `slot` stands, in pixels into the row.
    pub fn slot_x(&self, slot: usize) -> f32 {
        let spans = self.spans();
        match spans.get(slot) {
            Some((_, at, _)) => *at,
            None => spans.last().map_or(0.0, |(_, at, w)| at + w),
        }
    }

    /// The Log's left edge in the window, as last measured (the header row's).
    pub fn origin_x(&self) -> f32 {
        self.origin.get()
    }

    /// The pane width the layout was last resolved for.
    pub fn measured(&self) -> f32 {
        self.avail.get()
    }

    /// How far the row can be scrolled sideways (to its end and the room past it, `end_room`).
    pub fn max_scroll(&self) -> f32 {
        self.content_width()
            .map_or(0.0, |w| (w + end_room() - self.avail.get()).max(0.0))
    }

    /// How far the row is scrolled sideways, in screen pixels.
    /// Snapped to a device pixel, so the header, the rows and the edges, all moved by it, stay on the
    /// snapped column edges (`layout`).
    pub fn hscroll(&self) -> f32 {
        crate::zoom::snap(self.hscroll.get())
    }

    /// Scrolls the row sideways to `x`, never past either end.
    pub fn set_hscroll(&mut self, x: f32) {
        self.hscroll.set(x.clamp(0.0, self.max_scroll()));
    }

    /// The row's sideways scroll as the horizontal scrollbar reads and moves it.
    pub(super) fn side_scroll(&self) -> SideScroll {
        SideScroll {
            offset: self.hscroll.clone(),
            viewport: self.viewport.clone(),
            // The room past the row's end scrolls too (`max_scroll`).
            content: self.content_width().map_or(0.0, |w| w + end_room()),
        }
    }

    /// [`spans`](Self::spans) before the edges are snapped: the widths the preferences give, laid side by
    /// side (screen pixels). A drag keeps these for every edge it does not hold.
    fn raw_spans(&self) -> Vec<(LogColumn, f32, f32)> {
        let f = live_factor();
        let (base, changes_base) = self.resolved_base();
        let l = base.scaled(f);
        let mut x = 0.0;
        self.drawn_of(&base, changes_base)
            .into_iter()
            .map(|c| {
                let w = match (order::sized(c), c) {
                    (Some(s), _) => l.get(s),
                    (None, LogColumn::Changes) => changes_base * f,
                    (None, _) => l.message_w,
                };
                let at = x;
                x += w;
                (c, at, w)
            })
            .collect()
    }

    /// The hold of `edge` pressed at window `x` (`left_edge`: the handle on the column's left edge), from
    /// the columns drawn now. `None` when the column is not drawn.
    pub(super) fn begin_drag(&self, edge: Edge, left_edge: bool, x: f32) -> Option<Drag> {
        let spans = self.spans();
        let raw = self.raw_spans();
        let i = spans.iter().position(|(c, ..)| match edge {
            Edge::Col(col) => order::sized(*c) == Some(col),
            Edge::Message => *c == LogColumn::Message,
        })?;
        let (_, at, w) = spans[i];
        let (_, raw_at, raw_w) = raw[i];
        let (start_edge, other_side) = if left_edge {
            (at, raw_at + raw_w)
        } else {
            (at + w, raw_at)
        };
        let mut drag = Drag {
            edge,
            start_x: x,
            left_edge,
            start_edge,
            other_side,
            partner: None,
            room: f32::INFINITY,
            squeeze: None,
        };
        if self.scrolling || edge == Edge::Message {
            return Some(drag);
        }
        let across = if left_edge {
            i.checked_sub(1)
        } else {
            Some(i + 1)
        };
        drag.partner = across.and_then(|j| raw.get(j)).and_then(|(c, at, w)| {
            order::sized(*c).map(|s| (s, if left_edge { *at } else { at + w }))
        });
        if drag.partner.is_none() {
            let f = live_factor();
            let pane = (self.avail.get() / f).max(0.0);
            let message = raw
                .iter()
                .find(|(c, ..)| *c == LogColumn::Message)
                .map_or(0.0, |(_, _, w)| *w);
            drag.room = (message - crate::prefs::message_reservation(pane) * f).max(0.0);
            let beyond = if left_edge {
                Some(i + 1)
            } else {
                i.checked_sub(1)
            };
            drag.squeeze = beyond
                .and_then(|j| raw.get(j))
                .and_then(|(c, _, w)| order::sized(*c).map(|s| (s, *w, self.widths.get(s))));
        }
        Some(drag)
    }

    pub fn drag_to(&mut self, drag: Drag, x: f32) {
        let f = live_factor();
        let target = crate::zoom::snap(drag.start_edge + x - drag.start_x);
        // The width the held column has with its edge at `e`, and the partner's with its far side at `far`.
        let held = |e: f32| {
            if drag.left_edge {
                drag.other_side - e
            } else {
                e - drag.other_side
            }
        };
        let across = |e: f32, far: f32| if drag.left_edge { e - far } else { far - e };
        let col = match drag.edge {
            Edge::Col(col) => col,
            Edge::Message => return self.widths.set_message((held(target) / f).max(1.0)),
        };
        // Where the edge can go: each side inside its own limits, and never past Message's share.
        let (mut least, mut most) = if drag.left_edge {
            (
                drag.other_side - col.max() * f,
                drag.other_side - col.min() * f,
            )
        } else {
            (
                drag.other_side + col.min() * f,
                drag.other_side + col.max() * f,
            )
        };
        if let Some((other, far)) = drag.partner {
            let (a, b) = if drag.left_edge {
                (far + other.min() * f, far + other.max() * f)
            } else {
                (far - other.max() * f, far - other.min() * f)
            };
            least = least.max(a);
            most = most.min(b);
        }
        // How far the pointer went past Message's share (screen pixels), for the squeeze.
        let over = if drag.left_edge {
            let share = drag.start_edge - drag.room;
            least = least.max(share);
            (share - target).max(0.0)
        } else {
            let share = drag.start_edge + drag.room;
            most = most.min(share);
            (target - share).max(0.0)
        };
        let edge = target.clamp(least, most.max(least));
        let mut width = held(edge);
        if let Some((other, far)) = drag.partner {
            self.widths.set(other, across(edge, far) / f);
        } else if let Some((other, start_w, _)) = drag.squeeze.filter(|_| over > 0.0) {
            // Message is at its share: the held column grows on its other side, out of its neighbour there.
            let taken = over
                .min((start_w - other.min() * f).max(0.0))
                .min((col.max() * f - width).max(0.0));
            self.widths.set(other, (start_w - taken) / f);
            width += taken;
        } else if let Some((other, _, pref)) = drag.squeeze {
            // Back inside Message's room within the same drag: the neighbour gets its preference back.
            self.widths.set(other, pref);
        }
        self.widths.set(col, width / f);
    }

    /// The pointer moved to window `x` while a column edge or a header is held.
    pub fn pointer_to(&mut self, x: f32) {
        if let Some(drag) = self.drag {
            self.drag_to(drag, x);
        }
        if let Some(mut head) = self.head {
            head.at_x = x;
            if !head.started && (x - head.start_x).abs() >= CARRY_PX {
                head.started = true;
            }
            if head.started {
                head.slot = Some(self.drop_slot(x - self.origin.get() + self.hscroll()));
            }
            self.head = Some(head);
        }
    }

    /// Whether a pointer gesture of the header is in flight.
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.head.is_some()
    }
}

/// The Log's sideways scroll as the horizontal scrollbar sees it: the row's offset (the one the header and
/// the rows are drawn at, so a thumb drag moves them), the list's bounds, the row's whole width and the room
/// past its end.
#[derive(Clone)]
pub(super) struct SideScroll {
    offset: Rc<Cell<f32>>,
    viewport: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    content: f32,
}

impl gpui_kit::component::scroll::ScrollbarHandle for SideScroll {
    fn viewport_bounds(&self) -> gpui_kit::Bounds<gpui_kit::Pixels> {
        self.viewport.get()
    }

    fn offset(&self) -> gpui_kit::Point<gpui_kit::Pixels> {
        gpui_kit::point(px(-self.offset.get()), px(0.0))
    }

    fn set_offset(&self, offset: gpui_kit::Point<gpui_kit::Pixels>) {
        let max = (self.content - self.viewport.get().size.width.as_f32()).max(0.0);
        self.offset.set((-offset.x.as_f32()).clamp(0.0, max));
    }

    fn content_size(&self) -> gpui_kit::Size<gpui_kit::Pixels> {
        let view = self.viewport.get().size;
        gpui_kit::Size {
            width: px(self.content.max(view.width.as_f32())),
            height: view.height,
        }
    }
}

/// The width of `text` at `size` px of the 100 % zoom, in 100 % pixels (measured at the zoomed size,
/// in the UI family the cells are drawn in).
fn text_width(window: &Window, cx: &App, text: &str, size: f32, bold: bool) -> f32 {
    let f = live_factor();
    cell_text::shaped(window, cx, text, px(size * f), bold) / f
}

/// The width of `text` drawn as a plain cell does (UI family, one rem), in 100 % pixels.
fn cell_width(window: &Window, cx: &App, text: &str) -> f32 {
    cell_text::text_width(window, cx, text) / live_factor()
}

impl LogPanel {
    /// The formatted date and the short id of every commit held (what the Date and SHA cells show), for
    /// the tests that compare them with what is drawn.
    pub fn node_texts(&self, cx: &App) -> Vec<(String, String, String)> {
        let dates = PrefsStore::get(cx).dates().clone();
        self.data
            .nodes
            .iter()
            .map(|n| {
                (
                    dates.format_time(n.timestamp),
                    n.id.to_hex()[..7].to_string(),
                    n.author_name.clone(),
                )
            })
            .collect()
    }

    /// Width of the column header as measured by the last frame (what the columns were resolved for).
    pub fn measured_width(&self) -> f32 {
        self.columns.avail.get()
    }

    pub(super) fn persist_columns(&self, cx: &mut Context<Self>) {
        let repo = self.repo_key();
        let widths = self.columns.widths;
        PrefsStore::set_columns(cx, Some(&repo), widths);
    }

    /// Forgets this repository's own widths: back to the shared default.
    pub fn reset_widths(&mut self, cx: &mut Context<Self>) {
        let repo = self.repo_key();
        PrefsStore::reset_columns_for(cx, &repo);
        self.columns.widths = PrefsStore::get(cx).columns_for(&repo);
        cx.notify();
    }

    /// The width `col`'s content needs, in 100 % pixels: the shaped text as the cell draws it plus the
    /// cell's padding.
    pub(crate) fn natural_width(&self, col: Col, window: &Window, cx: &App) -> f32 {
        let pad = cell_text::padding(window) / live_factor();
        match col {
            Col::Author => {
                let mut seen = HashSet::new();
                let mut w: f32 = 0.0;
                for n in self.data.nodes.iter().take(4000) {
                    if seen.insert(n.author_name.as_str()) {
                        w = w.max(cell_width(window, cx, &n.author_name));
                    }
                }
                // The round picture (16 px and its gap) when the avatars stand in this column.
                let picture = if avatar::placement(PrefsStore::get(cx).ui())
                    == gitpoulpi_config::AvatarPlacement::Author
                {
                    16.0 + 6.0
                } else {
                    0.0
                };
                w + picture + pad
            }
            Col::Date => {
                let (date, _) = self.content_fit(window, cx);
                date
            }
            Col::Sha => {
                let (_, sha) = self.content_fit(window, cx);
                sha
            }
            Col::Graph => self.data.layout.max_cells() as f32 * CW + PAD_X + 8.0,
            Col::Ref => {
                let mut w: f32 = 0.0;
                for idxs in self.data.refs_by_commit.values().take(3000) {
                    let pills = pills_for(&self.data.refs, idxs);
                    if let Some(p) = pills.first() {
                        let extra = if pills.len() > 1 { 34.0 } else { 0.0 };
                        w = w.max(
                            text_width(window, cx, &p.name, 12.0, p.checked_out)
                                + icons_width(p)
                                + extra
                                + 26.0,
                        );
                    }
                }
                w
            }
        }
    }

    /// Takes the stored widths again (a reload, a settings change). The shared defaults are fitted to the
    /// content once more on the next frame (`fit_defaults`): that fit is not stored, and dropping it made
    /// every reload (a branch created, a checkout) cut the Date and SHA columns and re-flow the others,
    /// where the terminal UI's columns stand still.
    pub(super) fn take_stored_widths(&mut self, cx: &App) {
        self.columns.widths = PrefsStore::get(cx).columns_for(&self.repo_key());
        if self.columns.widths == ColumnWidths::default() {
            self.columns.fitted_defaults = false;
        }
    }

    /// The first time commits are on screen with the shared default widths (nothing chosen by hand), the
    /// Date and SHA columns take the width their content needs, as the terminal UI's do: a date such as
    /// `2026-09-10 21:42` and the short id are never cut. A chosen width is left alone, and the fit is
    /// not saved (it is not a choice).
    pub(super) fn fit_defaults(&mut self, window: &Window, cx: &App) {
        if self.columns.fitted_defaults || self.data.nodes.is_empty() {
            return;
        }
        self.columns.fitted_defaults = true;
        if self.columns.widths != ColumnWidths::default() {
            return;
        }
        let (date, sha) = self.content_fit(window, cx);
        let (was_date, was_sha) = (
            self.columns.widths.get(Col::Date),
            self.columns.widths.get(Col::Sha),
        );
        self.columns.widths.set(Col::Date, date.max(was_date));
        self.columns.widths.set(Col::Sha, sha.max(was_sha));
        // The Author column too: a name is not cut while the pane has room (the terminal UI's automatic
        // layout gives it its content), up to the column's limit. Only when nothing else has to give way
        // for it: a narrow pane keeps the shared default and squeezes as before.
        let author = self.natural_width(Col::Author, window, cx);
        let mut wanted = self.columns.widths;
        wanted.set(Col::Author, author.max(wanted.get(Col::Author)));
        let f = live_factor();
        let pane = (self.columns.avail.get() / f).max(0.0);
        let changes = self
            .columns
            .order
            .shown()
            .contains(&LogColumn::Changes)
            .then_some(CHANGES_W);
        let drawn = resolve_fit(&wanted, pane, &self.columns.order.shown_sized(), changes).0;
        if (drawn.ref_w - wanted.ref_w).abs() < 0.5
            && (drawn.graph_w - wanted.graph_w).abs() < 0.5
            && (drawn.author_w - wanted.author_w).abs() < 0.5
        {
            self.columns.widths = wanted;
        }
    }

    /// The width the Date and SHA columns need for the commits held, in 100 % pixels: the real dates as
    /// the settings format them (and the WIP / stash rows' own), the short ids, as the cells draw them,
    /// plus the cell's padding. Dates are digits, which differ in width per glyph, so every distinct
    /// formatted date of the first 200 commits is measured and the widest taken.
    pub fn content_fit(&self, window: &Window, cx: &App) -> (f32, f32) {
        let dates = PrefsStore::get(cx).dates().clone();
        let (mut date, mut sha) = (0.0f32, 0.0f32);
        for n in self.data.nodes.iter().take(200) {
            date = date.max(cell_width(window, cx, &dates.format_time(n.timestamp)));
            sha = sha.max(cell_width(window, cx, &n.id.to_hex()[..7]));
        }
        let pad = cell_text::padding(window) / live_factor();
        (date + pad, sha + pad)
    }

    pub(super) fn fit(&mut self, col: Col, window: &Window, cx: &App) {
        let width = self.natural_width(col, window, cx);
        self.columns.widths.set(col, width);
    }

    /// The width the Message column's content needs, in 100 % pixels: the widest subject of the commits held
    /// (in the Log font, as the cells draw them), plus the cell's padding.
    pub(super) fn natural_message_width(&self, window: &Window, cx: &App) -> f32 {
        let f = live_factor();
        let size = cell_text::size(window);
        let mut w = cell_text::shaped(window, cx, self.wip_text(), size, true);
        for n in self.data.nodes.iter().take(2000) {
            w = w.max(cell_text::cell_shaped(window, cx, &n.summary, size));
        }
        (w + cell_text::padding(window)) / f
    }

    /// Fits the Message column to its content (the `scroll` layout's width of its own).
    pub(super) fn fit_message(&mut self, window: &Window, cx: &App) {
        let width = self.natural_message_width(window, cx);
        self.columns.widths.set_message(width);
    }

    /// Fits the column whose edge is `edge`.
    fn fit_edge(&mut self, edge: Edge, window: &Window, cx: &App) {
        match edge {
            Edge::Col(col) => self.fit(col, window, cx),
            Edge::Message => self.fit_message(window, cx),
        }
    }

    pub fn fit_all(&mut self, window: &Window, cx: &mut Context<Self>) {
        for col in Col::ALL {
            self.fit(col, window, cx);
        }
        // In the `scroll` layout Message has a width of its own, fitted too (the terminal UI's fit-all).
        if self.columns.scrolling {
            self.fit_message(window, cx);
        }
        self.persist_columns(cx);
        cx.notify();
    }

    fn header_cell(
        &self,
        id: usize,
        label: SharedString,
        width: Option<f32>,
        picked: bool,
        skin: &Skin,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        Self::header_look(label, width, picked, skin)
            .id(("col-head", id))
            .debug_selector(move || format!("log-head-{id}"))
            .relative()
            // A header is carried to another place: the open hand (the closed one while carried, `carrying`
            // in `header`). The filter inside keeps its pointing hand, the edges their resize arrow.
            .grab_hover()
    }

    /// A header cell as it looks, with nothing it answers: the cell itself, and the copy that follows the
    /// pointer while it is carried.
    fn header_look(
        label: SharedString,
        width: Option<f32>,
        picked: bool,
        skin: &Skin,
    ) -> gpui_kit::Div {
        let accent = skin.accent;
        let cell = h_flex()
            .h_full()
            .items_center()
            .px_2()
            // Small labels over the rows, in the Log's family: semibold so they read as headers.
            .font_family(crate::fonts::area(gitpoulpi_config::FontArea::Log).family)
            .text_size(cell_text::header_size())
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if picked { accent } else { skin.header_fg })
            // No hover fill: the header has no click action (the terminal UI's `LogColumnHeader`, no fill).
            .child(div().truncate().child(label));
        let cell = if picked {
            cell.border_b_2().border_color(accent)
        } else {
            cell
        };
        match width {
            Some(w) => cell.w(px(w)).flex_none(),
            None => cell.flex_1().min_w_0(),
        }
    }

    /// Every column edge's grab band, over the header and the whole list (the Graph column's edges
    /// included): drawn above the header and the rows' graph canvases, lit in the accent colour on hover
    /// and while dragged (`util::splitter`). The bands are placed in the box that holds the header and
    /// the list. At rest only the header shows the edge (a thin tick on the header row), the list shows
    /// none: the terminal UI's resting tick sits in the header's gap cell and its body rows show the cells
    /// through the gap (`column_resize::paint_tick`), the accent line runs down the whole table only while
    /// the edge is hovered or dragged (`column_resize::paint_grab`).
    ///
    /// In the `fit` layout the columns after Message hold their edge on their left; either way a drag moves
    /// the held edge only, the columns on its two sides trading width (`ColumnState::begin_drag`, the
    /// terminal UI's `boundary_drag_widths`), Message when it is one of them; in the `scroll` layout the row is anchored on its left and
    /// every column holds its right edge, Message included, as the terminal UI's grips: a double click on an
    /// edge fits the column left of it. An edge outside the Log (the row scrolled sideways, or wider than the
    /// pane) is neither drawn nor grabbed, as the terminal UI registers no grip scrolled out of view: the
    /// bands are deferred, so nothing would clip them to the Log.
    pub(super) fn edge_grips(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let spans = self.columns.spans();
        let message_at = spans.iter().position(|(c, ..)| *c == LogColumn::Message);
        let scrolling = self.columns.scrolling;
        let view = self.columns.measured();
        let half = crate::util::splitter::edge_half();
        let hscroll = self.columns.hscroll();
        spans
            .iter()
            .enumerate()
            .filter_map(|(i, (col, at, w))| {
                let edge = match order::sized(*col) {
                    Some(sized) => Edge::Col(sized),
                    None if scrolling && *col == LogColumn::Message => Edge::Message,
                    None => return None,
                };
                let after_message = message_at.is_some_and(|m| i > m);
                let left_edge = !scrolling && after_message;
                let x = if left_edge { *at } else { at + w } - hscroll;
                if x - half < -0.5 || x + half > view + 0.5 {
                    return None;
                }
                Some(
                    self.handle(edge, left_edge, scrolling && after_message, x, skin, cx)
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// A drag handle on a column edge, `x` pixels into the Log: in the `fit` layout the right edge for columns
    /// left of Message, the left edge for those right of it; in
    /// the `scroll` layout every column's right edge (`edge_grips`).
    /// `pin_message`: the `scroll` layout's column right of Message, whose drag first pins Message's width (as
    /// the terminal UI pins every scroll width), so the row stays anchored on its left and the edge follows
    /// the pointer instead of Message giving the width back.
    fn handle(
        &self,
        edge: Edge,
        left_edge: bool,
        pin_message: bool,
        x: f32,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Lit while dragged, and while the pointer is on the band (tracked here rather than left to a
        // paint-time hover style, so the line is lit in the layout too).
        let lit = self.columns.drag.is_some_and(|d| d.edge == edge)
            || self.columns.hovered_edge == Some(edge);
        let name = edge.selector();
        let tick_selector = format!("{name}-tick");
        // `x` is a snapped column edge (`ColumnState::layout`) and the band's half is snapped too: the band,
        // its lit line and the resting tick start on the same device pixel as the cell right of the edge,
        // just past the row tint and the cell left of it.
        let half = crate::util::splitter::edge_half();
        let handle = crate::util::splitter::edge_grip(
            name, lit,
            None, // no line at rest down the rows: the header's tick below stands for it
            skin,
        )
        // The resting tick: the header row only, the line's 1 px on the edge.
        .when(!lit, |band| {
            band.child(
                div()
                    .debug_selector(move || tick_selector.clone())
                    .absolute()
                    .top_0()
                    .h(zpx(HEADER_H))
                    .w(px(1.0))
                    .left(px(half))
                    .bg(skin.muted), // the terminal UI's resting tick is muted
            )
        })
        .absolute()
        .top_0()
        .bottom_0()
        .h_auto()
        .left(px(x - half))
        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
            let now = if *over {
                Some(edge)
            } else {
                this.columns.hovered_edge.filter(|e| *e != edge)
            };
            if this.columns.hovered_edge != now {
                this.columns.hovered_edge = now;
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                if ev.click_count >= 2 {
                    // A double press fits the column and holds nothing: the first press's hold ends here,
                    // so no later pointer move can drag the fitted width away.
                    this.columns.drag = None;
                    this.fit_edge(edge, window, cx);
                    this.persist_columns(cx);
                } else {
                    if pin_message && this.columns.widths.message_w <= 0.0 {
                        let message_w = this.columns.layout().message_w;
                        this.columns.widths.set_message(message_w / live_factor());
                    }
                    this.columns.drag =
                        this.columns
                            .begin_drag(edge, left_edge, ev.position.x.as_f32());
                }
                // Drawn at once: the edge lit as held, and the window-wide tracker that ends the hold wherever
                // the button comes up.
                cx.notify();
                cx.stop_propagation();
            }),
        );
        // Over the cells on both sides of the edge, the header and the rows' graph canvases (painted later
        // in the tree): deferred, the band is on top of them all.
        gpui_kit::deferred(handle).with_priority(1)
    }

    /// Records the header's width after layout and asks for one more frame when it changed, so the
    /// columns are resolved against the real pane width.
    fn width_probe(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let avail = self.columns.avail.clone();
        let me = cx.entity().downgrade();
        let origin = self.columns.origin.clone();
        gpui_kit::canvas(
            move |bounds, _, cx| {
                origin.set(bounds.origin.x.as_f32());
                let width = bounds.size.width.as_f32();
                if (avail.get() - width).abs() > 0.5 {
                    avail.set(width);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// Over the list: its bounds recorded after layout (the horizontal scrollbar's viewport), and while the
    /// row of columns is wider than the pane, the horizontal scrollbar on the list's bottom edge. Its thumb
    /// drags the header and the rows sideways together; Shift + the wheel is its twin (`scroll_sideways`).
    pub(super) fn side_bar(&self) -> impl IntoElement {
        let viewport = self.columns.viewport.clone();
        let probe = gpui_kit::canvas(move |bounds, _, _| viewport.set(bounds), |_, _, _, _| {})
            .absolute()
            .size_full();
        let over = self.columns.max_scroll() > 0.5;
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .child(probe)
            .when(over, |d| {
                d.child(
                    div()
                        .debug_selector(|| "log-hscrollbar".to_string())
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(SCROLLBAR_W)),
                )
                .child(gpui_kit::component::scroll::Scrollbar::horizontal(
                    &self.columns.side_scroll(),
                ))
            })
    }

    /// Over the header and the rows: a sideways wheel or Shift + the wheel scrolls the columns, caught before
    /// the list (`util::side_wheel`, which also says why it must not ask `is_hovered`: after a key press the
    /// wheel was let through). A popup that blocks the mouse over the Log keeps its wheel.
    pub(super) fn wheel_catcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().downgrade();
        crate::util::side_wheel::catcher(move |dx, _, cx| {
            entity
                .update(cx, |this, cx| this.scroll_sideways(dx, cx))
                .unwrap_or(false)
        })
    }

    /// The wheel's sideways part `dx` over the Log (`side_wheel::sideways`) scrolls the row of columns when it
    /// is wider than the pane (the `scroll` layout). `false` when it scrolled nothing sideways.
    pub(super) fn scroll_sideways(&mut self, dx: f32, cx: &mut Context<Self>) -> bool {
        if self.columns.max_scroll() <= 0.0 {
            return false;
        }
        // A wheel turned down (a negative delta) moves the view right, as every sideways scroll does.
        self.scroll_columns(-dx, cx)
    }

    /// The column headers. They look the same whether the Log has the keyboard or not: the focus is the
    /// Log's frame (`util::focus_mark`).
    pub(super) fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let l = self.columns.layout();
        let shown = self.columns.drawn();
        let mut cells = h_flex().h_full().flex_none();
        for (i, col) in shown.iter().copied().enumerate() {
            let sized = order::sized(col);
            let label: SharedString = order::title(col).into();
            let mut cell = self.header_cell(
                i,
                label,
                sized
                    .map(|c| l.get(c))
                    .or((col == LogColumn::Changes).then_some(self.columns.changes_width())),
                self.columns.picked == Some(col),
                skin,
            );
            if col == LogColumn::Author {
                cell = cell.child(self.funnel(skin, cx));
            }
            let carried = self.columns.head.is_some_and(|h| h.started && h.col == col);
            let cell = cell
                .when(carried, |c| c.opacity(0.45))
                // No click action (the terminal UI's header has none): a click leaves nothing lit. The press
                // only arms the carry; `Shift+C` picks a column.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, _| {
                        let x = ev.position.x.as_f32();
                        this.columns.head = Some(HeadDrag {
                            col,
                            start_x: x,
                            at_x: x,
                            started: false,
                            slot: None,
                        });
                    }),
                )
                // Released where it was pressed: a click, the press's gesture ends with it.
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.pointer_released(cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, window, cx| {
                        this.open_column_chooser_for(Some(col), window, cx)
                    }),
                );
            cells = cells.child(cell);
        }
        let strip = match self.columns.content_width() {
            Some(w) => cells.w(px(w)).ml(px(-self.columns.hscroll())),
            None => cells.w_full(),
        };
        let carried = self.columns.head.filter(|h| h.started);
        h_flex()
            .relative()
            .flex_none()
            .h(zpx(HEADER_H))
            .w_full()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(skin.border)
            .child(self.width_probe(cx))
            .child(crate::util::grab::carrying("log-head", carried.is_some()))
            .child(strip)
            // The accent insertion bar where the carried header would land, and the faded copy of the
            // carried header, where it was moved by as much as the pointer (`util::drag_copy`).
            .children(carried.and_then(|h| h.slot).map(|slot| {
                div()
                    .debug_selector(|| "log-head-marker".to_string())
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(zpx(2.0))
                    .left(px(self.columns.slot_x(slot) - self.columns.hscroll() - 1.0))
                    .bg(skin.accent)
            }))
            .children(carried.and_then(|h| {
                let (_, at, w) = self
                    .columns
                    .spans()
                    .into_iter()
                    .find(|(c, ..)| *c == h.col)?;
                let left = at - self.columns.hscroll() + (h.at_x - h.start_x);
                let label: SharedString = order::title(h.col).into();
                // On the header row's ground, inside the cell's edge line: the cell as it stands there.
                let look = crate::util::drag_copy::on_ground(
                    Self::header_look(label, None, self.columns.picked == Some(h.col), skin)
                        .w_full(),
                    skin.bg,
                    Some(skin.border),
                )
                .into_any_element();
                Some(
                    div()
                        .debug_selector(|| "log-head-ghost".to_string())
                        .absolute()
                        .top_0()
                        .left(px(left))
                        .h_full()
                        // The cells' own height: the row less its bottom line, so the copy's edge line is
                        // drawn whole (the row clips what passes its line).
                        .child(crate::util::drag_copy::frame(
                            Some(gpui_kit::size(
                                px(w),
                                px(crate::zoom::scale(HEADER_H) - 1.0),
                            )),
                            look,
                        )),
                )
            }))
    }

    /// The pointer went down on a column edge or a header and has moved: sizes the column, or carries the
    /// header to its slot.
    pub(super) fn pointer_moved(&mut self, x: f32, cx: &mut Context<Self>) {
        if self.columns.dragging() {
            self.columns.pointer_to(x);
            cx.notify();
        }
    }

    /// The button went up: keeps the width, or drops the carried header into its slot.
    pub(super) fn pointer_released(&mut self, cx: &mut Context<Self>) {
        if !self.columns.dragging() {
            return;
        }
        if self.columns.drag.take().is_some() {
            self.persist_columns(cx);
        }
        if let Some(head) = self.columns.head.take() {
            if let Some(slot) = head.slot.filter(|_| head.started) {
                if self.columns.order.drop_column(head.col, slot) {
                    self.save_order(cx);
                    self.show_column(head.col);
                }
            }
        }
        cx.notify();
    }

    /// `Esc` while a header is carried: it lets go where it was and moves nothing. `false` when none is.
    pub(super) fn cancel_header_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(head) = self.columns.head.take().filter(|h| h.started) else {
            return false;
        };
        self.say(msg::input::drag_canceled(order::title(head.col)), cx);
        cx.notify();
        true
    }

    /// Registers the window-wide pointer listeners while a column edge or header is held, so the
    /// gesture follows the pointer off the header and ends wherever the button is released. The listeners
    /// are registered while painting, so they live in a canvas.
    pub(super) fn drag_tracker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        gpui_kit::canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let moving = entity.clone();
                window.on_mouse_event(move |ev: &gpui_kit::MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moving.update(cx, |this, cx| {
                            // The button is already up (a quick click can end before these listeners are
                            // in place): the gesture ends here, it never carries a header unpressed.
                            if ev.pressed_button != Some(MouseButton::Left) {
                                this.pointer_released(cx)
                            } else {
                                this.pointer_moved(ev.position.x.as_f32(), cx)
                            }
                        });
                    }
                });
                let up = entity.clone();
                window.on_mouse_event(move |_: &gpui_kit::MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        up.update(cx, |this, cx| this.pointer_released(cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> ColumnState {
        ColumnState {
            widths: ColumnWidths::default(),
            avail: Rc::new(Cell::new(1200.0)),
            drag: None,
            hovered_edge: None,
            head: None,
            origin: Rc::new(Cell::new(0.0)),
            order: Order::default().drawing_changes(),
            picked: None,
            scrolling: false,
            hscroll: Rc::new(Cell::new(0.0)),
            viewport: Rc::new(Cell::new(gpui_kit::Bounds::default())),
            fitted_defaults: true,
        }
    }

    fn held(s: &ColumnState, col: Col, left_edge: bool, x: f32) -> Drag {
        s.begin_drag(Edge::Col(col), left_edge, x).expect("drawn")
    }

    #[test]
    fn a_right_edge_follows_the_pointer_and_its_neighbour_gives_the_width() {
        let mut s = state();
        let before = s.layout();
        let drag = held(&s, Col::Ref, false, 100.0);
        s.drag_to(drag, 140.0);
        let after = s.layout();
        assert_eq!(after.ref_w, before.ref_w + 40.0);
        assert_eq!(
            after.graph_w,
            before.graph_w - 40.0,
            "the pair keeps its width"
        );
        assert_eq!(after.message_w, before.message_w);
    }

    #[test]
    fn a_left_edge_handle_goes_against_the_pointer() {
        let mut s = state();
        let before = s.layout();
        // Author's left edge has Message on its left: Message gives the width.
        let drag = held(&s, Col::Author, true, 500.0);
        s.drag_to(drag, 470.0);
        let after = s.layout();
        assert_eq!(after.author_w, before.author_w + 30.0);
        assert_eq!(after.message_w, before.message_w - 30.0);
        // Date's left edge has Author on its left: they trade.
        let drag = held(&s, Col::Date, true, 500.0);
        s.drag_to(drag, 480.0);
        let last = s.layout();
        assert_eq!(last.date_w, after.date_w + 20.0);
        assert_eq!(last.author_w, after.author_w - 20.0);
        assert_eq!(last.message_w, after.message_w);
    }

    #[test]
    fn drag_is_clamped_to_the_column_limits() {
        let mut s = state();
        let before = s.layout();
        let drag = held(&s, Col::Ref, false, 0.0);
        s.drag_to(drag, -5000.0);
        assert_eq!(s.widths.ref_w, Col::Ref.min());
        assert_eq!(
            s.widths.graph_w,
            before.ref_w + before.graph_w - Col::Ref.min()
        );
    }

    #[test]
    fn an_edge_into_message_shrinks_it_to_its_share_then_squeezes_ref() {
        let mut s = state();
        let before = s.layout();
        let drag = held(&s, Col::Graph, false, 0.0);
        let room = before.message_w - crate::prefs::message_reservation(1200.0);
        // Up to Message's share: Message gives the width, Ref keeps its own.
        s.drag_to(drag, room);
        let mid = s.layout();
        assert_eq!(mid.ref_w, before.ref_w, "Ref untouched while Message gives");
        assert_eq!(mid.message_w, crate::prefs::message_reservation(1200.0));
        // On past it: Message stays at its share and Ref is squeezed, Graph growing on its left.
        s.drag_to(drag, room + 30.0);
        let after = s.layout();
        assert_eq!(after.ref_w, before.ref_w - 30.0, "Ref is squeezed");
        assert_eq!(after.graph_w, mid.graph_w + 30.0);
        assert_eq!(after.message_w, mid.message_w);
        assert_eq!(after.author_w, before.author_w);
        // Down to Ref's least width, no further.
        s.drag_to(drag, 5000.0);
        assert_eq!(s.layout().ref_w, Col::Ref.min());
        // Back inside Message's room in the same drag: Ref gets its width back.
        s.drag_to(drag, room - 10.0);
        assert_eq!(s.layout().ref_w, before.ref_w);
    }

    #[test]
    fn a_narrow_pane_leaves_the_stored_widths_alone() {
        let s = state();
        s.avail.set(500.0);
        let drawn = s.layout();
        assert!(drawn.ref_w < s.widths.ref_w);
        assert_eq!(s.widths, ColumnWidths::default());
    }
}
