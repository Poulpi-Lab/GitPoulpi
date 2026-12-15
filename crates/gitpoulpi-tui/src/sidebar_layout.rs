//! Heights of the Refs sidebar's sub-sections, and how the user resizes
//! them (draggable lines between LOCAL / REMOTE / ...).
//!
//! Pure arithmetic, no terminal: the event loop feeds it the section
//! contents and the room available and draws whatever comes back. The
//! sharing itself is `gitpoulpi_app::sections_fit`, shared with the desktop.
//!
//! **Heights are total heights, borders included.** A collapsed section is
//! [`COLLAPSED_HEIGHT`] (its header row only); an expanded one is at least
//! [`MIN_SECTION_HEIGHT`] (title, one content row, bottom border).
//!
//! * The sections fill the whole pane: the open sections with rows split
//!   what the folded and empty ones leave, in proportion to their sizes, so
//!   nothing is left blank under the last one. Every section keeps its own
//!   scrollbar and scroll offset, so nothing becomes unreachable.
//! * A section's size is what the user dragged it to, else its content up to
//!   [`AUTO_ROWS`] rows. A drag on the line under a section (or `Ctrl+N +` /
//!   `-`) grows it and takes the rows from its open neighbours, the nearest
//!   first ([`SplitDrag`]), and stores the size of every open section, so the
//!   next frame draws exactly what the drag showed. Persisted in the session's
//!   layout (`PaneLayout::sidebar_heights`, `0` = not resized).

use crate::refs_sidebar::SidebarSection;
use gitpoulpi_app::sections_fit::{self, Part};
use ratatui::layout::Rect;

/// The header row only.
pub(crate) const COLLAPSED_HEIGHT: u16 = 1;
/// Title, one content row, bottom border.
pub(crate) const MIN_SECTION_HEIGHT: u16 = 3;
/// The content rows an automatic section asks for at most: its weight when
/// the open sections share the pane.
pub(crate) const AUTO_ROWS: u16 = 10;

/// What the layout needs to know about one visible section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SectionSpec {
    pub(crate) expanded: bool,
    /// Content rows the section would show if it had all the room it
    /// wanted (`0` for an empty section: it shows its "(none)" line).
    pub(crate) rows: u16,
    /// The user's dragged height, `0` when never resized.
    pub(crate) user: u16,
}

impl SectionSpec {
    /// Open with rows: it shares the pane with the other open ones.
    pub(crate) fn flexible(&self) -> bool {
        self.expanded && self.rows > 0
    }

    fn part(&self) -> Part {
        Part {
            flexible: self.flexible(),
            fixed: if self.expanded {
                MIN_SECTION_HEIGHT
            } else {
                COLLAPSED_HEIGHT
            },
            weight: if self.user > 0 {
                self.user
            } else {
                2 + self.rows.min(AUTO_ROWS)
            },
            min: MIN_SECTION_HEIGHT,
        }
    }
}

/// The total height of every section, in order, for `avail` rows. With no
/// open section that has rows, the open empty ones share the room instead,
/// so the pane is filled whenever something is open.
pub(crate) fn section_heights(avail: u16, specs: &[SectionSpec]) -> Vec<u16> {
    let mut parts: Vec<Part> = specs.iter().map(SectionSpec::part).collect();
    if !parts.iter().any(|p| p.flexible) {
        for (part, spec) in parts.iter_mut().zip(specs) {
            part.flexible = spec.expanded;
        }
    }
    sections_fit::share(avail, &parts)
}

/// The open sections that share the pane now, with the heights they were
/// last drawn at.
fn flexible_now(
    areas: &[(SidebarSection, Rect)],
    specs: &[SectionSpec],
) -> Vec<(SidebarSection, u16)> {
    areas
        .iter()
        .zip(specs)
        .filter(|(_, spec)| spec.flexible())
        .map(|((s, a), _)| (*s, a.height))
        .collect()
}

/// A line between two sections held by the mouse: the sizes the drag started
/// from, so moving back puts every section back as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SplitDrag {
    /// The section whose bottom border is the line.
    pub(crate) section: SidebarSection,
    start_row: u16,
    boundary: usize,
    slots: Vec<SidebarSection>,
    sizes: Vec<u16>,
}

impl SplitDrag {
    /// A press on the line under `section` (its bottom border) on `row`;
    /// `None` when that line moves no space (no open section below).
    pub(crate) fn start(
        section: SidebarSection,
        row: u16,
        areas: &[(SidebarSection, Rect)],
        specs: &[SectionSpec],
    ) -> Option<Self> {
        let item = areas.iter().position(|(s, _)| *s == section)?;
        let flexible: Vec<bool> = specs.iter().map(SectionSpec::flexible).collect();
        let boundary = sections_fit::line_boundary(&flexible, item)?;
        let now = flexible_now(areas, specs);
        Some(Self {
            section,
            start_row: row,
            boundary,
            slots: now.iter().map(|(s, _)| *s).collect(),
            sizes: now.iter().map(|(_, h)| *h).collect(),
        })
    }

    /// The height of every open section with the line on `row`.
    pub(crate) fn heights_at(&self, row: u16) -> Vec<(SidebarSection, u16)> {
        let mins = vec![MIN_SECTION_HEIGHT; self.sizes.len()];
        let delta = i32::from(row) - i32::from(self.start_row);
        let next = sections_fit::cascade(&self.sizes, &mins, self.boundary, delta);
        self.slots.iter().copied().zip(next).collect()
    }
}

/// Whether the line under the section at `index` can move space (what
/// registers its bottom border as a resize grab).
pub(crate) fn line_movable(index: usize, specs: &[SectionSpec]) -> bool {
    let flexible: Vec<bool> = specs.iter().map(SectionSpec::flexible).collect();
    sections_fit::line_boundary(&flexible, index).is_some()
}

/// `section` grown (`delta > 0`) or shrunk by `delta` rows from the layout
/// last drawn, the rows coming from (or going to) the next open section, or
/// for the last one the one above. `None` when the section is not open with
/// rows, or is the only one.
pub(crate) fn step_section(
    section: SidebarSection,
    delta: i32,
    areas: &[(SidebarSection, Rect)],
    specs: &[SectionSpec],
) -> Option<Vec<(SidebarSection, u16)>> {
    let now = flexible_now(areas, specs);
    let at = now.iter().position(|(s, _)| *s == section)?;
    let sizes: Vec<u16> = now.iter().map(|(_, h)| *h).collect();
    let mins = vec![MIN_SECTION_HEIGHT; sizes.len()];
    let next = sections_fit::step(&sizes, &mins, at, delta)?;
    Some(now.iter().map(|(s, _)| *s).zip(next).collect())
}

/// Stores the heights of a drag or a step for every section it names.
pub(crate) fn store_all(stored: &mut Vec<u16>, heights: &[(SidebarSection, u16)]) {
    for (section, height) in heights {
        store_height(stored, section.index(), *height);
    }
}

/// The persisted override for the section at `index` (`0` = none).
pub(crate) fn stored_height(stored: &[u16], index: usize) -> u16 {
    stored.get(index).copied().unwrap_or(0)
}

/// Sets one override, growing the vector as needed.
pub(crate) fn store_height(stored: &mut Vec<u16>, index: usize, height: u16) {
    if stored.len() <= index {
        stored.resize(index + 1, 0);
    }
    stored[index] = height;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(rows: u16) -> SectionSpec {
        SectionSpec {
            expanded: true,
            rows,
            user: 0,
        }
    }

    fn folded() -> SectionSpec {
        SectionSpec {
            expanded: false,
            rows: 9,
            user: 0,
        }
    }

    #[test]
    fn the_sections_fill_the_whole_pane() {
        let h = section_heights(40, &[auto(3), auto(5)]);
        assert_eq!(h.iter().sum::<u16>(), 40);
        assert!(h[1] > h[0], "{h:?}");
    }

    #[test]
    fn a_collapsed_section_is_its_header_row() {
        assert_eq!(section_heights(40, &[folded(), auto(2)]), vec![1, 39]);
    }

    #[test]
    fn an_empty_section_keeps_room_for_its_none_line_only() {
        assert_eq!(section_heights(40, &[auto(0), auto(4)]), vec![3, 37]);
        // Nothing with rows open: the empty ones share the room.
        assert_eq!(section_heights(20, &[auto(0), folded()]), vec![19, 1]);
    }

    #[test]
    fn a_dragged_size_is_a_share_and_sizes_that_fill_the_pane_are_kept() {
        let dragged = SectionSpec {
            expanded: true,
            rows: 30,
            user: 6,
        };
        let other = SectionSpec {
            user: 13,
            ..auto(2)
        };
        assert_eq!(
            section_heights(20, &[dragged, folded(), other]),
            vec![6, 1, 13]
        );
    }

    fn areas(heights: &[u16]) -> Vec<(SidebarSection, Rect)> {
        let mut y = 5;
        SidebarSection::ORDER
            .iter()
            .zip(heights)
            .map(|(s, h)| {
                let r = Rect::new(0, y, 20, *h);
                y += h;
                (*s, r)
            })
            .collect()
    }

    #[test]
    fn a_drag_moves_rows_between_neighbours_and_back() {
        let specs = [auto(9), folded(), auto(9)];
        let areas = areas(&[10, 1, 10]);
        let (first, third) = (SidebarSection::ORDER[0], SidebarSection::ORDER[2]);
        let drag = SplitDrag::start(first, 14, &areas, &specs).unwrap();
        assert_eq!(drag.heights_at(17), vec![(first, 13), (third, 7)]);
        assert_eq!(drag.heights_at(14), vec![(first, 10), (third, 10)]);
        // The last section's bottom border moves nothing.
        assert!(SplitDrag::start(third, 25, &areas, &specs).is_none());
        assert!(line_movable(1, &specs) && !line_movable(2, &specs));
    }

    #[test]
    fn a_keyboard_step_takes_the_row_from_a_neighbour() {
        let specs = [auto(9), auto(9)];
        let areas = areas(&[10, 10]);
        let (a, b) = (SidebarSection::ORDER[0], SidebarSection::ORDER[1]);
        assert_eq!(
            step_section(a, 1, &areas, &specs),
            Some(vec![(a, 11), (b, 9)])
        );
        assert_eq!(
            step_section(b, 1, &areas, &specs),
            Some(vec![(a, 9), (b, 11)])
        );
        assert_eq!(step_section(a, 1, &areas[..1], &specs[..1]), None);
    }

    #[test]
    fn stored_heights_grow_on_demand_and_default_to_zero() {
        let mut v = Vec::new();
        assert_eq!(stored_height(&v, 4), 0);
        store_height(&mut v, 2, 7);
        assert_eq!(v, vec![0, 0, 7]);
        assert_eq!(stored_height(&v, 2), 7);
    }
}
