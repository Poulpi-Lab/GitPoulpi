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
}
