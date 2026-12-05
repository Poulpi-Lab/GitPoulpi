//! The rules of `App: Change Theme...`, the list of every theme with its
//! All / Dark / Light / Colored (/ Custom) prefilter: what each filter admits,
//! how a theme's background makes it dark, light or colored, the colour chips
//! a row shows and the key line. A frontend draws the list with its own
//! widgets; what the list holds and how it narrows is decided here.

use gitpoulpi_config::theme::{ThemeColor, ThemeSpec};
use gitpoulpi_i18n::msg;

/// The prefilter under the filter field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeFilter {
    #[default]
    All,
    Dark,
    Light,
    Colored,
    /// Only the user's own theme files; offered only when there is one.
    Custom,
}

impl ThemeFilter {
    pub const ALL: [ThemeFilter; 5] = [
        ThemeFilter::All,
        ThemeFilter::Dark,
        ThemeFilter::Light,
        ThemeFilter::Colored,
        ThemeFilter::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeFilter::All => msg::overlays::THEME_FILTER_ALL.get(),
            ThemeFilter::Dark => msg::overlays::THEME_FILTER_DARK.get(),
            ThemeFilter::Light => msg::overlays::THEME_FILTER_LIGHT.get(),
            ThemeFilter::Colored => msg::overlays::THEME_FILTER_COLORED.get(),
            ThemeFilter::Custom => msg::overlays::THEME_FILTER_CUSTOM.get(),
        }
    }

    /// The neighbour of `self` among the `visible` buttons (wrapping).
    pub fn next_in(self, visible: &[ThemeFilter], back: bool) -> Self {
        let n = visible.len().max(1);
        let i = visible.iter().position(|f| *f == self).unwrap_or(0);
        visible
            .get((i + if back { n - 1 } else { 1 }) % n)
            .copied()
            .unwrap_or(ThemeFilter::All)
    }

    /// Whether a theme of this `tone` (`None`: System, or a transparent
    /// background) passes the filter; `custom` is a user theme file.
    pub fn admits(self, tone: Option<Tone>, custom: bool) -> bool {
        match (self, tone) {
            (ThemeFilter::All, _) => true,
            (ThemeFilter::Custom, _) => custom,
            (_, None) => false,
            (ThemeFilter::Dark, Some(t)) => !t.light,
            (ThemeFilter::Light, Some(t)) => t.light,
            (ThemeFilter::Colored, Some(t)) => t.colored,
        }
    }
}

/// The filter buttons drawn and reachable: Custom only when a custom theme
/// exists.
pub fn visible_filters(any_custom: bool) -> Vec<ThemeFilter> {
    ThemeFilter::ALL
        .into_iter()
        .filter(|f| any_custom || *f != ThemeFilter::Custom)
        .collect()
}

/// The key line, with the real Alt+digit range: one key per visible filter
/// button (`visible` of them).
pub fn hint(visible: usize) -> String {
    let keys = format!("Alt+1-{visible}"); // i18n-english: a key range
    msg::overlays::theme_picker_hint(&keys)
}

/// What the background of a theme says about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub light: bool,
    pub colored: bool,
}

/// Minimum channel spread of a colored background.
const COLORED_CHROMA: u8 = 12;
/// Light backgrounds are tinted a little by nature (cream, paper): it takes
/// more to count as colored.
const COLORED_CHROMA_LIGHT: u8 = 20;

/// Perceived brightness splits Dark from Light; a background is *colored*
/// when its chroma (max - min of the channels, 0..=255) shows a clear tint --
/// blue, violet, yellow... - while white, off-white, black and near-black
/// grays stay plain. A colored theme is also Dark or Light.
pub fn tone_of_rgb((r, g, b): (u8, u8, u8)) -> Tone {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let luma = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
    Tone {
        light: luma >= 128,
        colored: hi - lo
            >= if luma >= 128 {
                COLORED_CHROMA_LIGHT
            } else {
                COLORED_CHROMA
            },
    }
}

/// The tone of a theme, `None` when its background is the terminal's own
/// (transparent): such a theme is neither dark nor light nor colored.
pub fn tone_of(spec: &ThemeSpec) -> Option<Tone> {
    spec.ui.bg.approx_rgb().map(tone_of_rgb)
}

/// The colour chips of a theme's row: background, text, accent, selection.
pub fn chips_of(spec: &ThemeSpec) -> [ThemeColor; 4] {
    [spec.ui.bg, spec.ui.text, spec.ui.accent, spec.ui.selection]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_split_by_tone_and_system_is_only_under_all() {
        let dark = Some(Tone {
            light: false,
            colored: true,
        });
        assert!(ThemeFilter::Dark.admits(dark, false));
        assert!(ThemeFilter::Colored.admits(dark, false));
        assert!(!ThemeFilter::Light.admits(dark, false));
        assert!(ThemeFilter::All.admits(None, false));
        assert!(!ThemeFilter::Dark.admits(None, false));
        assert!(ThemeFilter::Custom.admits(dark, true));
        assert_eq!(visible_filters(false).len(), 4);
        assert_eq!(visible_filters(true).len(), 5);
        assert!(hint(4).contains("Alt+1-4"));
    }
}
