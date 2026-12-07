//! The thin strip a hidden Refs pane leaves at the window's left edge, as the terminal UI's does: one
//! narrow column with a `›` in the middle, a click (or the pane's key and palette command) brings the
//! pane back. It is drawn in the Log and in every sub-mode, so the pane is always one click away.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::Workspace;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The strip's width.
pub(in crate::app) const STRIP_WIDTH: f32 = 16.0;

impl Workspace {
    /// The restore strip of the Refs pane, while the pane is hidden.
    pub(in crate::app) fn refs_strip(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        if self.show_left {
            return None;
        }
        Some(self.side_strip("refs-strip", "\u{203A}", false, cx))
    }

    /// The restore strip of the Status (details) pane at the right edge, while the pane is hidden: a `\u{2039}`
    /// pointing toward the centre it would come back into, as the terminal UI draws it.
    pub(in crate::app) fn status_strip(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        if self.show_right {
            return None;
        }
        Some(self.side_strip("status-strip", "\u{2039}", true, cx))
    }

    /// The pane's own collapse button, in its top corner (the terminal UI's `render_pane_collapse_button`): a
    /// `‹` at the Refs pane's right end, a `›` at the Status pane's left end, pointing the way the pane
    /// travels when it collapses. Muted at rest, the accent colour under the pointer.
    pub(in crate::app) fn collapse_button(
        &self,
        right: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let skin = cx.global::<Skin>().clone();
        let (id, glyph) = if right {
            ("status-collapse", "\u{203A}")
        } else {
            ("refs-collapse", "\u{2039}")
        };
        let accent = skin.accent;
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .absolute()
            // The Status pane's chevron: at the start of the pane's first title row (the terminal UI's `>`
            // before the pane's title, on its border row), centred on it (the header of the working changes,
            // the commit's details box: 6 px of padding, a 26 px row); the row leaves it the room
            // (`right::CHEVRON_ROOM`), so it covers nothing of the row.
            .when(right, |d| {
                d.top(zpx(12.0))
                    .left(zpx(0.0))
                    .w(zpx(crate::panels::right::CHEVRON_ROOM))
            })
            // The Refs pane's one chevron: at the end of its title row (6 px of padding, a 22 px row),
            // centred on it; the row leaves it the room.
            .when(!right, |d| d.top(zpx(10.0)).right(zpx(6.0)))
            .when(!right, |d| d.w(zpx(14.0)))
            .h(zpx(14.0))
            .flex()
            .items_center()
            .justify_center()
            .text_color(skin.muted)
            .cursor_pointer()
            .hover(move |d| d.text_color(accent))
            .child(glyph)
            .on_click(cx.listener(move |this, _, _, cx| {
                if right {
                    this.toggle_right(cx)
                } else {
                    this.toggle_left(cx)
                }
            }))
            .into_any_element()
    }

    fn side_strip(
        &self,
        id: &'static str,
        glyph: &'static str,
        right: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let skin = cx.global::<Skin>().clone();
        let hot = skin.hover;
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .flex_none()
            .w(zpx(STRIP_WIDTH))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .when(right, |d| d.border_l_1())
            .when(!right, |d| d.border_r_1())
            .border_color(skin.border)
            .text_color(skin.muted)
            .cursor_pointer()
            .hover(move |d| d.bg(hot))
            .child(glyph)
            .on_click(cx.listener(move |this, _, _, cx| {
                if right {
                    this.toggle_right(cx)
                } else {
                    this.toggle_left(cx)
                }
            }))
            .into_any_element()
    }
}
