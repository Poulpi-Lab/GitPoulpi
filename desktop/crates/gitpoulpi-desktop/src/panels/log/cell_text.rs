//! The one description of the text a Log row's cells (Message, Author, Date, SHA) are drawn with, shared
//! by the renderer and by the column fit so the two cannot drift apart: the Log font
//! (`desktop.ui.font_log_*`: family, size at the zoom, weight), inside the cell's `px_2` padding.
//!
//! The size is explicit pixels, not rems: the Log keeps its own size whatever the Interface font's (the
//! window's rem) is. The built-in look is 13 px at the regular weight (it was the 16 px rem with a bold
//! Message, which read heavy next to the 14 px panes).

use gitpoulpi_config::FontArea;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Font, FontWeight, Hsla, Pixels, SharedString, TextRun, Window};

/// The cell's horizontal padding in rems, per side (`px_2`).
pub const CELL_PAD_REMS: f32 = 0.5;
/// Air left past the text so an ellipsis never shows for a width that was measured exactly.
pub const AIR: f32 = 4.0;

/// The family the cells are drawn in.
pub fn family(_cx: &App) -> SharedString {
    crate::fonts::area(FontArea::Log).family
}

/// The weight of the cells' text (every row's: a row is never bolder for being selected or checked
/// out, it is brighter).
pub fn weight() -> FontWeight {
    crate::fonts::area(FontArea::Log).weight
}

/// The cell text's size in screen pixels.
pub fn size(_window: &Window) -> Pixels {
    size_now()
}

/// [`size`] where no window is at hand (the size does not depend on it).
pub fn size_now() -> Pixels {
    crate::fonts::area(FontArea::Log).px()
}

/// [`family`] where no context is at hand.
pub fn family_now() -> SharedString {
    crate::fonts::area(FontArea::Log).family
}

/// The column headers' size: one pixel under the cells' (at 100 %), small labels over the rows.
pub fn header_size() -> Pixels {
    let log = crate::fonts::area(FontArea::Log);
    crate::zoom::zpx((log.size - 1.0).max(9.0))
}

/// Both horizontal paddings of a cell, plus the air, in screen pixels.
pub fn padding(window: &Window) -> f32 {
    window.rem_size().as_f32() * CELL_PAD_REMS * 2.0 + AIR
}

/// The shaped width of `text` as a cell draws it, in screen pixels.
pub fn text_width(window: &Window, cx: &App, text: &str) -> f32 {
    shaped_in(window, family(cx), text, size(window), weight())
}

/// The shaped width of `text` in the Log font's family and weight at an explicit `size`.
pub fn cell_shaped(window: &Window, cx: &App, text: &str, size: Pixels) -> f32 {
    shaped_in(window, family(cx), text, size, weight())
}

/// The shaped width of `text` in the window's UI family at an explicit `size` (for the texts with their
/// own size and weight outside the cells).
pub fn shaped(window: &Window, cx: &App, text: &str, size: Pixels, bold: bool) -> f32 {
    let weight = if bold {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    };
    shaped_in(window, cx.theme().font_family.clone(), text, size, weight)
}

fn shaped_in(
    window: &Window,
    family: SharedString,
    text: &str,
    size: Pixels,
    weight: FontWeight,
) -> f32 {
    let font = Font {
        family,
        weight,
        fallbacks: crate::cjk_font::fallbacks(),
        ..Font::default()
    };
    let run = TextRun {
        len: text.len(),
        font,
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.to_string().into(), size, &[run], None)
        .width
        .as_f32()
}
