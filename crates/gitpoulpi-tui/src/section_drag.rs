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
//! drop line, the ghost of the header following the pointer), computed from
//! the section rects of the frame the pointer moved over, so painting never
//! re-derives geometry. Off the sections (the pointer outside the pane) there
//! is no drop line, and a release there leaves the order as it was, like Esc.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

use crate::refs_sidebar::{SidebarSection, SidebarSectionExt as _};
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
    /// The pointer, where the ghost is drawn.
    pub(crate) at: (u16, u16),
    /// The source header's row, dimmed while it is carried.
    pub(crate) source_rect: Option<Rect>,
    pub(crate) over: Option<DropAt>,
    /// The pointer is off the sections: a release there cancels.
    pub(crate) outside: bool,
}

impl SectionDrag {
    pub(crate) fn armed(section: SidebarSection, col: u16, row: u16) -> Self {
        Self {
            section,
            started: false,
            origin: (col, row),
            at: (col, row),
            source_rect: None,
            over: None,
            outside: false,
        }
    }

    /// Whether the pointer at `(col, row)` has gone far enough to start it:
    /// off the header's row, or a few cells along it.
    pub(crate) fn passes_threshold(&self, col: u16, row: u16) -> bool {
        row != self.origin.1 || col.abs_diff(self.origin.0) >= crate::tab_drag::DRAG_THRESHOLD
    }

    /// Follows the pointer at `(col, row)` over the sections drawn in
    /// `areas`. Outside them there is no drop place.
    pub(crate) fn update(&mut self, areas: &[(SidebarSection, Rect)], col: u16, row: u16) {
        self.at = (col, row);
        self.source_rect = areas
            .iter()
            .find(|(s, _)| *s == self.section)
            .map(|(_, a)| Rect::new(a.x, a.y, a.width, 1));
        // The sections' columns, and their rows with one more on each side
        // (the pane's own border), so a pointer just past the first or last
        // header still means "first" or "last".
        let pane = areas
            .iter()
            .map(|(_, a)| *a)
            .reduce(|a, b| a.union(b))
            .unwrap_or_default();
        let (top, bottom) = (pane.y.saturating_sub(1), pane.bottom());
        self.outside = col < pane.x || col >= pane.right() || row < top || row > bottom;
        self.over = if self.outside {
            None
        } else {
            drop_at(areas, self.section, row)
        };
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
/// dimmed, the drop line (the row the section lands on drawn heavy in the
/// accent colour, its text kept) and the ghost of the header following the
/// pointer (the same accent label as a tab or ref drag's). Only touches the
/// current frame's cells, so nothing survives the drag.
pub(crate) fn paint(buf: &mut ratatui::buffer::Buffer, drag: &SectionDrag) {
    if !drag.started {
        return;
    }
    let area = buf.area;
    let inside = |x: u16, y: u16| {
        x >= area.x && y >= area.y && x < area.x + area.width && y < area.y + area.height
    };
    // The source header greyed out (the disabled colour, and dim where the
    // terminal honours it): DIM alone barely shows on a bright header.
    if let Some(r) = drag.source_rect {
        let faded = Style::default()
            .fg(th().ui.disabled)
            .remove_modifier(Modifier::BOLD)
            .add_modifier(Modifier::DIM);
        for x in r.x..r.x.saturating_add(r.width) {
            if inside(x, r.y) {
                buf[(x, r.y)].set_style(faded);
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
    paint_ghost(buf, drag);
}

/// The label carried under the pointer: the header's icon and title.
pub(crate) fn ghost_label(section: SidebarSection) -> String {
    format!(" \u{21C5} {} {} ", section.icon(), section.display_title())
}

/// The ghost sits right of the pointer on the row below it (above it at the
/// screen's bottom), and never on the drop line's row, which stays readable.
fn paint_ghost(buf: &mut ratatui::buffer::Buffer, drag: &SectionDrag) {
    let area = buf.area;
    if area.width == 0 || area.height == 0 {
        return;
    }
    let label = ghost_label(drag.section);
    let width = Line::from(label.as_str()).width() as u16;
    let (px, py) = drag.at;
    let right = area.x + area.width;
    let bottom = area.y + area.height;
    let mut x = px.saturating_add(2);
    if x.saturating_add(width) > right {
        x = right.saturating_sub(width).max(area.x);
    }
    let line_row = drag.over.map(|o| o.mark.y);
    let candidates = [py.checked_add(1), py.checked_sub(1), py.checked_add(2)];
    let Some(y) = candidates
        .into_iter()
        .flatten()
        .find(|y| *y >= area.y && *y < bottom && Some(*y) != line_row)
    else {
        return;
    };
    let max = right.saturating_sub(x) as usize;
    buf.set_stringn(
        x,
        y,
        label,
        max,
        Style::default()
            .fg(th().chrome.on_bright)
            .bg(th().ui.accent)
            .add_modifier(Modifier::BOLD),
    );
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
            at: (0, 0),
            source_rect: Some(Rect::new(0, 0, 10, 1)),
            over: Some(DropAt {
                slot: 1,
                mark: Rect::new(0, 1, 10, 1),
            }),
            outside: false,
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

    fn row_text(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width)
            .map(|x| buf[(x, y)].symbol().to_string())
            .collect()
    }

    /// A whole sidebar mid-drag: TAGS carried up over LOCAL. The ghost (its
    /// icon and title on the accent) sits next to the pointer, the source
    /// header is dimmed, and the drop line (LOCAL's top border) is never
    /// covered by the ghost.
    #[test]
    fn mid_drag_the_ghost_follows_the_pointer_over_a_dimmed_source_and_the_line() {
        let a = areas();
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 18));
        for (s, r) in &a {
            buf.set_string(
                r.x,
                r.y,
                format!("\u{256D}{}\u{2500}\u{2500}\u{256E}", s.display_title()),
                Style::default(),
            );
        }
        let mut drag = SectionDrag::armed(SidebarSection::Tags, 3, 11);
        drag.started = true;
        // The pointer one row above LOCAL's header: the line is LOCAL's top.
        drag.update(&a, 3, 1);
        assert!(!drag.outside);
        assert_eq!(drag.over.map(|o| o.slot), Some(0));
        paint(&mut buf, &drag);

        // The line on row 2 keeps its heavy corner and accent.
        assert_eq!(buf[(0, 2)].symbol(), "\u{250F}");
        assert_eq!(buf[(0, 2)].fg, th().ui.accent);
        assert!(!row_text(&buf, 2).contains('\u{21C5}'));
        // The row under the pointer is the line's: the ghost goes above the
        // pointer, two cells right of it (then its one-cell pad).
        assert_eq!(buf[(6, 0)].symbol(), "\u{21C5}");
        assert!(
            row_text(&buf, 0).contains(SidebarSection::Tags.display_title()),
            "{:?}",
            row_text(&buf, 0)
        );
        assert_eq!(buf[(6, 0)].bg, th().ui.accent);
        assert_eq!(buf[(6, 0)].fg, th().chrome.on_bright);
        assert!(buf[(6, 0)].modifier.contains(Modifier::BOLD));
        // The source header (TAGS, row 11) is dimmed.
        assert!(buf[(1, 11)].modifier.contains(Modifier::DIM));
        assert_eq!(buf[(1, 11)].fg, th().ui.disabled);

        // Lower in the pane, the ghost goes right under the pointer.
        drag.update(&a, 3, 4);
        let mut buf2 = Buffer::empty(Rect::new(0, 0, 40, 18));
        paint(&mut buf2, &drag);
        assert_eq!(buf2[(6, 5)].symbol(), "\u{21C5}");
        assert_eq!(buf2[(6, 5)].bg, th().ui.accent);
    }

    /// Off the sections there is no drop line, only the ghost: a release
    /// there cancels.
    #[test]
    fn outside_the_sections_there_is_no_drop_place() {
        let a = areas();
        let mut drag = SectionDrag::armed(SidebarSection::Tags, 3, 11);
        drag.started = true;
        drag.update(&a, 25, 3);
        assert!(drag.outside);
        assert_eq!(drag.over, None);
        drag.update(&a, 3, 17);
        assert!(drag.outside);
        assert_eq!(drag.over, None);
        drag.update(&a, 25, 3);
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 18));
        paint(&mut buf, &drag);
        assert_eq!(buf[(28, 4)].symbol(), "\u{21C5}");
        assert!((0..40).all(|x| buf[(x, 2)].fg != th().ui.accent));
    }
}
