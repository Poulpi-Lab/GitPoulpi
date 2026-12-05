//! Which layout the merge editor takes for its size: A | B side by side,
//! one side at a time, or a notice when it is too small for either.
//! `merge.side_by_side_min_width` sets the width from which A | B are side
//! by side (`0`: always).

/// Below this many columns the merge editor shows a notice and nothing else.
pub const MIN_COLS: u16 = 40;
/// Below this many rows likewise.
pub const MIN_ROWS: u16 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A / B (and Base) side by side over the Output.
    Wide,
    /// One side at a time behind a tab strip, over the Output.
    Narrow,
    /// Too small for either: a notice.
    TooSmall,
}

/// The layout of a `cols` x `rows` merge editor with `side_by_side_min`
/// (`merge.side_by_side_min_width`, clamped).
pub fn choose(cols: u16, rows: u16, side_by_side_min: u16) -> Mode {
    if cols < MIN_COLS || rows < MIN_ROWS {
        Mode::TooSmall
    } else if cols >= side_by_side_min {
        Mode::Wide
    } else {
        Mode::Narrow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_sets_the_side_by_side_width_and_zero_means_always() {
        assert_eq!(choose(39, 30, 100), Mode::TooSmall);
        assert_eq!(choose(120, 13, 100), Mode::TooSmall);
        assert_eq!(choose(99, 30, 100), Mode::Narrow);
        assert_eq!(choose(100, 30, 100), Mode::Wide);
        assert_eq!(choose(40, 14, 0), Mode::Wide);
    }
}
