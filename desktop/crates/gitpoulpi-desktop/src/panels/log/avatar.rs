//! Author avatars of the Log: the author's picture (found by `pictures`, the pipeline the terminal UI
//! shares) or, while it is unknown or when there is none, the fallback of `ui.avatar_fallback` - the
//! shared identicon picture or a badge with the author's initials, in a colour derived from the
//! identity (`gitpoulpi_app::avatar_badge`).

use gitpoulpi_app::avatar_badge;
use gitpoulpi_config::{AvatarFallback, AvatarPlacement};
use gpui_kit::{
    div, img, px, rgb, AnyElement, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _,
};
use std::sync::Arc;

use super::pictures::{Pictures, Shown};
use crate::theme::Skin;

/// `ui.avatars`, with the legacy `ui.show_avatars` folded in (`true` means the Author column).
pub fn placement(ui: &gitpoulpi_config::DesktopUiConfig) -> AvatarPlacement {
    match ui.avatars {
        Some(p) => p,
        None if ui.show_avatars => AvatarPlacement::Author,
        None => AvatarPlacement::Off,
    }
}

fn rgb_of(c: gitpoulpi_app::diff::Rgb) -> Hsla {
    rgb((u32::from(c.0) << 16) | (u32::from(c.1) << 8) | u32::from(c.2)).into()
}

/// A round avatar `size` px wide for one author: their picture when it is known, else the fallback of
/// `ui.avatar_fallback` (the shared identicon picture or the initials badge). `ix` names the elements
/// for the tests.
pub fn avatar(
    who: &Who<'_>,
    ix: usize,
    fallback: AvatarFallback,
    size: f32,
    skin: &Skin,
    pictures: &Pictures,
) -> AnyElement {
    avatar_shaped(who, ix, fallback, size, skin, pictures, Shape::Round)
}

/// How an avatar is cut: round (the Log, the file views) or square, uncropped (the commit details).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Round,
    Square,
}

impl Shape {
    /// The corner radius of an avatar `size` px wide.
    pub fn radius(self, size: f32) -> f32 {
        match self {
            Shape::Round => size / 2.0,
            Shape::Square => 0.0,
        }
    }

    /// What its test name ends with: nothing for a round one, `-square` for a square one.
    fn suffix(self) -> &'static str {
        match self {
            Shape::Round => "",
            Shape::Square => "-square",
        }
    }
}

/// [`avatar`], looking the picture up only with `lookup`: without it, the picture already known or the
/// fallback, and nothing is asked over the network.
#[allow(clippy::too_many_arguments)]
pub fn avatar_with(
    who: &Who<'_>,
    ix: usize,
    fallback: AvatarFallback,
    size: f32,
    skin: &Skin,
    pictures: &Pictures,
    lookup: bool,
) -> AnyElement {
    shaped(
        who,
        ix,
        fallback,
        size,
        skin,
        pictures,
        Shape::Round,
        lookup,
    )
}

/// [`avatar`] cut as `shape` says; a square one's elements are named `log-avatar-<kind>-<ix>-square`.
pub fn avatar_shaped(
    who: &Who<'_>,
    ix: usize,
    fallback: AvatarFallback,
    size: f32,
    skin: &Skin,
    pictures: &Pictures,
    shape: Shape,
) -> AnyElement {
    shaped(who, ix, fallback, size, skin, pictures, shape, true)
}

#[allow(clippy::too_many_arguments)]
fn shaped(
    who: &Who<'_>,
    ix: usize,
    fallback: AvatarFallback,
    size: f32,
    skin: &Skin,
    pictures: &Pictures,
    shape: Shape,
    lookup: bool,
) -> AnyElement {
    let radius = shape.radius(size);
    let suffix = shape.suffix();
    let key = if who.email.trim().is_empty() {
        who.name
    } else {
        who.email
    };
    let base = || {
        div()
            .flex_none()
            .w(px(size))
            .h(px(size))
            .rounded(px(radius))
            .overflow_hidden()
    };
    let picture = |image: Arc<gpui_kit::Image>, kind: &'static str| {
        base()
            .debug_selector(move || format!("log-avatar-{kind}-{ix}{suffix}"))
            .child(img(image).size_full().rounded(px(radius)))
            .into_any_element()
    };
    // Made at the device pixels the avatar covers: one picture pixel is one screen pixel.
    let side = super::pictures::device_px(size);
    let shown = if lookup {
        pictures.shown_at(key, who.sha, fallback, side)
    } else {
        pictures.known_at(key, fallback, side)
    };
    match shown {
        Shown::Picture(image) => picture(image, "picture"),
        Shown::Identicon(image) => picture(image, "identicon"),
        Shown::Initials => base()
            .debug_selector(move || format!("log-avatar-initials-{ix}{suffix}"))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb_of(avatar_badge::color_for(key)))
            .text_color(skin.on_dark)
            .text_size(px((size * 0.45).max(6.0)))
            .font_weight(gpui_kit::FontWeight::BOLD)
            .child(avatar_badge::initials(who.name))
            .into_any_element(),
    }
}

/// The author a row shows: name, address and the commit's id (what the hosting APIs are asked about).
pub struct Who<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub sha: &'a str,
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_square_avatar_has_no_rounding_and_a_round_one_is_a_circle() {
        assert_eq!(Shape::Square.radius(40.0), 0.0);
        assert_eq!(Shape::Round.radius(40.0), 20.0);
    }
}
