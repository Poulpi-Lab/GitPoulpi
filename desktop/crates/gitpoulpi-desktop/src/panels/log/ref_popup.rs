//! The "other refs on this commit" popup of the Ref column's `+N` chip (the terminal UI's `RefPopupState`):
//! a list of the refs the column has no room for, not a tooltip. Every ref of the commit is a pill-tall
//! row: the row's own pill first, drawn over the place it had at rest (same x, same y, same height, with no
//! `+N` chip, `RowsContext::expanded`), then the others under it. Every row is as wide as the widest ref
//! (past the Ref column, over the Graph and Message columns, when a name needs it), rounded like a pill,
//! and takes the hover tint under the pointer, the row's own pill as the others. Each row is its ref's
//! whole target (right click: its menu, drag: drop it, click: select it, double click: check it out).
//!
//! How it opens, as the terminal UI's:
//! - the pointer on the Ref cell of a commit with more than one ref (`hover_ref_cell`): it stays while the
//!   pointer is on that row or in the popup, follows the pointer to another such row, and closes once the
//!   pointer is on neither;
//! - a click on the `+N` chip (or, once expanded, on the row's band where the chip was) pins it (the
//!   desktop's twin of the terminal UI's keyboard popup, which ignores the pointer): it stays until Escape,
//!   a click elsewhere or a second click on the chip;
//! - Right on the selected commit: from the keyboard, its first row highlighted.
//!
//! Up / Down move, Enter checks the selected one out (a remote one through its local twin), Escape closes.
//! The highlight shows once the popup is pinned (a key moving it pins a hover popup).
//!
//! A ref carried over a chip opens that commit's popup (`drag_over_chip`), so a drop can name one of the
//! refs the column hides exactly; that popup closes again once the drag has left both the chip and the
//! popup. With a pinned popup open, the Refs keys `m` / `Shift+M` mark its selected row as the drop source
//! or drop the marked ref on it (`popup_target`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, anchored, canvas, deferred, div, px, Anchor, AnyElement, Bounds, ClickEvent, Context,
    Hsla, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, Point,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::pills::{band_element, pills_for, Pill, PILL_HEIGHT, PILL_RADIUS};
use super::ref_menu::{interactive, target_of};
use super::LogPanel;
use crate::app::workspace_of;
use crate::commands::refs_ops::RefOp;
use crate::theme::Skin;
use crate::zoom::zpx;

actions!(
    gp_log_ref_popup,
    [OpenRefPopup, PopupUp, PopupDown, PopupRun, PopupClose]
);

/// The key context the Log adds while the popup is open: its keys win over the Log's own.
pub const POPUP_CONTEXT: &str = "GpLogRefPopup";

/// Where a multi-ref commit's Ref cell and its pill were last drawn (written while the rows paint, read
/// when a popup opens).
#[derive(Clone, Copy, Debug)]
pub struct RefCellAt {
    /// The Ref cell.
    pub cell: Bounds<Pixels>,
    /// The top left corner of the pill the cell shows at rest (inside its cursor frame).
    pub pill: Option<Point<Pixels>>,
    /// The commit's lane colour.
    pub lane: Hsla,
    /// The commit's index (its pill's element id).
    pub ci: usize,
}

/// Where each multi-ref commit's Ref cell was last drawn.
pub type RefCells = Rc<RefCell<HashMap<Oid, RefCellAt>>>;

/// The Log's key bindings for the popup. Bound after the Log's own, so while the popup is open they win.
pub(super) fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([
        KeyBinding::new("right", OpenRefPopup, Some(super::KEYS_OUTSIDE_TEXT)),
        KeyBinding::new("up", PopupUp, Some(POPUP_CONTEXT)),
        KeyBinding::new("k", PopupUp, Some(POPUP_CONTEXT)),
        KeyBinding::new("down", PopupDown, Some(POPUP_CONTEXT)),
        KeyBinding::new("j", PopupDown, Some(POPUP_CONTEXT)),
        KeyBinding::new("enter", PopupRun, Some(POPUP_CONTEXT)),
        KeyBinding::new("escape", PopupClose, Some(POPUP_CONTEXT)),
    ]);
}

/// What opened the popup, which decides what closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupOpened {
    /// The pointer on the row's Ref cell: closes once the pointer is neither on the row nor in it.
    Hover,
    /// A click on the `+N` chip: pinned.
    Click,
    /// Right on the selected commit: pinned.
    Keyboard,
    /// A ref carried over the chip: closes once the drag has left the chip and the popup.
    Drag,
}

/// What the open popup is about.
#[derive(Clone, Debug)]
pub struct RefPopup {
    pub commit: Oid,
    /// Where its first row starts: the top left corner of the row's pill at rest, when it is drawn.
    pub at: Point<Pixels>,
    /// The Ref cell of its row, when drawn.
    pub cell: Option<Bounds<Pixels>>,
    /// The commit's index, when its row is drawn: the row's own pill is then the popup's first row.
    pub ci: Option<usize>,
    /// The lane colour of the commit: the pills take their tint from it.
    pub lane: Hsla,
    /// The row the keyboard is on.
    pub selected: usize,
    /// The pill the Ref column shows itself: the popup lists the others.
    pub shown: usize,
    /// Opened by a ref carried over the chip: the chip's bounds. The popup closes once the drag leaves
    /// both the chip and the popup.
    pub drag_anchor: Option<Bounds<Pixels>>,
    pub opened: PopupOpened,
    /// The row under the pointer (`ANCHOR_ROW`: the row's own pill): it takes the hover tint. Kept here
    /// (set by the row's hover, drawn by the next frame) rather than left to a paint-time hover style,
    /// which the window did not repaint for when the pointer went from one row to the next: the first row
    /// entered stayed lit.
    pub hovered: Option<usize>,
}

impl RefPopup {
    /// Pinned: only Escape, a click elsewhere or the chip close it, and its selected row is highlighted.
    pub fn pinned(&self) -> bool {
        matches!(self.opened, PopupOpened::Click | PopupOpened::Keyboard)
    }
}

impl LogPanel {
    /// Every pill of `commit`, as the Ref column orders them.
    fn commit_pills(&self, commit: Oid) -> Vec<Pill> {
        self.data
            .refs_by_commit
            .get(&commit)
            .map(|idxs| pills_for(&self.data.refs, idxs))
            .unwrap_or_default()
    }

    /// The refs the popup lists under the row's own pill for `commit`: every pill but the one the column
    /// shows.
    fn popup_pills(&self, commit: Oid, shown: usize) -> Vec<Pill> {
        self.commit_pills(commit)
            .into_iter()
            .enumerate()
            .filter(|(i, _)| *i != shown)
            .map(|(_, p)| p)
            .collect()
    }

    /// The popup, if it is open.
    pub fn ref_popup(&self) -> Option<&RefPopup> {
        self.ref_popup.as_ref()
    }

    /// The names the open popup lists, top to bottom.
    pub fn ref_popup_names(&self) -> Vec<String> {
        self.ref_popup
            .as_ref()
            .map(|p| {
                self.popup_pills(p.commit, p.shown)
                    .into_iter()
                    .map(|p| p.full)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The pill the Ref column shows for `commit` (the pill cursor's, else the first).
    fn shown_pill(&self, commit: Oid) -> usize {
        self.pill_cursor()
            .filter(|(oid, _)| *oid == commit)
            .map_or(0, |(_, i)| i)
    }

    /// Opens the popup of `commit`'s other refs, hung from its Ref cell when that is drawn (else at
    /// `fallback`); `false` when the commit has no other ref.
    fn open_popup(
        &mut self,
        commit: Oid,
        opened: PopupOpened,
        fallback: (Point<Pixels>, Hsla),
        drag_anchor: Option<Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) -> bool {
        let shown = self.shown_pill(commit);
        if self.popup_pills(commit, shown).is_empty() {
            return false;
        }
        let cell = self.ref_cells.borrow().get(&commit).copied();
        let (at, lane) = match cell {
            Some(c) => (c.pill.unwrap_or(c.cell.origin), c.lane),
            None => fallback,
        };
        self.ref_popup = Some(RefPopup {
            commit,
            at,
            cell: cell.map(|c| c.cell),
            ci: cell.map(|c| c.ci),
            lane,
            selected: 0,
            shown,
            drag_anchor,
            opened,
            hovered: None,
        });
        self.ref_popup_bounds.set(None);
        cx.notify();
        true
    }

    /// The pointer on `commit`'s Ref cell (a commit with more than one ref): its popup opens, or follows
    /// the pointer from another row, unless a pinned popup is open or a ref is being carried.
    pub fn hover_ref_cell(&mut self, commit: Oid, fallback: Hsla, cx: &mut Context<Self>) {
        if cx.has_active_drag() {
            return;
        }
        match &self.ref_popup {
            Some(p) if p.opened != PopupOpened::Hover || p.commit == commit => return,
            _ => {}
        }
        let at = self.selected_row_origin();
        self.open_popup(commit, PopupOpened::Hover, (at, fallback), None, cx);
    }

    /// The pointer moved on Log row `ix` (at `at`): the row is the hovered one (the ghost pill shows on
    /// it), a multi-ref commit's Ref cell under the pointer opens its popup, and a hover popup of another
    /// row closes.
    pub fn pointer_on_row(
        &mut self,
        ix: usize,
        commit: Option<Oid>,
        at: Point<Pixels>,
        held: bool,
        cx: &mut Context<Self>,
    ) {
        if self.hovered_row != Some(ix) {
            self.hovered_row = Some(ix);
            cx.notify();
        }
        // A held button is a press or a drag on its way (a carried ref opens the list from the chip).
        let on_cell = commit.filter(|_| !held).and_then(|c| {
            let cells = self.ref_cells.borrow();
            let c_at = cells.get(&c)?;
            c_at.cell.contains(&at).then_some((c, c_at.lane))
        });
        if let Some((commit, lane)) = on_cell {
            self.hover_ref_cell(commit, lane, cx);
        }
        self.close_hover_popup_if_left(at, cx);
    }

    /// The pointer left Log row `ix` (it is now at `at`).
    pub fn pointer_left_row(&mut self, ix: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.hovered_row == Some(ix) {
            self.hovered_row = None;
            cx.notify();
        }
        self.close_hover_popup_if_left(at, cx);
    }

    /// The Log's row under the pointer, if any.
    pub fn hovered_row(&self) -> Option<usize> {
        self.hovered_row
    }

    /// A hover popup closes once the pointer is neither on its row nor in it (the terminal UI's rule).
    pub(super) fn close_hover_popup_if_left(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(p) = self.ref_popup.as_ref() else {
            return;
        };
        if p.opened != PopupOpened::Hover || self.inside_ref_popup(at) {
            return;
        }
        let on_row = p.cell.is_some_and(|cell| {
            let list = self.list_bounds.get().unwrap_or(cell);
            at.y >= cell.top()
                && at.y < cell.bottom()
                && at.x >= list.left().min(cell.left())
                && at.x < list.right().max(cell.right())
        });
        // The row's band and the bands under it are one block down the Ref column: no seam between them
        // (a measured edge a pixel off once closed the list on the way from the chip into it).
        let in_block = p.cell.is_some_and(|cell| {
            let bottom = self
                .ref_popup_bounds
                .get()
                .map_or(cell.bottom(), |b| b.bottom().max(cell.bottom()));
            at.x >= cell.left() && at.x < cell.right() && at.y >= cell.top() && at.y < bottom
        });
        if !on_row && !in_block {
            self.close_ref_popup(cx);
        }
    }

    /// A click on a commit's `+N` chip at `pressed` (the pointer): pins the popup the pointer opened, opens
    /// it pinned, or closes it when it is pinned already. `fallback` is where it hangs when the Ref cell
    /// was not drawn.
    pub fn toggle_ref_popup(
        &mut self,
        commit: Oid,
        pressed: Point<Pixels>,
        fallback: Point<Pixels>,
        lane: Hsla,
        cx: &mut Context<Self>,
    ) {
        if let Some(p) = self.ref_popup.as_mut().filter(|p| p.commit == commit) {
            if p.opened == PopupOpened::Hover {
                p.opened = PopupOpened::Click;
                cx.notify();
                return;
            }
            return self.close_ref_popup(cx);
        }
        // The press that began this click already closed the popup (a press outside it, on this chip):
        // that was the chip's own click, a toggle. Matched by place, not by time, so a slow click counts.
        if self.ref_popup_closed.take().is_some_and(|(c, down)| {
            let (dx, dy) = (f32::from(down.x - pressed.x), f32::from(down.y - pressed.y));
            c == commit && dx.abs() <= 4.0 && dy.abs() <= 4.0
        }) {
            return;
        }
        self.open_popup(commit, PopupOpened::Click, (fallback, lane), None, cx);
    }

    /// A click on the band an expanded row's Ref cell has become (where its `+N` chip was): the row is
    /// selected and its ref picked, as a click on its pill does, and the list stays, pinned as the chip's
    /// click pinned it (a second click closes it).
    pub fn click_expanded_cell(
        &mut self,
        commit: Oid,
        target: crate::ref_target::RefTarget,
        lane: Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pressed = window.mouse_position();
        let popup = self.ref_popup.take();
        if let Some(ix) = self.row_of(commit) {
            self.click_row_in(ix, gpui_kit::Modifiers::default(), None, window, cx);
        }
        self.ref_popup = popup;
        self.pick_pill(commit, target);
        self.toggle_ref_popup(commit, pressed, pressed, lane, cx);
        cx.notify();
    }

    /// Right on the selected commit: the popup of its other refs, or the status line says there are none.
    pub fn open_ref_popup_selected(&mut self, cx: &mut Context<Self>) {
        let Some(commit) = self.selected_commit() else {
            return;
        };
        let fallback = (self.selected_row_origin(), cx.global::<Skin>().accent);
        if !self.open_popup(commit, PopupOpened::Keyboard, fallback, None, cx) {
            self.say(msg::input::NO_OTHER_REFS.get().to_string(), cx);
        }
    }

    /// A ref carried over `commit`'s `+N` chip (`chip` its bounds, `at` the pointer): the popup of its other
    /// refs opens under the chip, so a row of it can take the drop. A popup already open stays while the
    /// pointer is inside it (it is drawn over the chips below its own).
    pub fn drag_over_chip(
        &mut self,
        commit: Oid,
        chip: Bounds<Pixels>,
        at: Point<Pixels>,
        lane: Hsla,
        cx: &mut Context<Self>,
    ) {
        if !chip.contains(&at) {
            return;
        }
        if let Some(p) = self.ref_popup.as_mut() {
            // The list the pointer opened becomes the drag's: it closes once the drag has left it.
            if p.commit == commit && p.opened == PopupOpened::Hover {
                p.opened = PopupOpened::Drag;
                p.drag_anchor = Some(chip);
                return;
            }
            if p.commit == commit || self.inside_ref_popup(at) {
                return;
            }
        }
        self.open_popup(
            commit,
            PopupOpened::Drag,
            (chip.bottom_left(), lane),
            Some(chip),
            cx,
        );
    }

    /// Any move of a carried ref: a popup a drag opened closes once the pointer has left both its chip and
    /// the popup.
    pub(super) fn drag_moved(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(anchor) = self.ref_popup.as_ref().and_then(|p| p.drag_anchor) else {
            return;
        };
        // Not drawn yet: where it is is not known.
        if self.ref_popup_bounds.get().is_none() {
            return;
        }
        if anchor.dilate(px(2.0)).contains(&at) || self.inside_ref_popup(at) {
            return;
        }
        // The stretch of the chip's row right over the list (it hangs from the chip and is wider): the
        // way from the chip into the list.
        let over_list = self.ref_popup_bounds.get().is_some_and(|b| {
            at.x >= b.left() && at.x < b.right() && at.y >= anchor.top() && at.y < b.top()
        });
        if over_list {
            return;
        }
        self.close_ref_popup(cx);
    }

    fn inside_ref_popup(&self, at: Point<Pixels>) -> bool {
        self.ref_popup_bounds.get().is_some_and(|b| b.contains(&at))
    }

    /// The ref of the popup's selected row, while the popup is open (the target of the Refs keys there).
    pub fn popup_target(&self) -> Option<crate::ref_target::RefTarget> {
        let p = self.ref_popup.as_ref()?;
        self.popup_pills(p.commit, p.shown)
            .get(p.selected)
            .map(target_of)
    }

    /// The `+N` popup is pinned (its selected row highlighted): the mark and drop commands act on that row.
    pub fn popup_from_keyboard(&self) -> bool {
        self.ref_popup.as_ref().is_some_and(RefPopup::pinned)
    }

    pub fn close_ref_popup(&mut self, cx: &mut Context<Self>) {
        if self.ref_popup.take().is_some() {
            cx.notify();
        }
    }

    /// Up (`-1`) or Down (`1`): the popup's own cursor, which stops at the ends like the terminal UI's. A
    /// key pins a popup the pointer opened (its highlight shows from then on).
    pub fn move_ref_popup(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(p) = self.ref_popup.as_ref() else {
            return;
        };
        let count = self.popup_pills(p.commit, p.shown).len();
        if count == 0 {
            return;
        }
        if let Some(p) = self.ref_popup.as_mut() {
            p.selected = p.selected.saturating_add_signed(delta).min(count - 1);
            if p.opened == PopupOpened::Hover {
                p.opened = PopupOpened::Keyboard;
            }
        }
        cx.notify();
    }

    /// A click on row `row` of the popup: it is the selected one (pinned, highlighted).
    pub fn select_ref_popup_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(p) = self.ref_popup.as_ref() else {
            return;
        };
        let count = self.popup_pills(p.commit, p.shown).len();
        if let Some(p) = self.ref_popup.as_mut().filter(|_| row < count) {
            p.selected = row;
            if p.opened == PopupOpened::Hover {
                p.opened = PopupOpened::Click;
            }
            cx.notify();
        }
    }

    /// Enter: the selected ref is checked out (a remote one through its local twin).
    pub fn run_ref_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.ref_popup.take() else {
            return;
        };
        cx.notify();
        let Some(pill) = self
            .popup_pills(p.commit, p.shown)
            .into_iter()
            .nth(p.selected)
        else {
            return;
        };
        let target = target_of(&pill);
        // Out of this update: the window reads the Log while it plans the checkout.
        window.defer(cx, move |window, cx| {
            if let Some(ws) = workspace_of(cx) {
                ws.update(cx, |ws, cx| {
                    ws.run_ref_op(RefOp::Checkout, Some(target), window, cx)
                });
            }
        });
    }

    /// The popup drawn over the Log, its first row over its row's pill.
    pub(super) fn ref_popup_overlay(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.ref_popup.as_ref()?;
        let lane = p.lane;
        let (commit, selected, lit, hovered) = (p.commit, p.selected, p.pinned(), p.hovered);
        // Each row is a pill tall, as the pill the Ref column shows at rest.
        let row_h = zpx(PILL_HEIGHT);
        // Under the pointer a row is the pill's colour lit a little: white laid over it, so the hover is
        // lighter than the pill at rest (the owner's call), on a light theme as on a dark one, and it still
        // reads as that ref's pill.
        let hover_fill = skin
            .pill_bg(lane)
            .blend(gpui_kit::white().opacity(HOVER_LIGHTEN));
        // A row of the list: a pill tall, as wide as the list (the widest ref's), noting the pointer.
        let row = |key: usize, id: (&'static str, usize), cx: &mut Context<Self>| {
            div().id(id).h(row_h).flex_none().on_hover(cx.listener(
                move |this, over: &bool, _, cx| {
                    let Some(p) = this.ref_popup.as_mut() else {
                        return;
                    };
                    let now = if *over {
                        Some(key)
                    } else {
                        p.hovered.filter(|h| *h != key)
                    };
                    if p.hovered != now {
                        p.hovered = now;
                        cx.notify();
                    }
                },
            ))
        };
        // A row's band: rounded like the pill it stands for, with no border, the hover tint under the
        // pointer (the keyboard's row keeps the selection's fill there).
        let band = move |pill: &Pill, on: bool, lit: bool, skin: &Skin| {
            band_element(pill, lane, on, skin)
                .rounded(zpx(PILL_RADIUS))
                .when(lit, |d| d.bg(hover_fill))
        };
        let look = |pill: &Pill, on: bool, lit: bool| {
            let (pill, skin) = (pill.clone(), skin.clone());
            crate::util::drag_copy::look(move |_, _| band(&pill, on, lit, &skin).into_any_element())
        };
        // The row's own pill, over the place it has at rest: what the row's band was (its click selects the
        // row and its ref and pins the list, as the chip's did; a drop on it asks which of the row's refs
        // is meant).
        let all = self.commit_pills(commit);
        let anchor = p.ci.zip(all.get(p.shown).cloned()).map(|(ci, pill)| {
            let me = cx.entity().downgrade();
            let target = target_of(&pill);
            let targets: Vec<_> = all.iter().map(target_of).collect();
            let lit_now = hovered == Some(ANCHOR_ROW);
            row(ANCHOR_ROW, ("log-ref-popup-anchor", ci), cx)
                .child(interactive(
                    POPUP_ANCHOR,
                    commit,
                    &pill,
                    all.iter().map(|p| p.full.clone()).collect(),
                    true,
                    true,
                    (&targets, skin.accent),
                    band(&pill, false, lit_now, skin)
                        .id(("log-band-anchor", ci))
                        .debug_selector(move || format!("log-band-anchor-{ci}"))
                        .on_click(move |ev: &ClickEvent, window, cx| {
                            // A double click goes on to the pill's: it checks the ref out.
                            if ev.click_count() > 1 {
                                return;
                            }
                            cx.stop_propagation();
                            let target = target.clone();
                            let _ = me.update(cx, |l, cx| {
                                l.click_expanded_cell(commit, target, lane, window, cx)
                            });
                        }),
                    look(&pill, false, lit_now),
                ))
                .into_any_element()
        });
        let rows: Vec<AnyElement> = self
            .popup_pills(commit, p.shown)
            .into_iter()
            .enumerate()
            .map(|(i, pill)| {
                let on = lit && i == selected;
                let lit_now = !on && hovered == Some(i);
                row(i, ("log-ref-popup-row", i), cx)
                    .child(interactive(
                        POPUP_ROW_BASE + i,
                        commit,
                        &pill,
                        vec![pill.full.clone()],
                        // A popup row names its ref exactly: a drop on it needs no picking.
                        false,
                        true,
                        (
                            std::slice::from_ref(&super::ref_menu::target_of(&pill)),
                            skin.accent,
                        ),
                        band(&pill, on, lit_now, skin),
                        look(&pill, on, lit_now),
                    ))
                    .into_any_element()
            })
            .collect();
        let me = cx.entity().downgrade();
        let me_leave = me.clone();
        let where_drawn = self.ref_popup_bounds.clone();
        let anchor_cell = p.cell;
        let panel = v_flex()
            .id("log-ref-popup")
            .debug_selector(|| "log-ref-popup".to_string())
            .occlude()
            // No width of its own: every row stretches to the widest ref's (a flex column's children
            // stretch across it), past the Ref column when a name needs it.
            .gap(zpx(ROW_GAP))
            // The Log's own background behind and between the rows, so each row's rounded corners show as a
            // pill's do (over the rows below, never over their pills).
            .bg(skin.bg)
            .on_mouse_down_out(move |e, _, cx| {
                let down = e.position;
                // A press on the Ref cell the list starts from, past the list, is on the unseen chip's
                // place: its click pins the list or, pinned, closes it (`toggle_ref_popup`). Closing it
                // here already would make that click open it again.
                if anchor_cell.is_some_and(|c| c.contains(&down)) {
                    return;
                }
                let _ = me.update(cx, |this, cx| {
                    this.ref_popup_closed = this.ref_popup.as_ref().map(|p| (p.commit, down));
                    this.close_ref_popup(cx)
                });
            })
            // The pointer leaving a hover popup elsewhere than onto its row closes it.
            .on_hover(move |hovered, window, cx| {
                if *hovered {
                    return;
                }
                let at = window.mouse_position();
                let _ = me_leave.update(cx, |this, cx| this.close_hover_popup_if_left(at, cx));
            })
            .children(anchor)
            .children(rows)
            // Where the popup was drawn: a carried ref or the pointer inside it keeps it open.
            .child(
                canvas(
                    move |bounds, _, _| where_drawn.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        Some(
            deferred(
                anchored()
                    .position(p.at)
                    .anchor(Anchor::TopLeft)
                    // Kept in the window up and down only: pushed sideways, its first row would leave the
                    // pill it stands for.
                    .snap_to_window_with_margin(gpui_kit::Edges {
                        top: px(8.0),
                        bottom: px(8.0),
                        left: px(0.0),
                        right: px(0.0),
                    })
                    .child(panel),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}

/// The key of the row's own pill (the popup's first row) in `RefPopup::hovered`.
pub const ANCHOR_ROW: usize = usize::MAX;

/// How much white a row under the pointer takes over its pill's colour.
const HOVER_LIGHTEN: f32 = 0.25;

/// The space between two rows of the list, in logical pixels at 100 %.
const ROW_GAP: f32 = 2.0;

/// The popup's rows are numbered after the Log's own pills (their element ids and test selectors).
pub const POPUP_ROW_BASE: usize = 10_000;

/// The element number of the popup's first row, the row's own pill (its id and test selector, apart from
/// the pill the Ref cell keeps unpainted under it).
pub const POPUP_ANCHOR: usize = POPUP_ROW_BASE - 1;
