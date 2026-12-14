//! The left pane's sections share its whole height, the usual sidebar of a desktop git client:
//!
//! - every open section with rows is a flexible part of the stack: the open ones split the height the folded
//!   ones (their header), the empty ones (header and a "(none)" line) and the lines between them leave, in
//!   proportion to their sizes, so nothing is left blank under the last one;
//! - a section's size is the one the user gave it (a drag on a line between sections, `Ctrl+N +` / `-`),
//!   else what its rows ask for up to a limit; so a fold or a taller window gives the others room in
//!   proportion, and a section never goes below its header and one row;
//! - a drag on the line between two sections grows the open one above and shrinks the open one below, the
//!   next ones taking their part when one is at its least ([`cascade`]); upwards the other way round. The
//!   total never changes.
//!
//! The layout itself is the toolkit's flex: each flexible section grows by its size from nothing
//! (`flex_basis` 0) and keeps its least height (`min_h`), so the sizes always add up to the pane. The
//! PULL REQUESTS and ISSUES lists (`panels::hosting`) take part through the [`Fitted`] map.

use std::collections::HashMap;

/// A section of the stack: one of the Refs pane's kinds or a hosting list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Refs(usize),
    Hosting(u8),
}

/// A flexible section's part of the pane this frame: its size (the flex weight, the whole section with its
/// header) and the least it keeps (its header and one row), in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    pub weight: f32,
    pub min: f32,
}

/// The flexible sections of this frame, shared by the Refs pane and its hosting lists. A section absent
/// from it is drawn at its own height (folded, or open with nothing in it).
pub type Fitted = std::rc::Rc<std::cell::RefCell<HashMap<Slot, Share>>>;

/// Where each section was last drawn, its whole height (a drag starts from what is on screen).
pub type Drawn = std::rc::Rc<std::cell::RefCell<HashMap<Slot, f32>>>;

/// The lines between the hosting lists, as the Refs pane sees them this frame: the stack item of the first
/// list, which lines can move space and which one is held. A press on one starts the Refs pane's drag.
#[derive(Default)]
pub struct Lines {
    pub first: usize,
    pub movable: Vec<bool>,
    pub held: Option<usize>,
    pub pane: Option<gpui_kit::WeakEntity<super::RefsPanel>>,
}

/// [`Lines`], shared with the hosting lists.
pub type SharedLines = std::rc::Rc<std::cell::RefCell<Lines>>;

/// The height of every section header, in pixels at 100 %.
pub const HEAD: f32 = 28.0;

/// The sizes after the line under flexible section `boundary` moved by `delta` pixels (down when positive).
/// Down: the section above grows by what the sections below give, the nearest first, each down to its
/// least; up: the section below grows by what the ones above give, the nearest first. What none can give
/// is not moved, so the total stays the same.
pub fn cascade(sizes: &[f32], mins: &[f32], boundary: usize, delta: f32) -> Vec<f32> {
    let n = sizes.len();
    let mut out = sizes.to_vec();
    if boundary + 1 >= n || delta == 0.0 {
        return out;
    }
    let (grow, givers): (usize, Vec<usize>) = if delta > 0.0 {
        (boundary, (boundary + 1..n).collect())
    } else {
        (boundary + 1, (0..=boundary).rev().collect())
    };
    let mut want = delta.abs();
    let mut taken = 0.0;
    for i in givers {
        let give = (out[i] - mins[i]).max(0.0).min(want);
        out[i] -= give;
        want -= give;
        taken += give;
        if want <= 0.0 {
            break;
        }
    }
    out[grow] += taken;
    out
}

/// The body rows a body `height` pixels tall shows whole, its bottom strip kept clear (at least one).
pub fn whole_rows(height: f32, row: f32, strip: f32) -> usize {
    (((height - strip) / row) + 1e-3).floor().max(1.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_down_grows_the_one_above_and_shrinks_the_next() {
        let out = cascade(&[100.0, 100.0, 100.0], &[50.0; 3], 0, 30.0);
        assert_eq!(out, vec![130.0, 70.0, 100.0]);
        assert_eq!(out.iter().sum::<f32>(), 300.0);
    }

    #[test]
    fn a_neighbour_at_its_least_passes_the_rest_to_the_next() {
        let out = cascade(&[100.0, 100.0, 100.0], &[50.0; 3], 0, 80.0);
        assert_eq!(out, vec![180.0, 50.0, 70.0]);
        // Up from the last line: the middle one gives first, then the first.
        let out = cascade(&[100.0, 100.0, 100.0], &[50.0; 3], 1, -80.0);
        assert_eq!(out, vec![70.0, 50.0, 180.0]);
    }

    #[test]
    fn nothing_left_to_give_stops_the_line_and_the_total_holds() {
        let out = cascade(&[100.0, 60.0, 55.0], &[50.0; 3], 0, 500.0);
        assert_eq!(out, vec![115.0, 50.0, 50.0]);
        assert_eq!(out.iter().sum::<f32>(), 215.0);
        assert_eq!(cascade(&[100.0], &[50.0], 0, 10.0), vec![100.0]);
    }

    #[test]
    fn whole_rows_keep_the_strip_and_never_go_below_one() {
        assert_eq!(whole_rows(8.0 + 24.0 * 5.0, 24.0, 8.0), 5);
        assert_eq!(whole_rows(8.0 + 24.0 * 5.0 + 23.0, 24.0, 8.0), 5);
        assert_eq!(whole_rows(10.0, 24.0, 8.0), 1);
    }
}
