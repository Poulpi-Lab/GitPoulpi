//! Moving the cursor while hits are lit (a find or the author filter is on): the arrows, the page keys,
//! Home and End go from hit to hit and never stop on a dimmed row, as in the terminal UI
//! (`step_among_hits`, `page_among_hits`); otherwise they move over every row, a page being the rows
//! on screen.

use gpui_kit::Context;

use super::LogPanel;
use crate::graph::ch;

/// Where an arrow key lands while hits are lit: the `count`-th hit from `selected` in the direction of
/// `delta`'s sign. `hits` are display rows, ascending. A selection on a dimmed row goes to the nearest
/// hit that way; fewer hits than `count` stop at the last one; none that way is `None`.
pub(super) fn step_among_hits(hits: &[usize], selected: usize, delta: isize) -> Option<usize> {
    let n = delta.unsigned_abs();
    if n == 0 || hits.is_empty() {
        return None;
    }
    if delta > 0 {
        let first = hits.partition_point(|&h| h <= selected);
        hits.get((first + n - 1).min(hits.len() - 1))
            .copied()
            .filter(|_| first < hits.len())
    } else {
        let before = hits.partition_point(|&h| h < selected);
        before
            .checked_sub(1)
            .map(|last| hits[last.saturating_sub(n - 1)])
    }
}

/// PageUp / PageDown over hits: the first hit at or past the row a plain page would reach (the last
/// hit when that is beyond them all), strictly beyond the selection.
pub(super) fn page_among_hits(hits: &[usize], selected: usize, delta: isize) -> Option<usize> {
    if delta > 0 {
        let target = selected.saturating_add(delta as usize);
        let at = hits.partition_point(|&h| h < target);
        let pick = hits.get(at).or(hits.last()).copied()?;
        (pick > selected).then_some(pick)
    } else {
        let target = selected.saturating_sub(delta.unsigned_abs());
        let at = hits.partition_point(|&h| h <= target);
        let pick = at
            .checked_sub(1)
            .map(|i| hits[i])
            .or(hits.first().copied())?;
        (pick < selected).then_some(pick)
    }
}

impl LogPanel {
    /// The rows on screen: what a page key moves by.
    pub fn page_rows(&self) -> usize {
        let h = self
            .scroll
            .0
            .borrow()
            .base_handle
            .bounds()
            .size
            .height
            .as_f32();
        if h < ch() {
            return 10;
        }
        ((h / ch()) as usize).max(1)
    }

    /// The lit rows while a find or the author filter is on.
    fn lit_rows(&self) -> Option<&[usize]> {
        (self.search.active() || self.author_filter_on()).then_some(self.search.matches.as_slice())
    }

    /// One row up or down (`rows` 1), or a page (`page`): over the lit rows while any are lit.
    pub(super) fn step_rows(&mut self, delta: isize, page: bool, cx: &mut Context<Self>) {
        // With the find bar open the arrows are the bar's: next and previous hit, wrapping.
        if !page && self.search.open && self.search.active() {
            return self.step_match(delta.signum(), cx);
        }
        let to = match self.lit_rows() {
            Some(hits) if page => page_among_hits(hits, self.selected, delta),
            Some(hits) => step_among_hits(hits, self.selected, delta),
            None => {
                let by = if page {
                    delta * self.page_rows() as isize
                } else {
                    delta
                };
                Some(self.selected.saturating_add_signed(by))
            }
        };
        if let Some(ix) = to {
            self.select(ix, cx);
        }
    }

    /// Home / End: the first or last row, or the first or last lit row.
    pub(super) fn jump_rows(&mut self, last: bool, cx: &mut Context<Self>) {
        let n = self.data.entry_count();
        let to = match self.lit_rows() {
            Some(hits) if last => hits.last().copied(),
            Some(hits) => hits.first().copied(),
            None if last => n.checked_sub(1),
            None => Some(0),
        };
        if let Some(ix) = to {
            self.select(ix, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_from_hit_to_hit() {
        let hits = [2, 5, 9];
        assert_eq!(step_among_hits(&hits, 2, 1), Some(5));
        assert_eq!(step_among_hits(&hits, 5, -1), Some(2));
        assert_eq!(step_among_hits(&hits, 3, 1), Some(5));
        assert_eq!(step_among_hits(&hits, 3, -1), Some(2));
        assert_eq!(step_among_hits(&hits, 9, 1), None);
        assert_eq!(step_among_hits(&hits, 2, -1), None);
        assert_eq!(step_among_hits(&[], 0, 1), None);
    }

    #[test]
    fn a_page_lands_on_the_first_hit_at_or_past_it() {
        let hits = [2, 5, 9, 30];
        assert_eq!(page_among_hits(&hits, 0, 10), Some(30));
        assert_eq!(page_among_hits(&hits, 2, 3), Some(5));
        assert_eq!(page_among_hits(&hits, 30, 10), None);
        assert_eq!(page_among_hits(&hits, 30, -10), Some(9));
        assert_eq!(page_among_hits(&hits, 2, -10), None);
    }
}
