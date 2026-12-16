//! The sections' sizes (`fit.rs` lays them out): a drag on the line between two sections moves space from
//! one to its neighbours, and `Ctrl+N +` / `Ctrl+N -` (the keyboard twin) grow or shrink the section the
//! cursor is in by one row, taking it from the next open section (the last one: from the one above).
//!
//! The sizes are kept as the terminal UI keeps its own (`sidebar_heights` of the session's layout, the
//! section's body rows plus its two border rows, by `SidebarSection::index`; `0` is "automatic"), so a
//! restart and the other interface start from the same choice. Within a session the exact pixel sizes are
//! kept as well, so nothing moves by a fraction of a row when a drag ends.

use std::collections::HashMap;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_i18n::msg;
use gpui_kit::Context;

use super::fit::{cascade, whole_rows, Share, Slot, HEAD};
use super::model::Kind;
use super::{row_h, RefsPanel};

/// The persisted slot of a section: `kind.section().index()`, a value of `0` meaning automatic.
pub(super) fn stored(heights: &[u16], index: usize) -> Option<u16> {
    heights
        .get(index)
        .copied()
        .filter(|h| *h > 2)
        .map(|h| h - 2)
}

/// The shared section of a slot (its place in the persisted heights).
fn section_of(slot: Slot) -> SidebarSection {
    match slot {
        Slot::Refs(ki) => Kind::ALL[ki.min(Kind::ALL.len() - 1)].section(),
        Slot::Hosting(0) => SidebarSection::PullRequests,
        Slot::Hosting(_) => SidebarSection::Issues,
    }
}

/// The bottom strip of a body, under its last whole row.
fn strip() -> f32 {
    crate::zoom::scale(8.0)
}

fn head() -> f32 {
    crate::zoom::scale(HEAD)
}

/// One section of the stack, in drawing order.
#[derive(Debug, Clone, Copy)]
pub(super) struct Item {
    pub slot: Slot,
    /// Open with rows: it takes part in the sharing.
    pub flexible: bool,
    /// The whole section (header and body) as its rows ask for it, up to a limit.
    pub natural: f32,
    /// The least it keeps: its header and one row.
    pub min: f32,
}

/// A line between two sections being dragged.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SplitDrag {
    /// The stack item the line is under (what lights it).
    item: usize,
    /// The flexible section the line is under, in [`SplitDrag::slots`].
    boundary: usize,
    start_y: f32,
    slots: Vec<Slot>,
    sizes: Vec<f32>,
    mins: Vec<f32>,
}

impl RefsPanel {
    /// The sections of the stack in drawing order: the Refs ones, then the hosting lists.
    pub(super) fn items(&self, cx: &gpui_kit::App) -> Vec<Item> {
        let min = head() + Self::body_px(1);
        let mut out: Vec<Item> = self
            .sections
            .iter()
            .map(|s| {
                let ki = Kind::ALL.iter().position(|k| *k == s.kind).unwrap_or(0);
                Item {
                    slot: Slot::Refs(ki),
                    flexible: !self.closed.contains(&s.kind) && !s.rows.is_empty(),
                    natural: head() + Self::auto_body_px(s.rows.len()),
                    min,
                }
            })
            .collect();
        out.extend(self.hosting.read(cx).stack_items().into_iter().map(
            |(key, flexible, body, least)| Item {
                slot: Slot::Hosting(key),
                flexible,
                natural: head() + body,
                min: head() + least,
            },
        ));
        out
    }

    /// The size the user gave `slot`: this session's exact one, else the stored rows.
    fn user_size(&self, slot: Slot) -> Option<f32> {
        if let Some(px) = self.sizes.get(&slot) {
            return Some(crate::zoom::scale(*px));
        }
        stored(&self.heights, section_of(slot).index())
            .map(|rows| head() + Self::body_px(usize::from(rows)))
    }

    /// Hands every flexible section its part for this frame (`fit.rs`); the hosting lists read theirs.
    pub(super) fn fit_sections(&mut self, cx: &mut Context<Self>) {
        let next: HashMap<Slot, Share> = self
            .items(cx)
            .into_iter()
            .filter(|i| i.flexible)
            .map(|i| {
                let weight = self.user_size(i.slot).unwrap_or(i.natural).max(i.min);
                (i.slot, Share { weight, min: i.min })
            })
            .collect();
        if *self.fitted.borrow() != next {
            *self.fitted.borrow_mut() = next;
            self.hosting.update(cx, |_, cx| cx.notify());
        }
    }

    /// The line under stack item `item` can move space: an open section above it and one below.
    pub(super) fn line_movable(&self, item: usize, cx: &gpui_kit::App) -> bool {
        let items = self.items(cx);
        items.iter().take(item + 1).any(|i| i.flexible)
            && items.iter().skip(item + 1).any(|i| i.flexible)
    }

    /// The flexible sections, their sizes as last drawn and their least.
    fn flexible_now(&self, cx: &gpui_kit::App) -> (Vec<Item>, Vec<f32>) {
        let items: Vec<Item> = self.items(cx).into_iter().filter(|i| i.flexible).collect();
        let drawn = self.drawn.borrow();
        let mut sizes: Vec<f32> = items
            .iter()
            .map(|i| {
                drawn
                    .get(&i.slot)
                    .copied()
                    .or_else(|| self.fitted.borrow().get(&i.slot).map(|s| s.weight))
                    .unwrap_or(i.natural)
            })
            .collect();
        // Sized in this session and not drawn since (two keys in one frame): the sizes asked for, over
        // the height last drawn, rather than the frame before them.
        let asked: Option<Vec<f32>> = items.iter().map(|i| self.user_size(i.slot)).collect();
        if let Some(asked) =
            asked.filter(|_| items.iter().all(|i| self.sizes.contains_key(&i.slot)))
        {
            let (total, want) = (sizes.iter().sum::<f32>(), asked.iter().sum::<f32>());
            if want > 0.0 {
                sizes = asked.iter().map(|a| a * total / want).collect();
            }
        }
        (items, sizes)
    }

    /// A press on the line under stack item `item` (window y `y`): the drag starts from what is drawn.
    pub(crate) fn start_split(&mut self, item: usize, y: f32, cx: &mut Context<Self>) {
        // Dragging a line puts the layout back first, then resizes as before.
        self.restore_sections(cx);
        let all = self.items(cx);
        let above = all.iter().take(item + 1).filter(|i| i.flexible).count();
        let (items, sizes) = self.flexible_now(cx);
        if above == 0 || above >= items.len() {
            return;
        }
        self.split = Some(SplitDrag {
            item,
            boundary: above - 1,
            start_y: y,
            slots: items.iter().map(|i| i.slot).collect(),
            mins: items.iter().map(|i| i.min).collect(),
            sizes,
        });
        cx.notify();
    }

    /// Keeps `sizes` (pixels at the current zoom) as this session's sizes of `slots`.
    fn keep_sizes(&mut self, slots: &[Slot], sizes: &[f32]) {
        let unit = crate::zoom::scale(1.0).max(f32::EPSILON);
        for (slot, size) in slots.iter().zip(sizes) {
            self.sizes.insert(*slot, size / unit);
        }
    }

    /// Writes the sizes of `slots` in the session's layout, in the terminal UI's rows.
    fn persist_sizes(&mut self, slots: &[Slot], sizes: &[f32]) {
        for (slot, size) in slots.iter().zip(sizes) {
            let index = section_of(*slot).index();
            if self.heights.len() <= index {
                self.heights.resize(index + 1, 0);
            }
            // The whole rows its body shows, as the status line says.
            let rows = (whole_rows(size - head(), row_h(), strip()) as u16).min(998);
            self.heights[index] = rows + 2;
        }
        gitpoulpi_link::session_store::save_sidebar_heights(self.backend.session(), &self.heights);
    }

    /// The pointer moved with a line held: the sections on both sides follow it (`fit::cascade`).
    pub(super) fn drag_split(&mut self, y: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.split.clone() else {
            return;
        };
        let next = cascade(&drag.sizes, &drag.mins, drag.boundary, y - drag.start_y);
        self.keep_sizes(&drag.slots, &next);
        self.fit_sections(cx);
        cx.notify();
    }

    /// The line was let go: the sizes are kept (the terminal UI's, in the session's layout).
    pub(super) fn end_split(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.split.take() {
            let sizes: Vec<f32> = drag
                .slots
                .iter()
                .map(|s| self.user_size(*s).unwrap_or(0.0))
                .collect();
            self.persist_sizes(&drag.slots, &sizes);
            cx.notify();
        }
    }

    /// The line under section `si`: a splitter when it can move space between open sections, else the
    /// plain hairline.
    pub(super) fn section_splitter(
        &mut self,
        si: usize,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        use gpui_kit::{InteractiveElement as _, IntoElement as _, MouseButton};
        use gpui_kit::{ParentElement as _, Styled as _};
        let skin = cx.global::<crate::theme::Skin>().clone();
        // Nothing under the last section: no line, the section reaches the pane's bottom.
        if !self.has_line_under(si, cx) {
            return gpui_kit::div().into_any_element();
        }
        // A carried header over the gap this line is: the drop line is drawn on the line itself, where the
        // lit line of a resize lies (`splitter::lit_offset`), so it marks the boundary the section lands on.
        let drop = (self.section_drop.map(|(_, gap)| gap) == Some(si + 1)).then(|| {
            gpui_kit::div()
                .debug_selector(|| "sec-drop-line".into())
                .absolute()
                .left_0()
                .right_0()
                .top(gpui_kit::px(crate::util::splitter::lit_offset()))
                .h(gpui_kit::px(crate::util::splitter::LIT_PX))
                .bg(skin.accent)
        });
        if !self.line_movable(si, cx) {
            return crate::util::splitter::rule(format!("sec-rule-{si}"), &skin)
                .relative()
                .children(drop)
                .into_any_element();
        }
        let held = self.held_line() == Some(si);
        crate::util::splitter::grip_bounding(
            format!("sec-split-{si}"),
            crate::util::splitter::Line::Horizontal,
            held,
            Some(skin.border),
            &skin,
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.start_split(si, ev.position.y.as_f32(), cx);
            }),
        )
        .children(drop)
        .into_any_element()
    }

    /// Whether a line (a splitter or a plain rule) is drawn under stack item `si`: under every one but the
    /// last of the stack.
    pub(super) fn has_line_under(&self, si: usize, cx: &gpui_kit::App) -> bool {
        si + 1 < self.items(cx).len()
    }

    /// Tells the hosting lists which of their lines move space this frame.
    pub(super) fn share_lines(&mut self, cx: &mut Context<Self>) {
        let first = self.sections.len();
        let n = self.items(cx).len();
        let movable: Vec<bool> = (0..n).map(|i| self.line_movable(i, cx)).collect();
        let held = self.held_line();
        let changed = {
            let mut lines = self.lines.borrow_mut();
            let changed = lines.first != first || lines.movable != movable || lines.held != held;
            lines.first = first;
            lines.movable = movable;
            lines.held = held;
            changed
        };
        if changed {
            self.hosting.update(cx, |_, cx| cx.notify());
        }
    }

    /// The window-wide pointer listeners while a line is held, so the drag follows the pointer off the pane
    /// and ends wherever the button goes up (the commit column's `drag_tracker`).
    pub(super) fn drag_tracker(&self, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        use gpui_kit::{MouseButton, MouseMoveEvent, MouseUpEvent, Styled as _};
        let entity = cx.entity();
        let held = self.split.is_some();
        gpui_kit::canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !held {
                    return;
                }
                let moving = entity.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    moving.update(cx, |this, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            this.drag_split(ev.position.y.as_f32(), cx);
                        } else {
                            this.end_split(cx);
                        }
                    });
                });
                let up = entity.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        up.update(cx, |this, cx| this.end_split(cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    /// The stack item whose line is held, if any.
    pub(super) fn held_line(&self) -> Option<usize> {
        self.split.as_ref().map(|d| d.item)
    }

    /// Scrolls the stack so section `kind` is on screen (the keyboard moved to it).
    pub(super) fn reveal_section(&mut self, kind: Kind) {
        if let Some(si) = self.sections.iter().position(|s| s.kind == kind) {
            self.pane_scroll.scroll_to_item(2 * si);
        }
    }

    /// Whether a line between sections is being dragged (tests).
    pub fn is_splitting(&self) -> bool {
        self.split.is_some()
    }

    /// The whole body rows a section shows now (tests, the status line).
    pub fn section_rows_shown(&self, kind: Kind) -> u16 {
        self.shown_rows(kind)
    }

    fn shown_rows(&self, kind: Kind) -> u16 {
        let ki = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        if let Some(h) = self.bodies.borrow().get(&Slot::Refs(ki)) {
            return whole_rows(*h, row_h(), strip()) as u16;
        }
        let rows = self.section(kind).map_or(1, |s| s.rows.len());
        whole_rows(Self::auto_body_px(rows), row_h(), strip()) as u16
    }

    /// The section the keys act on: the one the cursor is in, else the first.
    pub fn active_kind(&self) -> Option<Kind> {
        self.cursor
            .as_ref()
            .map(|(k, _)| *k)
            .filter(|k| self.sections.iter().any(|s| s.kind == *k))
            .or_else(|| self.sections.first().map(|s| s.kind))
    }

    /// The body rows the user gave `kind` as stored, when it was resized.
    pub fn user_rows(&self, kind: Kind) -> Option<u16> {
        stored(&self.heights, kind.section().index())
    }

    /// The pixels of a section's body for `rows` rows.
    pub(super) fn body_px(rows: usize) -> f32 {
        rows.max(1) as f32 * row_h() + strip()
    }

    /// The pixels of an automatic section's body: its rows up to a limit of about 240 pixels, in whole rows.
    pub(super) fn auto_body_px(rows: usize) -> f32 {
        let cap = ((crate::zoom::scale(240.0) - strip()) / row_h()).floor() as usize;
        Self::body_px(rows.min(cap.max(1)))
    }

    /// Grows (`delta > 0`) or shrinks the active section by `delta` rows, the space coming from (or going
    /// to) the next open section, or the one above for the last. Returns the status line.
    pub fn resize_section(&mut self, delta: i32, cx: &mut Context<Self>) -> String {
        // Growing or shrinking a section puts the layout back first.
        self.restore_sections(cx);
        let Some(kind) = self.active_kind() else {
            return String::new();
        };
        let title = kind.section().display_title();
        let ki = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        let (items, sizes) = self.flexible_now(cx);
        let Some(at) = items.iter().position(|i| i.slot == Slot::Refs(ki)) else {
            return msg::input::section_not_expanded(title);
        };
        // Measured from the height the section is drawn at, a row at a time.
        let step = delta as f32 * row_h();
        let next = if at + 1 < items.len() {
            cascade(&sizes, &mins_of(&items), at, step)
        } else if at > 0 {
            cascade(&sizes, &mins_of(&items), at - 1, -step)
        } else {
            sizes.clone()
        };
        let slots: Vec<Slot> = items.iter().map(|i| i.slot).collect();
        self.keep_sizes(&slots, &next);
        self.persist_sizes(&slots, &next);
        // What the body shows at its new size (the frame drawn next agrees).
        let body = next[at] - head();
        let ki_slot = Slot::Refs(ki);
        self.bodies.borrow_mut().insert(ki_slot, body);
        self.fit_sections(cx);
        cx.notify();
        msg::input::section_rows(whole_rows(body, row_h(), strip()) as u64, title)
    }

    /// Every section back to its automatic size.
    pub fn reset_section_sizes(&mut self, cx: &mut Context<Self>) -> String {
        self.heights.clear();
        self.sizes.clear();
        gitpoulpi_link::session_store::save_sidebar_heights(self.backend.session(), &self.heights);
        self.fit_sections(cx);
        cx.notify();
        msg::input::SECTIONS_AUTO_HEIGHT.get().to_string()
    }

    /// The whole height of each section as last drawn, in stack order (tests: they add up to the pane).
    pub fn section_heights_drawn(&self, cx: &gpui_kit::App) -> Vec<(Slot, f32)> {
        let drawn = self.drawn.borrow();
        self.items(cx)
            .into_iter()
            .filter_map(|i| drawn.get(&i.slot).map(|h| (i.slot, *h)))
            .collect()
    }
}

fn mins_of(items: &[Item]) -> Vec<f32> {
    items.iter().map(|i| i.min).collect()
}
