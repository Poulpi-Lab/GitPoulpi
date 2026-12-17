//! A single-line input drawn flat inside a box of our own height (the Settings fields, 22 px).
//!
//! The component sizes its frame to its own 32 px row (`input_h`) and centres its line in that frame, so
//! inside a shorter box the text sat 5 px low (the descender of "C:\Projets" poked out of the box). The
//! frame has to be as tall as the box. Trap: `Input::h` is an inherent method that only sizes a
//! *multi-line* input and shadows `Styled::h`, so `input.h(..)` changed nothing on a single line; the
//! height goes through the style ([`Styled::h`]) instead.

use gpui_kit::component::input::Input;
use gpui_kit::Styled;

use crate::zoom::zpx;

/// Height of the boxes the Settings fields live in, in logical pixels (zoomed by [`zpx`]).
pub const BOX_H: f32 = 22.0;

/// `input` without its own frame, as tall as its box and with its text centred.
pub fn flat(input: Input) -> Input {
    Styled::h(input.appearance(false).bordered(false), zpx(BOX_H)).py_0()
}
