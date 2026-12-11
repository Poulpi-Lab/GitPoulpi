//! `ui.author_tooltip_avatar`: the author's avatar in the Log's author
//! tooltip (the Author cell, or the picture in the Graph column with
//! `ui.avatars = "graph"`).
//!
//! Off (the default) the tooltip is the one line it always was, `name
//! <email>`. On, it follows the commit-detail pane's author block: on a
//! terminal that draws images a square box (`detail_size`) on the left,
//! holding the picture once it is fetched and the fallback text until then,
//! with the name and the email on the two lines beside it; on a text
//! terminal the one-cell initials glyph before the one line. `ui.avatars =
//! "off"` wins over the setting: no avatar is ever looked up then (the
//! privacy rule of `avatar::enabled`), so the tooltip stays text.
//!
//! The picture itself goes through its own `DetailAvatarImage`, painted
//! after the tooltip box (`event_loop::draw::overlay_menus`) and written
//! after every other picture of the frame, so nothing drawn under the
//! tooltip covers it.

use gitpoulpi_config::{AvatarFallback, AvatarPlacement};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::terminal_image::Capability;

/// What the author tooltip shows besides the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TooltipAvatar {
    /// The text alone: the setting is off, or `ui.avatars = "off"`.
    Off,
    /// A text terminal: the one-cell initials glyph before the text.
    Glyph,
    /// The terminal draws images: the picture box beside the name and email.
    Picture,
}

/// The verdict for the setting, `ui.avatars` and the terminal.
pub(crate) fn tooltip_avatar(
    setting: bool,
    placement: AvatarPlacement,
    capability: Capability,
) -> TooltipAvatar {
    if !setting || !super::enabled(placement) {
        TooltipAvatar::Off
    } else if capability.draws_images() {
        TooltipAvatar::Picture
    } else {
        TooltipAvatar::Glyph
    }
}

/// The tooltip's lines. `box_cols` x `box_rows` is the picture box
/// (`detail_size`), used by [`TooltipAvatar::Picture`] only.
pub(crate) fn author_lines(
    mode: TooltipAvatar,
    fallback: AvatarFallback,
    (box_cols, box_rows): (u16, u16),
    name: &str,
    email: &str,
) -> Vec<Line<'static>> {
    let glyph = |cols: usize| {
        let (text, color) = super::fallback_text(fallback, name, email, cols);
        Span::styled(
            text,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )
    };
    match mode {
        TooltipAvatar::Off => vec![Line::from(format!("{name} <{email}>"))],
        TooltipAvatar::Glyph => vec![Line::from(vec![
            glyph(1),
            Span::raw(format!(" {name} <{email}>")),
        ])],
        TooltipAvatar::Picture => {
            // The fallback fills the box's first cells until the picture
            // replaces the whole box, as in the commit-detail pane.
            let slot = usize::from(super::SLOT_COLS);
            let lead = usize::from(box_cols) + 1;
            let mut lines = vec![
                Line::from(vec![
                    glyph(slot),
                    Span::raw(" ".repeat(lead.saturating_sub(slot))),
                    Span::raw(name.to_string()),
                ]),
                Line::from(format!("{}{email}", " ".repeat(lead))),
            ];
            // A box taller than the two text lines keeps its rows.
            while lines.len() < usize::from(box_rows) {
                lines.push(Line::from(" ".repeat(lead)));
            }
            lines
        }
    }
}

/// Where the picture goes inside the painted tooltip box `popup` (its
/// border is one cell): `None` when the box was clipped too small to hold
/// it, so a squeezed tooltip keeps the fallback text instead.
pub(crate) fn picture_area(popup: Rect, (box_cols, box_rows): (u16, u16)) -> Option<Rect> {
    let inner = Rect::new(
        popup.x.saturating_add(1),
        popup.y.saturating_add(1),
        popup.width.saturating_sub(2),
        popup.height.saturating_sub(2),
    );
    (inner.width > box_cols && inner.height >= box_rows)
        .then(|| Rect::new(inner.x, inner.y, box_cols, box_rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal_image::{CellSize, Protocol};

    fn capability(protocol: Protocol) -> Capability {
        Capability {
            protocol,
            cell: CellSize::FALLBACK,
        }
    }

    fn text(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    #[test]
    fn the_setting_off_or_avatars_off_keeps_the_text_tooltip() {
        let kitty = capability(Protocol::Kitty);
        assert_eq!(
            tooltip_avatar(false, AvatarPlacement::Author, kitty),
            TooltipAvatar::Off
        );
        assert_eq!(
            tooltip_avatar(true, AvatarPlacement::Off, kitty),
            TooltipAvatar::Off
        );
        assert_eq!(
            tooltip_avatar(true, AvatarPlacement::Graph, kitty),
            TooltipAvatar::Picture
        );
        assert_eq!(
            tooltip_avatar(true, AvatarPlacement::Author, capability(Protocol::None)),
            TooltipAvatar::Glyph
        );
    }

    /// Off is exactly the tooltip as it was before the setting existed.
    #[test]
    fn off_is_the_one_line_it_always_was() {
        let lines = author_lines(
            TooltipAvatar::Off,
            AvatarFallback::Identicon,
            (5, 2),
            "Ada Lovelace",
            "ada@example.com",
        );
        assert_eq!(text(&lines), ["Ada Lovelace <ada@example.com>"]);
    }

    #[test]
    fn a_text_terminal_gets_the_initial_before_the_line() {
        let lines = author_lines(
            TooltipAvatar::Glyph,
            AvatarFallback::Identicon,
            (5, 2),
            "Ada Lovelace",
            "ada@example.com",
        );
        assert_eq!(text(&lines), ["A Ada Lovelace <ada@example.com>"]);
    }

    #[test]
    fn the_picture_box_sits_left_of_the_name_and_the_email() {
        let lines = author_lines(
            TooltipAvatar::Picture,
            AvatarFallback::Initials,
            (5, 2),
            "Ada Lovelace",
            "ada@example.com",
        );
        assert_eq!(
            text(&lines),
            ["AL    Ada Lovelace", "      ada@example.com"]
        );
        let popup = Rect::new(10, 4, 30, 4);
        assert_eq!(picture_area(popup, (5, 2)), Some(Rect::new(11, 5, 5, 2)));
        // Clipped to one inner row: no room for the picture.
        assert_eq!(picture_area(Rect::new(10, 4, 30, 3), (5, 2)), None);
    }
}
