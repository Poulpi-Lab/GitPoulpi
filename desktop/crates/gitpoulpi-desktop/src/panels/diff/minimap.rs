//! The minimap: a narrow overview of the whole diff beside the scrollbar. One short bar per slice of rows,
//! as long as the text there, green for added lines and red for removed ones, with the part in view
//! outlined; a click or a drag on it scrolls there. The setting is `ui.minimap`, shared with the terminal UI.

use crate::zoom::zpx;
use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_app::diff::RowChange;
use gpui_kit::{
    canvas, div, fill, point, px, size, AnyElement, Bounds, Context, InteractiveElement as _,
    IntoElement, ListOffset, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _,
    Pixels, Styled as _,
};

use super::rows::Line;
use super::{line_h, DiffPane};
use crate::theme::Skin;

/// The strip's width.
pub const WIDTH: f32 = 56.0;
/// Pixels one slice of rows takes.
const SLICE: f32 = 2.0;
/// The longest line the strip draws at full width, in characters.
const FULL_CHARS: usize = 100;

/// Where the strip was painted, for mapping a pointer to a row.
pub(super) type Placed = Rc<Cell<Bounds<Pixels>>>;

impl DiffPane {
    /// Whether the minimap is turned on (`ui.minimap`).
    pub fn minimap_on(cx: &gpui_kit::App) -> bool {
        crate::prefs::PrefsStore::get(cx).ui().minimap
    }

    /// The row a pointer at `y` (window coordinates) points at in the strip.
    fn minimap_row(&self, y: f32) -> usize {
        let b = self.minimap_at.get();
        let total = self.rows.lines.len().max(1);
        let h = b.size.height.as_f32().max(1.0);
        let at = ((y - b.origin.y.as_f32()) / h).clamp(0.0, 1.0);
        let row = (at * total as f32) as usize;
        // A click puts the row in the middle of the view, not at its top.
        let half = (self.body_bounds.get().size.height.as_f32() / line_h() / 2.0) as usize;
        row.saturating_sub(half).min(total - 1)
    }

    /// Scrolls the diff to the row the pointer is on.
    pub(super) fn minimap_to(&mut self, y: f32, cx: &mut Context<Self>) {
        let item_ix = self.minimap_row(y);
        self.list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: zpx(0.0),
        });
        cx.notify();
    }

    /// The strip: bars for the rows, the view outlined.
    pub(super) fn minimap(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.rows.clone();
        let colors = skin.diff;
        let (text, border) = (skin.muted, skin.border);
        let top = self.list.logical_scroll_top().item_ix;
        let visible = (self.body_bounds.get().size.height.as_f32() / line_h()).max(1.0);
        let placed = self.minimap_at.clone();
        let strip = canvas(
            move |bounds, _, _| placed.set(bounds),
            move |bounds, _, window, _| {
                let total = rows.lines.len();
                if total == 0 {
                    return;
                }
                let (x0, y0) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
                let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                let slices = ((h / SLICE) as usize).clamp(1, total);
                for s in 0..slices {
                    let from = s * total / slices;
                    let to = ((s + 1) * total / slices).max(from + 1).min(total);
                    // The slice shows its most telling row: a change over plain text.
                    let (mut change, mut chars) = (RowChange::None, 0usize);
                    for r in from..to {
                        let c = rows.meta.get(r).map_or(RowChange::None, |m| m.change);
                        if change == RowChange::None && c != RowChange::None {
                            change = c;
                        }
                        chars = chars.max(match &rows.lines[r] {
                            Line::Full(l) => l.plain().trim().chars().count(),
                            Line::Split(a, b) => [a, b]
                                .into_iter()
                                .flatten()
                                .map(|l| l.plain().trim().chars().count())
                                .max()
                                .unwrap_or(0),
                        });
                    }
                    if chars == 0 && change == RowChange::None {
                        continue;
                    }
                    let color = match change {
                        RowChange::Add => colors.add_fg,
                        RowChange::Del => colors.del_fg,
                        RowChange::Both => colors.hunk_fg,
                        RowChange::None => text.opacity(0.35),
                    };
                    let bar =
                        (chars.min(FULL_CHARS) as f32 / FULL_CHARS as f32).max(0.08) * (w - 4.0);
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(x0 + 2.0), px(y0 + s as f32 * h / slices as f32)),
                            size(px(bar), px((h / slices as f32 - 0.5).max(1.0))),
                        ),
                        color,
                    ));
                }
                // The part in view.
                let y = y0 + top as f32 / total as f32 * h;
                let vh = (visible / total as f32 * h).clamp(4.0, h);
                window.paint_quad(fill(
                    Bounds::new(point(px(x0), px(y)), size(px(w), px(vh))),
                    text.opacity(0.18),
                ));
            },
        )
        .size_full();
        div()
            .id("diff-minimap")
            .flex_none()
            .w(zpx(WIDTH))
            .h_full()
            .border_l_1()
            .border_color(border)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.minimap_drag = true;
                    this.minimap_to(ev.position.y.as_f32(), cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.minimap_drag && ev.dragging() {
                    this.minimap_to(ev.position.y.as_f32(), cx);
                } else {
                    this.minimap_drag = false;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.minimap_drag = false),
            )
            .child(strip)
            .into_any_element()
    }
}
