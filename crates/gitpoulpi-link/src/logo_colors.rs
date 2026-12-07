//! The logo's colorways, from `crates/gitpoulpi-logo-build/colourways.json` --
//! the one table the About window, `scripts/gen-logo.py` (README images) and
//! `build-custom` read. `build.rs` copies it to `OUT_DIR` keeping only the
//! colorways a custom build selected (`GITPOULPI_LOGO_COLORS`) and setting
//! its default (`GITPOULPI_LOGO_DEFAULT`); a stored `ui.logo_color` that was
//! not compiled in falls back to that default. Palettes and names only: every
//! frontend draws the sprite itself (the terminal's `logo_colors::bitmap`).

use std::sync::OnceLock;

use serde::Deserialize;

const TABLE: &str = include_str!(concat!(env!("OUT_DIR"), "/colourways.json"));

#[derive(Debug, Deserialize)]
struct Table {
    default: String,
    grid: Vec<String>,
    ways: Vec<Way>,
}

/// One colorway: the octopus' palette, as `#rrggbb` strings.
#[derive(Debug, Clone, Deserialize)]
pub struct Way {
    pub slug: String,
    pub body: String,
    pub light: String,
    pub ink: String,
    pub cheek: String,
    pub tips: [String; 4],
}

/// The sprite's 16 x 16 character grid (`O`/`K` ink, `P` body, `L` light, `W`
/// white, `C` cheek, `T`/`R`/`S`/`B` tentacle tips; anything else is empty).
pub fn grid() -> &'static [String] {
    &table().grid
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(TABLE).expect("colourways.json parses"))
}

/// Every colorway built in, in the table's order.
pub fn ways() -> &'static [Way] {
    &table().ways
}

/// The build's default colorway slug.
pub fn default_slug() -> &'static str {
    &table().default
}

/// The index of `slug`, else of the default.
pub fn index_of(slug: &str) -> usize {
    index_in(table(), slug)
}

fn index_in(t: &Table, slug: &str) -> usize {
    let find = |s: &str| t.ways.iter().position(|w| w.slug == s);
    find(slug).or_else(|| find(&t.default)).unwrap_or(0)
}

/// The translated name of a colorway.
pub fn name(slug: &str) -> &'static str {
    use gitpoulpi_i18n::msg::logo_colors as m;
    match slug {
        "violet" => m::VIOLET.get(),
        "orange" => m::ORANGE.get(),
        "teal" => m::TEAL.get(),
        "ocean" => m::OCEAN.get(),
        "magenta" => m::MAGENTA.get(),
        "candy" => m::CANDY.get(),
        "coral" => m::CORAL.get(),
        "green" => m::GREEN.get(),
        "cyan" => m::CYAN.get(),
        "indigo" => m::INDIGO.get(),
        "lavender" => m::LAVENDER.get(),
        "sun" => m::SUN.get(),
        "mint" => m::MINT.get(),
        "slate" => m::SLATE.get(),
        "snow" => m::SNOW.get(),
        "ivory" => m::IVORY.get(),
        "pearl" => m::PEARL.get(),
        "porcelain" => m::PORCELAIN.get(),
        "charcoal" => m::CHARCOAL.get(),
        "midnight" => m::MIDNIGHT.get(),
        _ => m::LAVENDER.get(),
    }
}

pub fn hex(c: &str) -> (u8, u8, u8) {
    let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// How long one spin of the About window's logo takes, in milliseconds.
pub const SPIN_MS: u64 = 800;
/// Tentacle waves during one spin.
pub const WAVES: f32 = 2.0;
/// The middle of the pair of eyes, as fractions of the sprite's width and height.
pub const EYES: (f32, f32) = (8.0 / 16.0, 6.0 / 16.0);

/// What a frame of the spin shows at `elapsed_ms` of a spin from colorway `from` to `to`: the colorway,
/// the horizontal scale, whether the sprite is mirrored and the tentacles' sway (0 at rest).
pub fn spin_frame(elapsed_ms: u64, from: usize, to: usize) -> (usize, f32, bool, f32) {
    let t = (elapsed_ms as f32 / SPIN_MS as f32).clamp(0.0, 1.0);
    let scale = (std::f32::consts::PI * t).cos().abs();
    let wiggle = (t * WAVES).fract().max(f32::EPSILON);
    if t < 0.5 {
        (from, scale, false, wiggle)
    } else {
        (to, scale, true, wiggle)
    }
}

/// First sprite row of the tentacle tips, which wiggle during the spin.
const LEGS_FROM: usize = 12;

/// How far (-1, 0 or +1 sprite columns) the tentacle under column `col` of sprite row `row` sways at
/// `wiggle` (in turns; 0 = at rest).
fn leg_shift(row: usize, col: usize, wiggle: f32) -> isize {
    if row < LEGS_FROM || wiggle == 0.0 {
        return 0;
    }
    let leg = (col / 4) as f32;
    let phase = std::f32::consts::TAU * wiggle
        + leg * std::f32::consts::FRAC_PI_2
        + (row - LEGS_FROM) as f32 * 0.9;
    phase.sin().round() as isize
}

/// The sprite grid with its pupils moved to `look` (a step of -1, 0 or +1 on each axis; (0, 0) is the
/// sprite's own, bottom-right pupil).
fn grid_looking(look: (i8, i8)) -> Vec<Vec<char>> {
    let mut rows: Vec<Vec<char>> = grid().iter().map(|r| r.chars().collect()).collect();
    if look == (0, 0) {
        return rows;
    }
    let at = |rows: &[Vec<char>], r: usize, c: usize| rows.get(r).and_then(|l| l.get(c)).copied();
    let pupils: Vec<(usize, usize)> = (1..rows.len())
        .flat_map(|r| (1..rows[r].len()).map(move |c| (r, c)))
        .filter(|&(r, c)| {
            at(&rows, r, c) == Some('K')
                && at(&rows, r - 1, c - 1) == Some('W')
                && at(&rows, r - 1, c) == Some('W')
                && at(&rows, r, c - 1) == Some('W')
        })
        .collect();
    for (r, c) in pupils {
        for (dr, dc) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            rows[r - 1 + dr][c - 1 + dc] = 'W';
        }
        let dc = usize::from(look.0 >= 0);
        let dr = usize::from(look.1 >= 0);
        rows[r - 1 + dr][c - 1 + dc] = 'K';
    }
    rows
}

/// One frame of the logo as `size` x `size` RGBA pixels: the sprite in `way`, squashed horizontally to
/// `scale` (1.0 = full width) about its center and optionally mirrored, its tentacle tips swayed by
/// `wiggle`, the pupils looking towards `look`. Transparent where the sprite is empty. The terminal UI
/// draws the same frame as half-blocks or through the pixel protocol.
pub fn sprite_rgba(
    way: &Way,
    size: u32,
    scale: f32,
    mirrored: bool,
    wiggle: f32,
    look: (i8, i8),
) -> Vec<u8> {
    let pal = |ch: char| -> Option<(u8, u8, u8)> {
        Some(match ch {
            'O' | 'K' => hex(&way.ink),
            'P' => hex(&way.body),
            'L' => hex(&way.light),
            'W' => (255, 255, 255),
            'C' => hex(&way.cheek),
            'T' => hex(&way.tips[0]),
            'R' => hex(&way.tips[1]),
            'S' => hex(&way.tips[2]),
            'B' => hex(&way.tips[3]),
            _ => return None,
        })
    };
    let rows = grid_looking(look);
    let mut out = vec![0u8; (size * size * 4) as usize];
    let half = size as f32 / 2.0;
    let scale = scale.max(0.0);
    if scale <= 0.0 {
        return out;
    }
    for y in 0..size {
        let sprite_row = (y as usize * 16 / size as usize).min(rows.len() - 1);
        let row = &rows[sprite_row];
        for x in 0..size {
            let u = (x as f32 + 0.5 - half) / (half * scale);
            if u.abs() > 1.0 {
                continue;
            }
            let mut col = (((u + 1.0) / 2.0) * 16.0) as usize;
            col = col.min(15);
            if mirrored {
                col = 15 - col;
            }
            let src = col as isize - leg_shift(sprite_row, col, wiggle);
            if !(0..16).contains(&src) {
                continue;
            }
            if let Some((r, g, b)) = row.get(src as usize).copied().and_then(pal) {
                let at = ((y * size + x) * 4) as usize;
                out[at..at + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    out
}

/// Where a pointer at `pointer` (window pixels) makes the octopus look, seen from its eyes in a logo
/// drawn at `(x, y, w, h)`: left of the eyes' column it looks left, right of it right, above their row
/// up, below it down, straight ahead within `slack` pixels of them. `(0, 0)` for a logo with no size.
pub fn look_toward(pointer: (f32, f32), logo: (f32, f32, f32, f32), slack: f32) -> (i8, i8) {
    let (x, y, w, h) = logo;
    if w <= 0.0 || h <= 0.0 {
        return (0, 0);
    }
    let (ex, ey) = (x + w * EYES.0, y + h * EYES.1);
    let step = |d: f32| {
        if d.abs() <= slack {
            0
        } else {
            d.signum() as i8
        }
    };
    (step(pointer.0 - ex), step(pointer.1 - ey))
}

/// A colour in OKLab (perceptual lightness and the two colour axes).
fn oklab((r, g, b): (u8, u8, u8)) -> [f32; 3] {
    let lin = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Whether a tentacle tip of colour `tip` stands out on an octopus of colour `body` outlined in `ink`: a
/// vivid colour (OKLCH chroma of at least 0.10: no grey, no washed-out pastel), clearly apart from the body
/// it sits on and from the outline around it (OKLab distance of at least 0.115 and 0.15).
pub fn tip_stands_out(tip: (u8, u8, u8), body: (u8, u8, u8), ink: (u8, u8, u8)) -> bool {
    let [_, a, b] = oklab(tip);
    let dist = |o: (u8, u8, u8)| {
        let (p, q) = (oklab(tip), oklab(o));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    };
    a.hypot(b) >= 0.10 && dist(body) >= 0.115 && dist(ink) >= 0.15
}

/// The build-time selection logic (`gitpoulpi-logo-build`, shared with
/// `build.rs` and `xtask`), also exercised here.
#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_logo_build::logo_build;

    /// Under a custom build's environment the About default is the chosen
    /// one, and the table holds exactly the chosen colorways.
    #[test]
    fn the_build_environment_decides_the_compiled_table() {
        if let Some(d) = option_env!("GITPOULPI_LOGO_DEFAULT").filter(|d| !d.is_empty()) {
            assert_eq!(default_slug(), d);
        } else {
            assert_eq!(default_slug(), "lavender");
        }
        if let Some(list) = option_env!("GITPOULPI_LOGO_COLORS").filter(|l| *l != "all") {
            let have: Vec<&str> = ways().iter().map(|w| w.slug.as_str()).collect();
            let mut want: Vec<&str> = list.split(',').collect();
            want.sort_by_key(|w| have.iter().position(|h| h == w));
            assert_eq!(have, want);
        }
    }

    #[test]
    fn a_stale_slug_falls_back_to_the_compiled_default() {
        // Only violet and teal compiled, teal the default: a stored "sun"
        // (not compiled) or "lavender" resolves to teal.
        let full: serde_json::Value = serde_json::from_str(logo_build::TABLE_JSON).unwrap();
        let all = logo_build::slugs(&full);
        let sel = logo_build::parse_colors("violet,teal", &all).unwrap();
        let t: Table =
            serde_json::from_value(logo_build::filter_table(&full, &sel, "teal")).unwrap();
        assert_eq!(t.ways.len(), 2);
        assert_eq!(t.ways[index_in(&t, "sun")].slug, "teal");
        assert_eq!(t.ways[index_in(&t, "")].slug, "teal");
        assert_eq!(t.ways[index_in(&t, "violet")].slug, "violet");
    }

    #[test]
    fn the_retired_obsidian_slug_resolves_to_the_default() {
        assert!(ways().iter().all(|w| w.slug != "obsidian"));
        assert_eq!(index_of("obsidian"), index_of(default_slug()));
    }

    #[test]
    fn the_table_has_twenty_ways_and_a_default_that_exists() {
        if option_env!("GITPOULPI_LOGO_COLORS").is_none() {
            assert_eq!(ways().len(), 20);
        }
        assert_eq!(ways()[index_of(default_slug())].slug, default_slug());
        assert_eq!(index_of("no-such"), index_of(default_slug()));
        for w in ways() {
            assert!(!name(&w.slug).is_empty(), "{}", w.slug);
        }
    }

    #[test]
    fn every_colourways_tips_stand_out_from_its_body_and_outline() {
        let full: serde_json::Value = serde_json::from_str(logo_build::TABLE_JSON).unwrap();
        let all: Table = serde_json::from_value(full).unwrap();
        let dull: Vec<String> = all
            .ways
            .iter()
            .flat_map(|w| {
                w.tips
                    .iter()
                    .filter(|t| !tip_stands_out(hex(t), hex(&w.body), hex(&w.ink)))
                    .map(move |t| format!("{} {t}", w.slug))
            })
            .collect();
        assert!(dull.is_empty(), "tips that do not stand out: {dull:?}");
    }

    #[test]
    fn a_grey_a_pastel_or_a_body_coloured_tip_does_not_stand_out() {
        let (body, ink) = ((0xA7, 0x8B, 0xFA), (0x2E, 0x10, 0x65));
        assert!(tip_stands_out((0x14, 0xB8, 0xA6), body, ink));
        assert!(!tip_stands_out((0x94, 0xA3, 0xB8), body, ink), "grey");
        assert!(!tip_stands_out((0x8D, 0xB4, 0xE2), body, ink), "pastel");
        assert!(!tip_stands_out(body, body, ink), "the body itself");
    }

    /// The pixel at `(x, y)` of a 128-pixel frame, as RGBA.
    fn px(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
        let at = (y * 128 + x) * 4;
        [frame[at], frame[at + 1], frame[at + 2], frame[at + 3]]
    }

    #[test]
    fn a_squashed_frame_is_narrower_and_a_mirrored_one_swaps_the_tips() {
        let w = &ways()[index_of("lavender")];
        let full = sprite_rgba(w, 128, 1.0, false, 0.0, (0, 0));
        let thin = sprite_rgba(w, 128, 0.25, false, 0.0, (0, 0));
        let count = |f: &[u8]| (0..128).filter(|x| px(f, *x, 64)[3] > 0).count();
        assert!(count(&thin) < count(&full) / 2);
        assert_eq!(
            px(&sprite_rgba(w, 128, 0.0, false, 0.0, (0, 0)), 64, 64)[3],
            0
        );
        // The bottom row has four tips, left teal and right blue; mirrored it is the reverse.
        assert_eq!(px(&full, 8 + 4, 116), [0x14, 0xB8, 0xA6, 255]);
        let flipped = sprite_rgba(w, 128, 1.0, true, 0.0, (0, 0));
        assert_eq!(px(&flipped, 128 - 8 - 4, 116), [0x14, 0xB8, 0xA6, 255]);
    }

    /// The dark pixel of each eye, as sprite (column, row) pairs.
    fn pupils(look: (i8, i8)) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (r, row) in grid_looking(look).iter().enumerate() {
            for (c, ch) in row.iter().enumerate() {
                if *ch == 'K' {
                    out.push((c, r));
                }
            }
        }
        out
    }

    #[test]
    fn the_pupils_move_inside_their_eyes() {
        assert_eq!(pupils((0, 0)), vec![(5, 6), (11, 6)]);
        assert_eq!(pupils((-1, -1)), vec![(4, 5), (10, 5)]);
        assert_eq!(pupils((1, -1)), vec![(5, 5), (11, 5)]);
        assert_eq!(pupils((-1, 1)), vec![(4, 6), (10, 6)]);
        // The eye stays white around the pupil.
        assert_eq!(grid_looking((-1, -1))[6][5], 'W');
        // And the picture follows: the pixel the pupil left is white now.
        let w = &ways()[0];
        let rest = sprite_rgba(w, 128, 1.0, false, 0.0, (0, 0));
        let up = sprite_rgba(w, 128, 1.0, false, 0.0, (-1, -1));
        assert_ne!(
            px(&rest, 5 * 8 + 4, 6 * 8 + 4),
            px(&up, 5 * 8 + 4, 6 * 8 + 4)
        );
    }

    #[test]
    fn the_tentacles_sway_while_the_head_stays_put() {
        let w = &ways()[0];
        let rest = sprite_rgba(w, 128, 1.0, false, 0.0, (0, 0));
        let mut legs_moved = false;
        for wiggle in [0.1, 0.25, 0.4, 0.6, 0.75, 0.9] {
            let moved = sprite_rgba(w, 128, 1.0, false, wiggle, (0, 0));
            for y in 0..128 {
                for x in 0..128 {
                    let differs = px(&rest, x, y) != px(&moved, x, y);
                    if y * 16 / 128 < LEGS_FROM {
                        assert!(!differs, "the head moved at {x},{y} (wiggle {wiggle})");
                    } else if differs {
                        legs_moved = true;
                    }
                }
            }
        }
        assert!(legs_moved, "the tentacles never moved");
    }

    #[test]
    fn a_spin_shows_the_old_way_then_the_new_one_mirrored() {
        assert_eq!(spin_frame(0, 1, 2), (1, 1.0, false, f32::EPSILON));
        let (way, scale, mirrored, _) = spin_frame(SPIN_MS * 3 / 4, 1, 2);
        assert!(way == 2 && mirrored && scale < 1.0);
        assert_eq!(spin_frame(SPIN_MS * 2, 1, 2).0, 2);
    }

    #[test]
    fn the_eyes_look_toward_the_pointer_beyond_the_slack() {
        let logo = (0.0, 0.0, 32.0, 16.0);
        // The eyes sit at (16, 6).
        assert_eq!(look_toward((16.0, 6.0), logo, 1.0), (0, 0));
        assert_eq!(look_toward((0.0, 0.0), logo, 1.0), (-1, -1));
        assert_eq!(look_toward((40.0, 30.0), logo, 1.0), (1, 1));
        assert_eq!(look_toward((1.0, 1.0), (0.0, 0.0, 0.0, 0.0), 1.0), (0, 0));
    }
}
