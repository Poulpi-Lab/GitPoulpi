//! Author avatars of the Log, drawn locally: no picture is fetched here, so every author gets the
//! fallback of `ui.avatar_fallback` - a GitHub-style identicon (a 5x5 mirrored pattern from the
//! email) or a badge with the author's initials, in a colour derived from the identity
//! (`gitpoulpi_app::avatar_badge`, shared with the terminal UI).

use gitpoulpi_app::avatar_badge;
use gitpoulpi_config::{AvatarFallback, AvatarPlacement};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{div, px, rgb, AnyElement, Hsla, IntoElement, ParentElement as _, Styled as _};

use crate::theme::Skin;

const GRID: usize = 5;
/// The light background an identicon sits on (as in the terminal UI).
const IDENTICON_BG: u32 = 0xF0F0F0;

/// `ui.avatars`, with the legacy `ui.show_avatars` folded in (`true` means the Author column).
pub fn placement(ui: &gitpoulpi_config::DesktopUiConfig) -> AvatarPlacement {
    match ui.avatars {
        Some(p) => p,
        None if ui.show_avatars => AvatarPlacement::Author,
        None => AvatarPlacement::Off,
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// The filled cells of the identicon of `email`, mirrored (`col 4 == col 0`, `col 3 == col 1`) and
/// never empty. The same address always gives the same pattern.
pub(super) fn grid(email: &str) -> [[bool; GRID]; GRID] {
    let hash = fnv1a(email.trim().to_lowercase().as_bytes());
    let mut cells = [[false; GRID]; GRID];
    let mut any = false;
    for (row, line) in cells.iter_mut().enumerate() {
        for col in 0..3 {
            let on = (hash >> (row * 3 + col)) & 1 == 1;
            line[col] = on;
            line[GRID - 1 - col] = on;
            any |= on;
        }
    }
    if !any {
        cells[GRID / 2][GRID / 2] = true;
    }
    cells
}

fn rgb_of(c: gitpoulpi_app::diff::Rgb) -> Hsla {
    rgb((u32::from(c.0) << 16) | (u32::from(c.1) << 8) | u32::from(c.2)).into()
}

/// A round avatar `size` px wide for one author.
pub fn avatar(
    name: &str,
    email: &str,
    fallback: AvatarFallback,
    size: f32,
    skin: &Skin,
) -> AnyElement {
    let key = if email.trim().is_empty() { name } else { email };
    let base = div()
        .flex_none()
        .w(px(size))
        .h(px(size))
        .rounded(px(size / 2.0))
        .overflow_hidden();
    match fallback {
        AvatarFallback::Initials => base
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb_of(avatar_badge::color_for(key)))
            .text_color(skin.on_dark)
            .text_size(px((size * 0.45).max(6.0)))
            .font_weight(gpui_kit::FontWeight::BOLD)
            .child(avatar_badge::initials(name))
            .into_any_element(),
        AvatarFallback::Identicon => {
            let cells = grid(key);
            let fg = identicon_color(key);
            let mut rows = v_flex().size_full().bg(rgb(IDENTICON_BG));
            for line in cells {
                let mut r = h_flex().flex_1().w_full();
                for on in line {
                    r = r.child(div().flex_1().h_full().when_on(on, fg));
                }
                rows = rows.child(r);
            }
            base.child(rows).into_any_element()
        }
    }
}

fn identicon_color(key: &str) -> Hsla {
    let hash = fnv1a(key.trim().to_lowercase().as_bytes());
    let hue = ((hash >> 16) % 360) as f32 / 360.0;
    let sat = 0.55 + ((hash >> 32) % 16) as f32 / 100.0;
    let light = 0.42 + ((hash >> 40) % 11) as f32 / 100.0;
    gpui_kit::hsla(hue, sat, light, 1.0)
}

trait WhenOn {
    fn when_on(self, on: bool, color: Hsla) -> Self;
}

impl WhenOn for gpui_kit::Div {
    fn when_on(self, on: bool, color: Hsla) -> Self {
        if on {
            self.bg(color)
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identicon_is_mirrored_stable_and_never_blank() {
        for email in ["ada@x.com", "b@y.org", "", "zzzz", "q@q"] {
            let g = grid(email);
            assert_eq!(g, grid(email), "stable");
            assert!(g.iter().flatten().any(|c| *c), "not blank: {email:?}");
            for row in g {
                assert_eq!(row[0], row[4]);
                assert_eq!(row[1], row[3]);
            }
        }
        assert_eq!(grid("Ada@X.com "), grid("ada@x.com"), "one author");
        assert_ne!(grid("ada@x.com"), grid("grace@y.org"));
    }

    #[test]
    fn the_legacy_switch_means_the_author_column() {
        let mut ui = gitpoulpi_config::DesktopUiConfig {
            avatars: None,
            show_avatars: false,
            ..Default::default()
        };
        assert_eq!(placement(&ui), AvatarPlacement::Off);
        ui.show_avatars = true;
        assert_eq!(placement(&ui), AvatarPlacement::Author);
        ui.avatars = Some(AvatarPlacement::Graph);
        assert_eq!(placement(&ui), AvatarPlacement::Graph);
    }
}
