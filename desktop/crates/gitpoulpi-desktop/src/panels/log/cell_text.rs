//! The one description of the text a Log row's plain cells (Author, Date, SHA) are drawn with, shared by
//! the renderer and by the column fit so the two cannot drift apart: the UI family at one rem (the
//! window's rem size, which carries the zoom), inside the cell's `px_2` padding.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Font, FontWeight, Hsla, Pixels, SharedString, TextRun, Window};

/// The cell text's size in rems (what the cell inherited before it was explicit).
pub const CELL_REMS: f32 = 1.0;
/// The cell's horizontal padding in rems, per side (`px_2`).
pub const CELL_PAD_REMS: f32 = 0.5;
/// Air left past the text so an ellipsis never shows for a width that was measured exactly.
pub const AIR: f32 = 4.0;

/// The family the cells are drawn in.
pub fn family(cx: &App) -> SharedString {
    cx.theme().font_family.clone()
}

/// The cell text's size in screen pixels.
pub fn size(window: &Window) -> Pixels {
    window.rem_size() * CELL_REMS
}

/// Both horizontal paddings of a cell, plus the air, in screen pixels.
pub fn padding(window: &Window) -> f32 {
    window.rem_size().as_f32() * CELL_PAD_REMS * 2.0 + AIR
}

/// The shaped width of `text` as a cell draws it, in screen pixels.
pub fn text_width(window: &Window, cx: &App, text: &str) -> f32 {
    shaped(window, cx, text, size(window), false)
}

/// The shaped width of `text` in the UI family at an explicit `size` (for the cells with their own size).
pub fn shaped(window: &Window, cx: &App, text: &str, size: Pixels, bold: bool) -> f32 {
    let mut font = Font {
        family: family(cx),
        ..Font::default()
    };
    if bold {
        font.weight = FontWeight::BOLD;
    }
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
