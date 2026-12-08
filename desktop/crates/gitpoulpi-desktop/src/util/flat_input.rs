//! A single-line input drawn flat inside a box of our own height (the Settings fields, 22 px).
//!
//! The component sizes itself to its own 32 px row with vertical padding, so inside a shorter box its text
//! sits low. The helper pins the input to the box's height with no vertical padding, which centres the text.

use gpui_kit::component::input::Input;
use gpui_kit::Styled as _;

use crate::zoom::zpx;

/// Height of the boxes the Settings fields live in, in logical pixels (zoomed by [`zpx`]).
pub const BOX_H: f32 = 22.0;

/// `input` without its own frame, as tall as its box and with its text centred.
pub fn flat(input: Input) -> Input {
    input.appearance(false).bordered(false).h(zpx(BOX_H)).py_0()
}
