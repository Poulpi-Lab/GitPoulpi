//! Ref pills as a place for the ref menu: a right click opens it, a double click checks the branch out,
//! and a click picks the pill, so the menu key opens the same menu from the keyboard (`picked_pill`).

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::AppContext as _;
use gpui_kit::{
    div, App, ClickEvent, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    Pixels, Point, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::pills::{Pill, PillKind};
use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg;

use super::LogPanel;
use crate::app::workspace_of;
use crate::panels::refs::{DragPreview, DraggedRef};
use crate::ref_target::RefTarget;

/// The target a pill stands for.
pub fn target_of(p: &Pill) -> RefTarget {
    match p.kind {
        PillKind::Local => RefTarget::Local(p.full.clone()),
        PillKind::Remote => RefTarget::Remote(p.full.clone()),
        PillKind::Tag => RefTarget::Tag(p.full.clone()),
    }
}

/// Wraps a pill so it answers the mouse: right click for the menu, double click to check out. `on_row`: the
/// pill is the one a Log row shows for all its refs, so a drop on it first asks which ref is meant when
/// several can take it (a row of the `+N` popup is exact). `fill`: the pill is a band of the expanded refs,
/// as wide and as tall as its place, so the whole row is the ref's target.
#[allow(clippy::too_many_arguments)]
pub(super) fn interactive(
    ix: usize,
    commit: Oid,
    pill: &Pill,
    all: Vec<String>,
    on_row: bool,
    fill: bool,
    lit: (&[RefTarget], gpui_kit::Hsla),
    element: impl IntoElement,
) -> impl IntoElement {
    let target = target_of(pill);
    let double = target.clone();
    let picked = target.clone();
    let dragged = target.clone();
    let dropped = target.clone();
    // Only a row with a single ref says its name on hover (the terminal UI's rule): a row with more opens
    // the `+N` popup of the others instead, a real list to pick from, and a row of that popup is already
    // its ref's name.
    let tip = (on_row && all.len() == 1).then(|| pill.full.clone());
    let draggable = matches!(
        target,
        RefTarget::Local(_) | RefTarget::Remote(_) | RefTarget::Tag(_)
    );
    let preview = pill.full.clone();
    // The pill stands for a branch and its remote-tracking branch at one commit.
    let combined = pill.combined_remote;
    let el = div()
        .min_w_0()
        .when(fill, |d| d.size_full())
        .id(("log-pill", ix))
        .debug_selector(move || format!("log-pill-{ix}"))
        // A ref pill is picked up like a Refs sidebar row and dropped on another pill or a sidebar row:
        // the drop opens the menu of what to do with the pair. A pill of the Log's Ref column shows the open
        // hand (the owner's call: it is carried more than clicked); a row of the `+N` popup is a menu row,
        // the pointing hand. Both take the closed hand while carried.
        .when(!draggable, |d| d.point_hover())
        .when(draggable && on_row, |d| {
            let dragged = dragged.clone();
            let preview = preview.clone();
            d.grab_drag(DraggedRef(dragged, combined), move |v, at, _, cx| {
                crate::panels::refs::drop_lit::note(&v.0);
                cx.new(|_| DragPreview(preview.clone(), at))
            })
        })
        .when(draggable && !on_row, |d| {
            d.point_drag(DraggedRef(dragged, combined), move |v, at, _, cx| {
                crate::panels::refs::drop_lit::note(&v.0);
                cx.new(|_| DragPreview(preview.clone(), at))
            })
        })
        .on_drop(move |source: &DraggedRef, window, cx| {
            let (from_pill, source) = (source.1, source.0.clone());
            let (target, at) = (dropped.clone(), window.mouse_position());
            if let Some(ws) = workspace_of(cx) {
                ws.update(cx, |ws, cx| {
                    let combined = crate::daemon::refs_ops::Combined {
                        source: from_pill,
                        target: combined,
                    };
                    if on_row {
                        ws.drop_on_log_pill(source, target, combined, at, window, cx)
                    } else {
                        ws.open_drop_menu(source, target, combined, at, window, cx)
                    }
                });
            }
        })
        .on_mouse_down(MouseButton::Right, move |ev, window, cx| {
            cx.stop_propagation();
            let (target, at) = (target.clone(), ev.position);
            // Asked before the Log is updated: the window state reads the Log too.
            let palette = crate::commands::context::window_state(window, cx).palette_context();
            if let Some(ws) = workspace_of(cx) {
                let log = ws.read(cx).log.clone();
                log.update(cx, |l, cx| {
                    l.open_pill_menu(commit, target, at, palette, window, cx)
                });
            }
        })
        .on_click(move |ev: &ClickEvent, window: &mut Window, cx: &mut App| {
            if ev.click_count() < 2 {
                if let Some(ws) = workspace_of(cx) {
                    let picked = picked.clone();
                    ws.update(cx, |ws, cx| ws.pick_log_pill(commit, picked, cx));
                    // A row of the `+N` popup: the click selects it (Enter then checks it out).
                    if !on_row {
                        let log = ws.read(cx).log.clone();
                        let row = ix.saturating_sub(super::ref_popup::POPUP_ROW_BASE);
                        log.update(cx, |l, cx| l.select_ref_popup_row(row, cx));
                    }
                }
            } else {
                let target = double.clone();
                if let Some(ws) = workspace_of(cx) {
                    ws.update(cx, |ws, cx| {
                        ws.run_ref_op(
                            crate::commands::refs_ops::RefOp::Checkout,
                            Some(target),
                            window,
                            cx,
                        )
                    });
                }
            }
        })
        .child(element)
        // While a ref is carried: lit when this pill (one of its row's refs, for a row's pill) can take it.
        .children(crate::panels::refs::drop_lit::overlay(
            ("log-pill-lit", ix),
            format!("log-pill-{ix}"),
            lit.0,
            lit.1,
        ));
    match tip {
        Some(tip) => super::tips::with_tip(el, tip).into_any_element(),
        None => el.into_any_element(),
    }
}

impl LogPanel {
    /// Remembers the clicked pill of `commit`.
    pub fn pick_pill(&mut self, commit: Oid, target: RefTarget) {
        self.pill_ix = (self.selected_commit() == Some(commit))
            .then(|| {
                self.pills_of_selected()
                    .iter()
                    .position(|p| target_of(p) == target)
            })
            .flatten();
        self.pill = Some((commit, target));
    }

    /// The pills of the selected commit, in the order the Ref column lists them.
    pub fn pills_of_selected(&self) -> Vec<Pill> {
        let Some(oid) = self.selected_commit() else {
            return Vec::new();
        };
        self.pills_of(oid)
    }

    /// The pills of commit `oid`, in the order the Ref column lists them.
    pub fn pills_of(&self, oid: Oid) -> Vec<Pill> {
        self.data
            .refs_by_commit
            .get(&oid)
            .map(|idxs| super::pills::pills_for(&self.data.refs, idxs))
            .unwrap_or_default()
    }

    /// The commit and pill the pill cursor is on, for painting.
    pub fn pill_cursor(&self) -> Option<(Oid, usize)> {
        let oid = self.selected_commit()?;
        let i = self.pill_ix?;
        // The picked ref, wherever it now sorts: a checkout reorders the pills (the checked-out one leads),
        // and the index alone then named another ref.
        let picked = self
            .pill
            .as_ref()
            .filter(|(c, _)| *c == oid)
            .and_then(|(_, t)| self.pills_of(oid).iter().position(|p| target_of(p) == *t));
        Some((oid, picked.unwrap_or(i)))
    }

    /// Moves the pill cursor to the next (or previous) ref of the selected commit; it wraps. The menu key
    /// then opens that ref's menu, as a right click on the pill does.
    pub fn step_pill(&mut self, forward: bool, cx: &mut gpui_kit::Context<Self>) {
        let Some(oid) = self.selected_commit() else {
            return;
        };
        let pills = self.pills_of_selected();
        if pills.is_empty() {
            self.say(msg::desktop::NO_REFS_ON_COMMIT.get().to_string(), cx);
            return;
        }
        let n = pills.len();
        let next = match (
            self.pill_cursor().map(|(_, i)| i).filter(|i| *i < n),
            forward,
        ) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.pill_ix = Some(next);
        self.pill = Some((oid, target_of(&pills[next])));
        cx.notify();
    }

    /// Drops the pill cursor (Escape).
    pub fn clear_pill_cursor(&mut self, cx: &mut gpui_kit::Context<Self>) {
        self.pill_ix = None;
        self.pill = None;
        cx.notify();
    }

    /// The pill picked on the selected row, if any.
    pub fn picked_pill(&self) -> Option<RefTarget> {
        let selected = self.selected_commit()?;
        self.pill
            .as_ref()
            .filter(|(oid, _)| *oid == selected)
            .map(|(_, t)| t.clone())
    }

    /// Where a menu opened from the keyboard appears (near the Ref column of the Log).
    pub fn selected_row_origin(&self) -> Point<Pixels> {
        Point::new(zpx(320.0), zpx(160.0))
    }
}
