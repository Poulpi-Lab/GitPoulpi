//! Reordering the left pane's sections by dragging a header.
//!
//! Like `tab_drag`, a press on a section header only *arms* the gesture: it
//! becomes a drag once the pointer has left the header's row (or moved
//! [`crate::tab_drag::DRAG_THRESHOLD`] cells along it), so a press-release
//! without movement stays the plain click that folds the section. The
//! keyboard twins are `Ctrl+N Shift+Up` / `Shift+Down`, the header menu's
//! Move up / Move down and the palette; all of them end in
//! `gitpoulpi_app::sections_order`.
//!
//! The state carries everything the paint needs (the dimmed source header, the
//! drop line), computed from the section rects of the frame the pointer moved
//! over, so painting never re-derives geometry.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::refs_sidebar::SidebarSection;
use crate::th;
use gitpoulpi_app::sections_order;

/// Where the carried section would land if released now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DropAt {
    /// The place among the shown sections (`0` before the first).
    pub(crate) slot: usize,
    /// The row the drop line is drawn on: the header of the section it would
    /// land above, or the pane's last section row for the end.
    pub(crate) mark: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SectionDrag {
    pub(crate) section: SidebarSection,
    pub(crate) started: bool,
    pub(crate) origin: (u16, u16),
    /// The source header's row, dimmed while it is carried.
    pub(crate) source_rect: Option<Rect>,
    pub(crate) over: Option<DropAt>,
}

impl SectionDrag {
    pub(crate) fn armed(section: SidebarSection, col: u16, row: u16) -> Self {
        Self {
            section,
            started: false,
            origin: (col, row),
            source_rect: None,
            over: None,
        }
    }

    /// Whether the pointer at `(col, row)` has gone far enough to start it:
    /// off the header's row, or a few cells along it.
    pub(crate) fn passes_threshold(&self, col: u16, row: u16) -> bool {
        row != self.origin.1 || col.abs_diff(self.origin.0) >= crate::tab_drag::DRAG_THRESHOLD
    }

    /// Follows the pointer on `row` over the sections drawn in `areas`.
    pub(crate) fn update(&mut self, areas: &[(SidebarSection, Rect)], row: u16) {
        self.source_rect = areas
            .iter()
            .find(|(s, _)| *s == self.section)
            .map(|(_, a)| Rect::new(a.x, a.y, a.width, 1));
        self.over = drop_at(areas, self.section, row);
    }
}

/// The drop place for `section` with the pointer on `row`; `None` where it
/// would not move.
pub(crate) fn drop_at(
    areas: &[(SidebarSection, Rect)],
    section: SidebarSection,
    row: u16,
) -> Option<DropAt> {
    let from = areas.iter().position(|(s, _)| *s == section)?;
    let spans: Vec<(u16, u16)> = areas.iter().map(|(_, a)| (a.y, a.height)).collect();
    let slot = sections_order::slot_at(&spans, row);
    if slot == from || slot == from + 1 {
        return None;
    }
    let mark = match areas.get(slot) {
        Some((_, a)) => Rect::new(a.x, a.y, a.width, 1),
        None => {
            let a = areas.last()?.1;
            Rect::new(a.x, a.y + a.height.saturating_sub(1), a.width, 1)
        }
    };
    Some(DropAt { slot, mark })
}

/// Paints the drag's feedback over an already-drawn frame: the source header
/// dimmed and the drop line, the row the section lands on drawn heavy in the
/// accent colour (its text kept). Only touches the current frame's cells, so
/// nothing survives the drag.
pub(crate) fn paint(buf: &mut ratatui::buffer::Buffer, drag: &SectionDrag) {
    if !drag.started {
        return;
    }
    let area = buf.area;
    let inside = |x: u16, y: u16| {
        x >= area.x && y >= area.y && x < area.x + area.width && y < area.y + area.height
    };
    if let Some(r) = drag.source_rect {
        for x in r.x..r.x.saturating_add(r.width) {
            if inside(x, r.y) {
                buf[(x, r.y)].set_style(Style::default().add_modifier(Modifier::DIM));
            }
        }
    }
    if let Some(over) = drag.over {
        let r = over.mark;
        let line = Style::default()
            .fg(th().ui.accent)
            .add_modifier(Modifier::BOLD);
        for x in r.x..r.x.saturating_add(r.width) {
            if !inside(x, r.y) {
                continue;
            }
            let cell = &mut buf[(x, r.y)];
            let heavy = match cell.symbol() {
                "\u{2500}" => Some("\u{2501}"),
                "\u{256D}" | "\u{2570}" => Some("\u{250F}"),
                "\u{256E}" | "\u{256F}" => Some("\u{2513}"),
                _ => None,
            };
            if let Some(heavy) = heavy {
                cell.set_symbol(heavy);
            }
            cell.set_style(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;

    fn areas() -> Vec<(SidebarSection, Rect)> {
        vec![
            (SidebarSection::Local, Rect::new(0, 2, 10, 8)),
            (SidebarSection::Remote, Rect::new(0, 10, 10, 1)),
            (SidebarSection::Tags, Rect::new(0, 11, 10, 5)),
        ]
    }

    #[test]
    fn the_drop_place_follows_the_pointer_and_its_own_place_is_none() {
        let a = areas();
        assert_eq!(
            drop_at(&a, SidebarSection::Tags, 3).map(|d| d.slot),
            Some(0)
        );
        assert_eq!(
            drop_at(&a, SidebarSection::Tags, 3).map(|d| d.mark),
            Some(Rect::new(0, 2, 10, 1))
        );
        assert_eq!(
            drop_at(&a, SidebarSection::Local, 15).map(|d| d.slot),
            Some(3)
        );
        assert_eq!(
            drop_at(&a, SidebarSection::Local, 15).map(|d| d.mark),
            Some(Rect::new(0, 15, 10, 1))
        );
        assert_eq!(drop_at(&a, SidebarSection::Remote, 10), None);
        assert_eq!(drop_at(&a, SidebarSection::Remote, 12), None);
    }

    #[test]
    fn a_press_that_stays_on_its_row_is_still_a_click() {
        let d = SectionDrag::armed(SidebarSection::Local, 5, 2);
        assert!(!d.passes_threshold(6, 2));
        assert!(d.passes_threshold(5, 3));
        assert!(d.passes_threshold(8, 2));
    }

    #[test]
    fn the_drop_line_is_drawn_heavy_in_the_accent_and_keeps_the_title() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 4));
        buf.set_string(
            0,
            1,
            "\u{256D}TAGS\u{2500}\u{2500}\u{2500}\u{2500}\u{256E}",
            Style::default(),
        );
        let drag = SectionDrag {
            section: SidebarSection::Local,
            started: true,
            origin: (0, 0),
            source_rect: Some(Rect::new(0, 0, 10, 1)),
            over: Some(DropAt {
                slot: 1,
                mark: Rect::new(0, 1, 10, 1),
            }),
        };
        paint(&mut buf, &drag);
        assert_eq!(buf[(0, 1)].symbol(), "\u{250F}");
        assert_eq!(buf[(1, 1)].symbol(), "T");
        assert_eq!(buf[(5, 1)].symbol(), "\u{2501}");
        assert_eq!(buf[(9, 1)].symbol(), "\u{2513}");
        assert_eq!(buf[(5, 1)].fg, th().ui.accent);
        assert!(buf[(3, 0)].modifier.contains(Modifier::DIM));
        // Not started: nothing is painted.
        let mut clean = Buffer::empty(Rect::new(0, 0, 10, 4));
        paint(
            &mut clean,
            &SectionDrag {
                started: false,
                ..drag
            },
        );
        assert_eq!(clean, Buffer::empty(Rect::new(0, 0, 10, 4)));
    }
}
