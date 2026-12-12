//! Which sub-pane has the keyboard, as the terminal UI shows it: the focused pane is framed in
//! `ui.border_focused`. The panes draw no box of their own (one hairline between two sub-panes), so the
//! focused one gets that frame drawn over its edges, last, absolute: nothing moves when the focus comes or
//! goes, and its title row looks the same either way (a bar or a tint over a header read as a highlight
//! of the header). Every pane marks its focus through [`frame`], so the look is the same everywhere and a
//! test finds the frame by its selector (`<name>-focus`).

use crate::theme::Skin;
use gpui_kit::{div, Div, Hsla, InteractiveElement as _, SharedString, Styled as _};

/// The focus frame over the edges of the sub-pane it is a child of, in `ui.border_focused`. Its parent
/// must be `relative`, and add it last so it is drawn over the pane's content.
pub fn frame(name: impl Into<SharedString>, skin: &Skin) -> Div {
    frame_of(name, skin.border_focused)
}

/// [`frame`] in `color` (a pane that keeps its own palette).
pub fn frame_of(name: impl Into<SharedString>, color: Hsla) -> Div {
    let name: SharedString = name.into();
    div()
        .debug_selector(move || format!("{name}-focus"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .border_1()
        .border_color(color)
}

/// The faint accent tint of a place something carried can be dropped on.
pub fn tint(skin: &Skin) -> Hsla {
    skin.accent.opacity(0.10)
}
