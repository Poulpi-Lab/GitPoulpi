//! The geometry of a Settings row, the terminal UI's (`preferences/field_layout.rs`) in proportion to the
//! font: the label in a fixed column, the control in a second column right after it, the help, the
//! warning and the "not wired" note under the control in that same column, wrapped to a fixed width.
//!
//! The terminal counts cells; here one cell is [`CELL`] logical pixels (about one character of the text
//! size), so every width below keeps the terminal's proportions. The value column is one per page,
//! from the widest label, so every control starts at the same x.

use crate::zoom::zpx;
use gpui_kit::Pixels;

/// One terminal cell in logical pixels (one character of the row text).
pub const CELL: f32 = 7.5;
/// Help and warning lines wrap at this width in cells (the value column included).
pub const HELP_CAP: usize = 100;
/// The narrowest room a control needs beside the label column.
pub const MIN_CONTROL: usize = 24;
/// The width of a number box.
pub const NUMBER_BAND: usize = 10;
/// The width of the number boxes of the AI limits (`ai.limits.*`): their values reach 50000000 (eight
/// digits), which shows whole with room to spare beside the input's own padding.
pub const LIMIT_NUMBER_BAND: usize = 14;

/// The width of the number box of the row that writes `key`: [`LIMIT_NUMBER_BAND`] for every AI limit
/// (one width for the whole block), [`NUMBER_BAND`] elsewhere.
pub fn number_band(key: &str) -> usize {
    if key.starts_with("ai.limits.") {
        LIMIT_NUMBER_BAND
    } else {
        NUMBER_BAND
    }
}

/// The narrowest a pick-only choice band gets.
pub const MIN_CHOICE_BAND: usize = 20;
/// A choice band's chrome: one blank each side, the arrow and its blank.
pub const CHOICE_CHROME: usize = 4;
/// The width of the number box of a quantity.
pub const QUANTITY_NUMBER: usize = 7;
/// The sidebar's width in cells (the terminal's 28).
pub const SIDEBAR_CELLS: usize = 28;

/// The value column (in cells) and whether the page stacks: label above, control below. The column is the
/// widest label plus 3, held to 18..=34 and to 45% of the body; the page stacks when the column its labels
/// want leaves the control under 24 cells.
pub fn layout_for(max_label: usize, width: usize) -> (usize, bool) {
    let wanted = (max_label + 3).clamp(18, 34);
    let cap = 34.min(width * 45 / 100).max(18);
    (wanted.min(cap), wanted + MIN_CONTROL > width)
}

/// The band of a pick-only choice in cells: its widest option or current value plus the chrome, at least
/// [`MIN_CHOICE_BAND`].
pub fn pick_only_cells(labels: &[String], current: &str) -> usize {
    let widest = labels
        .iter()
        .map(|l| width_of(l))
        .chain([width_of(current)])
        .max()
        .unwrap_or(0);
    (widest + CHOICE_CHROME).max(MIN_CHOICE_BAND)
}

/// The width of a text in cells (wide glyphs count two).
pub fn width_of(text: &str) -> usize {
    text.chars()
        .map(|c| {
            if (c as u32) >= 0x1100 && is_wide(c) {
                2
            } else {
                1
            }
        })
        .sum()
}

fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF)
}

/// The room, in cells, a body of `px` logical pixels holds.
pub fn cells_in(px: f32) -> usize {
    (px / zpx(CELL).as_f32()).max(1.0) as usize
}

/// `cells` as pixels at the current zoom.
pub fn cells(n: usize) -> Pixels {
    zpx(CELL * n as f32)
}

/// What a page's rows are laid out with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geo {
    /// The value column in cells.
    pub value_col: usize,
    /// Label above control (a narrow body).
    pub stacked: bool,
    /// The body's width in cells.
    pub width: usize,
}

impl Geo {
    /// The geometry of a page whose widest label is `max_label` cells in a body `width` cells wide.
    pub fn new(max_label: usize, width: usize) -> Self {
        let (value_col, stacked) = layout_for(max_label, width);
        Self {
            value_col,
            stacked,
            width,
        }
    }

    /// The column the control starts at (two when stacked, as the terminal indents it).
    pub fn control_col(&self) -> usize {
        if self.stacked {
            2
        } else {
            self.value_col
        }
    }

    /// The room the control has, in cells.
    pub fn room(&self) -> usize {
        self.width.saturating_sub(self.control_col()).max(1)
    }

    /// The width help and warnings wrap at, in cells.
    pub fn help_width(&self) -> usize {
        self.width
            .min(HELP_CAP)
            .saturating_sub(self.control_col())
            .max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_column_follows_the_widest_label_and_the_body() {
        assert_eq!(layout_for(5, 120), (18, false));
        assert_eq!(layout_for(21, 120), (24, false));
        assert_eq!(layout_for(60, 200), (34, false));
        // A narrow body stacks.
        assert!(layout_for(21, 40).1);
        // The column never takes more than 45% of the body.
        assert_eq!(layout_for(30, 50).0, 22);
    }

    #[test]
    fn a_pick_only_band_fits_its_widest_option() {
        let labels = vec!["graph".to_string(), "author".to_string()];
        assert_eq!(pick_only_cells(&labels, "graph"), 20);
        let long = vec!["x".repeat(30)];
        assert_eq!(pick_only_cells(&long, "x"), 34);
    }
}
