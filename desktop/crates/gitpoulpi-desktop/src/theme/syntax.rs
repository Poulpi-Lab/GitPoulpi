//! Syntax colours: which syntect theme the applied GitPoulpi theme names (the same one the terminal UI's
//! editor uses: `ThemeSpec::syntax`), published for `gitpoulpi_app::highlight` as a [`ThemeSource`], and
//! the rule that keeps a syntax colour readable on the background it is drawn on.

use std::collections::BTreeSet;
use std::sync::Mutex;

use gitpoulpi_app::diff::SyntaxStyle;
use gitpoulpi_app::highlight::ThemeRef;
use gpui_kit::{rgb, Hsla};

/// The name of the syntect theme in use and how many times it changed (a highlighter drops its cached
/// runs when the generation moves).
static CURRENT: Mutex<(&'static str, u64)> = Mutex::new(("base16-ocean.dark", 0));
/// Names seen so far: `ThemeRef` carries a `&'static str`, so each distinct name is leaked once.
static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

/// Makes `name` the syntect theme of the application.
pub fn set(name: &str) {
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let interned = match names.get(name) {
        Some(n) => *n,
        None => {
            let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
            names.insert(leaked);
            leaked
        }
    };
    let mut cur = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    if cur.0 != interned {
        *cur = (interned, cur.1 + 1);
    }
}

/// The [`ThemeSource`](gitpoulpi_app::highlight::ThemeSource) every desktop highlighter is built with.
pub fn theme_source() -> ThemeRef {
    let cur = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    ThemeRef {
        name: cur.0,
        generation: cur.1,
    }
}

fn channel(c: f32) -> f32 {
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance.
fn luminance(c: Hsla) -> f32 {
    let r: gpui_kit::Rgba = c.into();
    0.2126 * channel(r.r) + 0.7152 * channel(r.g) + 0.0722 * channel(r.b)
}

/// The WCAG contrast ratio of two colours (1 to 21).
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// The least contrast a syntax colour keeps against its background.
pub const MIN_CONTRAST: f32 = 3.0;

/// A syntax colour as a colour of the window: the style's foreground, moved toward `text` until it is
/// readable on `bg` (a row tinted green or red for an added or removed line is darker or lighter than the
/// syntect theme's own background, and a theme made for a dark window is unreadable on a light one).
pub fn readable(style: &SyntaxStyle, bg: Hsla, text: Hsla) -> Hsla {
    let gitpoulpi_app::diff::Rgb(r, g, b) = style.fg;
    let fg: Hsla = rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32).into();
    if contrast(fg, bg) >= MIN_CONTRAST {
        return fg;
    }
    let (fg_rgb, text_rgb): (gpui_kit::Rgba, gpui_kit::Rgba) = (fg.into(), text.into());
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        let mix = gpui_kit::Rgba {
            r: fg_rgb.r + (text_rgb.r - fg_rgb.r) * t,
            g: fg_rgb.g + (text_rgb.g - fg_rgb.g) * t,
            b: fg_rgb.b + (text_rgb.b - fg_rgb.b) * t,
            a: 1.0,
        };
        let mixed: Hsla = mix.into();
        if contrast(mixed, bg) >= MIN_CONTRAST {
            return mixed;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::diff::Rgb;

    fn style(r: u8, g: u8, b: u8) -> SyntaxStyle {
        SyntaxStyle {
            fg: Rgb(r, g, b),
            bold: false,
            italic: false,
            underline: false,
        }
    }

    #[test]
    fn a_pale_colour_on_a_light_row_is_pulled_toward_the_text_colour() {
        let light_bg: Hsla = rgb(0xffffff).into();
        let text: Hsla = rgb(0x202020).into();
        let pale = style(0xe0, 0xe0, 0xe0);
        let out = readable(&pale, light_bg, text);
        assert!(contrast(out, light_bg) >= MIN_CONTRAST);
        // A colour that is readable is left alone.
        let dark = style(0x10, 0x30, 0x80);
        let kept = readable(&dark, light_bg, text);
        assert!(contrast(kept, light_bg) >= MIN_CONTRAST);
        let c: Hsla = rgb(0x103080).into();
        assert!((kept.l - c.l).abs() < 0.01);
    }

    #[test]
    fn a_name_change_moves_the_generation() {
        let before = theme_source();
        set("InspiredGitHub");
        let after = theme_source();
        assert_eq!(after.name, "InspiredGitHub");
        assert_ne!(before.generation, after.generation);
        let again = theme_source().generation;
        set("InspiredGitHub");
        assert_eq!(theme_source().generation, again);
    }
}
