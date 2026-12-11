//! Which sub-pane has the keyboard, without a frame around it: the panes draw no box (one hairline
//! between two sub-panes), so the focused one wears an accent bar along the top of its header and a faint
//! accent tint behind that header. Every pane marks its focus through [`bar`] and [`tint`], so the look is
//! the same everywhere and a test finds the bar by its selector (`<name>-focus`).

use crate::theme::Skin;
use gpui_kit::{div, px, Div, Hsla, InteractiveElement as _, SharedString, Styled as _};

/// How thick the bar is, in pixels.
pub const BAR: f32 = 2.0;

/// The accent bar over the top edge of the focused sub-pane's header: absolute, so the header keeps its
/// height and nothing moves when the focus comes or goes. Its parent must be `relative`.
pub fn bar(name: impl Into<SharedString>, skin: &Skin) -> Div {
    bar_of(name, skin.accent)
}

/// [`bar`] in `accent` (a pane that keeps its own palette).
pub fn bar_of(name: impl Into<SharedString>, accent: Hsla) -> Div {
    let name: SharedString = name.into();
    div()
        .debug_selector(move || format!("{name}-focus"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(BAR))
        .bg(accent)
}

/// The faint accent tint behind a focused sub-pane's header.
pub fn tint(skin: &Skin) -> Hsla {
    tint_of(skin.accent)
}

/// [`tint`] of `accent`.
pub fn tint_of(accent: Hsla) -> Hsla {
    accent.opacity(0.10)
}
