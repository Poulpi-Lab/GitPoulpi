//! The "other refs on this commit" popup of the Ref column's `+N` chip (the terminal UI's `RefPopupState`):
//! a click on the chip, or Right on the selected commit, lists the refs the column has no room for. Every
//! row is a pill like the column's own (right click: its menu, drag: drop it, double click: check it out);
//! Up / Down move, Enter checks the selected one out, Escape or a click elsewhere closes.
//!
//! A ref carried over a chip opens that commit's popup (`drag_over_chip`), so a drop can name one of the
//! refs the column hides exactly; that popup closes again once the drag has left both the chip and the
//! popup (the terminal UI's hover popup, which only stays while the pointer is on its row or in it). With
//! the popup open, the Refs keys `m` / `Shift+M` mark its selected row as the drop source or drop the marked
//! ref on it (`popup_target`).

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg;
use gpui_kit::component::v_flex;
use gpui_kit::{
    actions, anchored, canvas, deferred, div, px, Anchor, AnyElement, Bounds, Context, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, Point,
    Styled as _, Window,
};

use super::pills::{pill_element, pills_for, Pill};
use super::ref_menu::{interactive, target_of};
use super::LogPanel;
use crate::app::workspace_of;
use crate::commands::refs_ops::RefOp;
use crate::theme::Skin;

actions!(
    gp_log_ref_popup,
    [OpenRefPopup, PopupUp, PopupDown, PopupRun, PopupClose]
);

/// The key context the Log adds while the popup is open: its keys win over the Log's own.
pub const POPUP_CONTEXT: &str = "GpLogRefPopup";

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

/// What the open popup is about.
#[derive(Clone, Debug)]
pub struct RefPopup {
    pub commit: Oid,
    /// Where it hangs from.
    pub at: Point<Pixels>,
    /// The lane colour of the commit (the pills take their tint from it); `None` from the keyboard.
    pub lane: Option<Hsla>,
    /// The row the keyboard is on.
    pub selected: usize,
    /// The pill the Ref column shows itself: the popup lists the others.
    pub shown: usize,
    /// Opened by a ref carried over the chip: the chip's bounds. The popup closes once the drag leaves
    /// both the chip and the popup.
    pub drag_anchor: Option<Bounds<Pixels>>,
}

impl LogPanel {
    /// The refs the popup lists for `commit`: every pill but the one the column shows.
    fn popup_pills(&self, commit: Oid, shown: usize) -> Vec<Pill> {
        let pills = self
            .data
            .refs_by_commit
            .get(&commit)
            .map(|idxs| pills_for(&self.data.refs, idxs))
            .unwrap_or_default();
        pills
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

    /// A click on a commit's `+N` chip at `pressed` (the pointer): opens the popup at `at`, or closes it when
    /// it is that commit's.
    pub fn toggle_ref_popup(
        &mut self,
        commit: Oid,
        pressed: Point<Pixels>,
        at: Point<Pixels>,
        lane: Option<Hsla>,
        cx: &mut Context<Self>,
    ) {
        if self.ref_popup.as_ref().is_some_and(|p| p.commit == commit) {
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
        let shown = self
            .pill_cursor()
            .filter(|(oid, _)| *oid == commit)
            .map_or(0, |(_, i)| i);
        if self.popup_pills(commit, shown).is_empty() {
            return;
        }
        self.ref_popup = Some(RefPopup {
            commit,
            at,
            lane,
            selected: 0,
            shown,
            drag_anchor: None,
        });
        cx.notify();
    }

    /// Right on the selected commit: the popup of its other refs, or the status line says there are none.
    pub fn open_ref_popup_selected(&mut self, cx: &mut Context<Self>) {
        let Some(commit) = self.selected_commit() else {
            return;
        };
        let shown = self
            .pill_cursor()
            .filter(|(oid, _)| *oid == commit)
            .map_or(0, |(_, i)| i);
        if self.popup_pills(commit, shown).is_empty() {
            return self.say(msg::input::NO_OTHER_REFS.get().to_string(), cx);
        }
        let at = self.selected_row_origin();
        self.ref_popup = Some(RefPopup {
            commit,
            at,
            lane: None,
            selected: 0,
            shown,
            drag_anchor: None,
        });
        cx.notify();
    }

    /// A ref carried over `commit`'s `+N` chip (`chip` its bounds, `at` the pointer): the popup of its other
    /// refs opens under the chip, so a row of it can take the drop. A popup already open stays while the
    /// pointer is inside it (it is drawn over the chips below its own).
    pub fn drag_over_chip(
        &mut self,
        commit: Oid,
        chip: Bounds<Pixels>,
        at: Point<Pixels>,
        lane: Option<Hsla>,
        cx: &mut Context<Self>,
    ) {
        if !chip.contains(&at) {
            return;
        }
        if let Some(p) = self.ref_popup.as_ref() {
            if p.commit == commit || self.inside_ref_popup(at) {
                return;
            }
        }
        let shown = self
            .pill_cursor()
            .filter(|(oid, _)| *oid == commit)
            .map_or(0, |(_, i)| i);
        if self.popup_pills(commit, shown).is_empty() {
            return;
        }
        self.ref_popup = Some(RefPopup {
            commit,
            at: chip.bottom_left(),
            lane,
            selected: 0,
            shown,
            drag_anchor: Some(chip),
        });
        self.ref_popup_bounds.set(None);
        cx.notify();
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

    /// The `+N` popup is open from the keyboard: the mark and drop commands act on its selected row.
    pub fn popup_from_keyboard(&self) -> bool {
        self.ref_popup.as_ref().is_some_and(|p| p.lane.is_none())
    }

    pub fn close_ref_popup(&mut self, cx: &mut Context<Self>) {
        if self.ref_popup.take().is_some() {
            cx.notify();
        }
    }

    /// Up (`-1`) or Down (`1`): the popup's own cursor, which stops at the ends like the terminal UI's.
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
        }
        cx.notify();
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

    /// The popup drawn over the Log, hanging from where it was opened.
    pub(super) fn ref_popup_overlay(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.ref_popup.as_ref()?;
        let lane = p.lane.unwrap_or(skin.accent);
        let (commit, selected) = (p.commit, p.selected);
        let rows: Vec<AnyElement> = self
            .popup_pills(commit, p.shown)
            .into_iter()
            .enumerate()
            .map(|(i, pill)| {
                let on = i == selected;
                interactive(
                    POPUP_ROW_BASE + i,
                    commit,
                    &pill,
                    vec![pill.full.clone()],
                    // A popup row names its ref exactly: a drop on it needs no picking.
                    false,
                    (
                        std::slice::from_ref(&super::ref_menu::target_of(&pill)),
                        skin.accent,
                    ),
                    div()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(if on {
                            skin.accent
                        } else {
                            gpui_kit::transparent_black()
                        })
                        .child(pill_element(&pill, 0, lane, skin, None, None)),
                )
                .into_any_element()
            })
            .collect();
        let me = cx.entity().downgrade();
        let where_drawn = self.ref_popup_bounds.clone();
        let panel = v_flex()
            .id("log-ref-popup")
            .debug_selector(|| "log-ref-popup".to_string())
            .occlude()
            .gap(px(3.0))
            .p(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.side_bg)
            .shadow_md()
            .on_mouse_down_out(move |e, _, cx| {
                let down = e.position;
                let _ = me.update(cx, |this, cx| {
                    this.ref_popup_closed = this.ref_popup.as_ref().map(|p| (p.commit, down));
                    this.close_ref_popup(cx)
                });
            })
            .children(rows)
            // Where the popup was drawn: a carried ref inside it keeps it open (`drag_moved`).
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
                    .snap_to_window_with_margin(px(8.0))
                    .child(panel),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}

/// The popup's rows are numbered after the Log's own pills (their element ids and test selectors).
pub const POPUP_ROW_BASE: usize = 10_000;
