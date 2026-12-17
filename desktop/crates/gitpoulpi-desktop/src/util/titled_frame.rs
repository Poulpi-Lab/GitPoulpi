//! A box titled on its top border, the way the terminal UI draws one: the title takes the place of the
//! border characters it covers, so no line runs through the text.
//!
//! gpui paints an element's border after its children, so a title placed on a bordered box (even with a
//! background of its own) is crossed by the line. Here the box draws no border of its own: [`border`] is
//! an overlay of three pieces side by side, the left one (top, left and bottom edges), the notch (only
//! the bottom edge, the title sitting on the top edge's line) and the right one (top, right and bottom
//! edges), so the top line stops a little before the title and starts again a little after it.

use gpui_kit::component::h_flex;
use gpui_kit::{
    div, Div, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Styled as _,
};

/// The border of a titled box, to add as a child of a `relative()` box that has no border of its own
/// (give it one pixel more padding on every side instead, the room the border took): it covers the
/// whole box. `title` is drawn on the top line, `left` from the box's left edge, `title_h` tall (its
/// middle on the line); the gap in the line is the title's own width, so a title with a little
/// horizontal padding leaves that much line clear on either side. The three pieces carry the debug
/// selectors `{name}-left`, `{name}-notch` and `{name}-right`.
pub fn border(
    name: &'static str,
    title: impl IntoElement,
    title_h: Pixels,
    left: Pixels,
    color: Hsla,
    radius: Pixels,
) -> Div {
    h_flex()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .items_start()
        .child(
            div()
                .debug_selector(move || format!("{name}-left"))
                .flex_none()
                .h_full()
                .w(left)
                .border_t_1()
                .border_l_1()
                .border_b_1()
                .border_color(color)
                .rounded_tl(radius)
                .rounded_bl(radius),
        )
        .child(
            div()
                .debug_selector(move || format!("{name}-notch"))
                .flex_none()
                .h_full()
                .border_b_1()
                .border_color(color)
                .child(div().relative().top(-title_h / 2.0).h(title_h).child(title)),
        )
        .child(
            div()
                .debug_selector(move || format!("{name}-right"))
                .flex_1()
                .h_full()
                .border_t_1()
                .border_r_1()
                .border_b_1()
                .border_color(color)
                .rounded_tr(radius)
                .rounded_br(radius),
        )
}
