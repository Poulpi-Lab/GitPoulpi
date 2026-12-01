//! The thin strip a hidden Refs pane leaves at the window's left edge, as the terminal UI's does: one
//! narrow column with a `›` in the middle, a click (or the pane's key and palette command) brings the
//! pane back. It is drawn in the Log and in every sub-mode, so the pane is always one click away.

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
        let skin = cx.global::<Skin>().clone();
        let hot = skin.hover;
        Some(
            div()
                .id("refs-strip")
                .debug_selector(|| "refs-strip".to_string())
                .flex_none()
                .w(zpx(STRIP_WIDTH))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .border_r_1()
                .border_color(skin.border)
                .text_color(skin.muted)
                .cursor_pointer()
                .hover(move |d| d.bg(hot))
                .child("\u{203A}")
                .on_click(cx.listener(|this, _, _, cx| this.toggle_left(cx)))
                .into_any_element(),
        )
    }
}
