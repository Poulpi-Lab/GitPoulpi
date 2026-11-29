//! The identicon in the terminal. The pattern, the colour and the pixel
//! picture are `gitpoulpi_app::avatar::identicon` (so the desktop draws the
//! same one); here the pixels become a [`Bitmap`], the colour a terminal
//! colour, and the grid is resampled into quadrant block characters for a
//! terminal that cannot draw images.

use gitpoulpi_app::avatar::identicon::{grid, rgb, GRID};
use ratatui::style::Color;

use crate::terminal_image::Bitmap;

/// The identicon as a `side`x`side` picture.
pub(crate) fn bitmap(email: &str, side: u32) -> Bitmap {
    let image = gitpoulpi_app::avatar::identicon::rgba(email, side);
    Bitmap {
        width: image.width,
        height: image.height,
        data: image.data,
    }
}

/// The foreground color, as a terminal color (the block rendering).
pub(crate) fn color(email: &str) -> Color {
    let (r, g, b) = rgb(email);
    Color::Rgb(r, g, b)
}

/// The quadrant character for `(top-left, top-right, bottom-left,
/// bottom-right)`.
fn quadrant(tl: bool, tr: bool, bl: bool, br: bool) -> char {
    const TABLE: [char; 16] = [
        ' ', '\u{2598}', '\u{259D}', '\u{2580}', '\u{2596}', '\u{258C}', '\u{259E}', '\u{259B}',
        '\u{2597}', '\u{259A}', '\u{2590}', '\u{259C}', '\u{2584}', '\u{2599}', '\u{259F}',
        '\u{2588}',
    ];
    TABLE[usize::from(tl) | usize::from(tr) << 1 | usize::from(bl) << 2 | usize::from(br) << 3]
}

/// The identicon in `cols` terminal cells on one row, each a quadrant
/// character (2x2 sub-cells): the 5x5 grid resampled to `2*cols` by 2,
/// a sub-cell being lit when at least half of it is. `cols` 1 is the
/// Log's one-cell glyph, 2 its picture slot.
pub(crate) fn blocks(email: &str, cols: usize) -> String {
    let cells = grid(email);
    let sub_cols = cols * 2;
    // Whether the sub-cell (`sx` of `sub_cols`, `sy` of 2) is lit: the
    // share of grid cells it overlaps that are filled, by area.
    let lit = |sx: usize, sy: usize| -> bool {
        let (x0, x1) = (sx * GRID, (sx + 1) * GRID); // in 1/sub_cols units
        let (y0, y1) = (sy * GRID, (sy + 1) * GRID); // in 1/2 units
        let (mut filled, mut total) = (0usize, 0usize);
        for (row, cells_row) in cells.iter().enumerate() {
            let oy = overlap(y0, y1, row * 2, (row + 1) * 2);
            if oy == 0 {
                continue;
            }
            for (col, on) in cells_row.iter().enumerate() {
                let ox = overlap(x0, x1, col * sub_cols, (col + 1) * sub_cols);
                let area = ox * oy;
                total += area;
                if *on {
                    filled += area;
                }
            }
        }
        total > 0 && filled * 2 >= total
    };
    (0..cols)
        .map(|c| {
            quadrant(
                lit(c * 2, 0),
                lit(c * 2 + 1, 0),
                lit(c * 2, 1),
                lit(c * 2 + 1, 1),
            )
        })
        .collect()
}

fn overlap(a0: usize, a1: usize, b0: usize, b1: usize) -> usize {
    a1.min(b1).saturating_sub(a0.max(b0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emails() -> Vec<String> {
        (0..500).map(|i| format!("user{i}@example.com")).collect()
    }

    #[test]
    fn the_bitmap_is_the_shared_picture() {
        let b = bitmap("someone@example.com", 40);
        let shared = gitpoulpi_app::avatar::identicon::rgba("someone@example.com", 40);
        assert_eq!((b.width, b.height), (40, 40));
        assert_eq!(b.data, shared.data);
    }

    #[test]
    fn the_block_rendering_has_the_asked_width_and_is_deterministic() {
        for cols in [1, 2, 4] {
            for email in emails().iter().take(50) {
                let text = blocks(email, cols);
                assert_eq!(text.chars().count(), cols, "{email}");
                assert_eq!(text, blocks(email, cols));
            }
        }
        assert!(emails().iter().take(50).any(|e| blocks(e, 1) != " "));
    }

    #[test]
    fn the_quadrant_table_matches_the_unicode_names() {
        assert_eq!(quadrant(true, true, true, true), '\u{2588}');
        assert_eq!(quadrant(false, false, false, false), ' ');
        assert_eq!(quadrant(true, false, false, false), '\u{2598}');
        assert_eq!(quadrant(false, false, true, true), '\u{2584}');
        assert_eq!(quadrant(true, false, false, true), '\u{259A}');
    }
}
