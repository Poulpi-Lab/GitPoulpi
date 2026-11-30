//! The editor's minimap: a narrow overview of the whole file beside the text, one short bar per slice of
//! lines as long as the text there, with the lines in view outlined; a click or a drag on it scrolls there.
//! The setting is `ui.minimap`, shared with the diff's minimap and the terminal UI (`Alt+M` flips it).

use crate::zoom::zpx;
use gpui_kit::{
    canvas, div, fill, point, px, size, AnyElement, Bounds, Context, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, Styled as _,
};

use super::EditorPanel;
use crate::theme::Skin;

/// The strip's width.
pub const WIDTH: f32 = 56.0;
/// Pixels one slice of lines takes.
const SLICE: f32 = 2.0;
/// The longest line the strip draws at full width, in characters.
const FULL_CHARS: usize = 100;

impl EditorPanel {
    /// Whether the minimap is turned on (`ui.minimap`).
    pub fn minimap_on(cx: &gpui_kit::App) -> bool {
        crate::prefs::PrefsStore::get(cx).ui().minimap
    }

    /// Scrolls so the line under the pointer (at window `y`) is in the middle of the view.
    pub(super) fn minimap_to(&mut self, y: f32, cx: &mut Context<Self>) {
        let b = self.minimap_at.get();
        let total = self.doc.line_count().max(1);
        let h = b.size.height.as_f32().max(1.0);
        let at = ((y - b.origin.y.as_f32()) / h).clamp(0.0, 1.0);
        let line = (at * total as f32) as usize;
        let half = self.surface.rows.get() / 2;
        self.surface.top = line.saturating_sub(half).min(total - 1);
        self.surface.follow = false;
        cx.notify();
    }

    /// The strip: bars for the lines, the view outlined.
    pub(super) fn minimap(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let lens: Vec<u16> = (0..self.doc.line_count())
            .map(|i| self.doc.line(i).trim().chars().count().min(FULL_CHARS) as u16)
            .collect();
        let (text, border) = (skin.muted, skin.border);
        let top = self.surface.top;
        let visible = self.surface.rows.get().max(1) as f32;
        let placed = self.minimap_at.clone();
        let strip = canvas(
            move |bounds, _, _| placed.set(bounds),
            move |bounds, _, window, _| {
                let total = lens.len();
                if total == 0 {
                    return;
                }
                let (x0, y0) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
                let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                let slices = ((h / SLICE) as usize).clamp(1, total);
                for s in 0..slices {
                    let from = s * total / slices;
                    let to = ((s + 1) * total / slices).max(from + 1).min(total);
                    let chars = lens[from..to].iter().copied().max().unwrap_or(0) as usize;
                    if chars == 0 {
                        continue;
                    }
                    let bar = (chars as f32 / FULL_CHARS as f32).max(0.08) * (w - 4.0);
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(x0 + 2.0), px(y0 + s as f32 * h / slices as f32)),
                            size(px(bar), px((h / slices as f32 - 0.5).max(1.0))),
                        ),
                        text.opacity(0.35),
                    ));
                }
                // The lines in view.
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
            .id("editor-minimap")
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
