//! The logo sprite as the terminal's bitmaps. The colorways and the sprite's
//! pixels (the table, the build's default, the names, the spin's frames) are
//! `gitpoulpi_link::logo_colors`, shared by every frontend; this module wraps
//! them in `Bitmap`s.

use gitpoulpi_link::logo_colors::sprite_rgba;
pub(crate) use gitpoulpi_link::logo_colors::{default_slug, index_of, name, ways, Way};

use crate::terminal_image::Bitmap;

/// Side of the bitmap [`bitmap`] draws, in pixels (the sprite is 16 wide).
const SIZE: u32 = 128;

/// Where the octopus looks: a step (-1, 0 or +1) on each axis, (0, 0) straight
/// ahead (see `gitpoulpi_link::logo_colors::sprite_rgba`).
pub(crate) type Look = (i8, i8);

/// The sprite in `way`, squashed horizontally to `scale` (1.0 = full width)
/// about its center and optionally mirrored, its tentacle tips swayed by
/// `wiggle`, the pupils looking towards `look`: one frame of the spin, drawn
/// by the shared `sprite_rgba`. Transparent where the sprite is empty.
pub(crate) fn bitmap(way: &Way, scale: f32, mirrored: bool, wiggle: f32, look: Look) -> Bitmap {
    Bitmap {
        width: SIZE,
        height: SIZE,
        data: sprite_rgba(way, SIZE, scale, mirrored, wiggle, look),
    }
}

/// The 16x16 sprite in `way` at rest, each sprite pixel drawn `px / 16`
/// device pixels wide (`px` a multiple of 16, at least 16). Transparent where
/// the sprite is empty. Small on purpose: the title bar's icon and launcher
/// files want it at its own size, not the About window's 128.
pub(crate) fn sprite_bitmap(way: &Way, px: u32) -> Bitmap {
    let px = (px.max(16) / 16) * 16;
    let big = bitmap(way, 1.0, false, 0.0, (0, 0));
    let mut out = Bitmap::transparent(px, px);
    for y in 0..px {
        for x in 0..px {
            if let Some((r, g, b, a)) = big.rgba(x * SIZE / px, y * SIZE / px) {
                if a > 0 {
                    out.set_pixel(x, y, (r, g, b));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colour of sprite cell `(col, row)` in the drawn 128-pixel frame.
    fn cell(b: &Bitmap, col: u32, row: u32) -> (u8, u8, u8) {
        let (r, g, bl, a) = b.rgba(col * 8 + 4, row * 8 + 4).unwrap();
        assert_eq!(a, 255, "cell {col},{row} is drawn");
        (r, g, bl)
    }

    #[test]
    fn the_drawn_tentacle_tips_stand_out_in_every_colourway() {
        use gitpoulpi_link::logo_colors::tip_stands_out;
        for way in ways() {
            let b = bitmap(way, 1.0, false, 0.0, (0, 0));
            // Sprite row 14 is `OTO.ORO..OSO.OBO`: the body above each tip, the outline beside it.
            let (body, ink) = (cell(&b, 1, 13), cell(&b, 0, 14));
            for col in [1, 5, 10, 14] {
                let tip = cell(&b, col, 14);
                assert!(
                    tip_stands_out(tip, body, ink),
                    "{}: the tip at column {col} ({tip:?}) is lost on {body:?} / {ink:?}",
                    way.slug
                );
            }
        }
    }
}
