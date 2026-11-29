//! The initials badge's text and colour: the neutral logic lives in
//! `gitpoulpi_app::avatar_badge`; here the colour becomes a terminal one.

use ratatui::style::Color;

pub(crate) use gitpoulpi_app::avatar_badge::initials;

/// The badge colour for `email` as a terminal colour.
pub(crate) fn color_for(email: &str) -> Color {
    let gitpoulpi_app::diff::Rgb(r, g, b) = gitpoulpi_app::avatar_badge::color_for(email);
    Color::Rgb(r, g, b)
}
