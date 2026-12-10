//! The overview ruler on the diff's vertical scrollbar, the terminal UI's (`scroll_marks.rs`): a tick per
//! changed row at its place in the file, and the cursor row, so where the changes are reads at a glance.
//! Both layouts have one (the terminal UI's has it in the whole file only): with only the hunks, the ticks
//! show where the changed lines fall among the hunks' rows, and the map is never missing.
//!
//! Purely visual: the strip takes no pointer events, so a press on a tick is a press on the scrollbar.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gitpoulpi_app::diff::RowChange;
use gpui_kit::{
    canvas, div, fill, point, px, size, AnyElement, Bounds, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _,
};

use super::rows::Rows;
use super::DiffPane;
use crate::theme::MinimapColors;
use crate::zoom::zpx;

/// What a tick stands for. Declaration order is paint priority, lowest first: when several land on one
/// cell of the track the last one wins (an addition and a deletion together read as a modification).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tick {
    Add,
    Del,
    Modified,
    Cursor,
}

/// Height of one cell of the track, in pixels (about a terminal row's share of a pixel track).
const CELL_PX: f32 = 3.0;
/// Width of the strip: the right half of the scrollbar, as the terminal UI's half block.
const STRIP_W: f32 = 6.0;

/// The changed rows as `(row, tick)`, kept while the rows do not change.
pub(super) type Cache = RefCell<Option<(Arc<Rows>, Rc<Vec<(usize, Tick)>>)>>;

/// The changed rows of `rows`.
fn changes(rows: &Rows) -> Vec<(usize, Tick)> {
    rows.meta
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let tick = match m.change {
                RowChange::None => return None,
                RowChange::Add => Tick::Add,
                RowChange::Del => Tick::Del,
                RowChange::Both => Tick::Modified,
            };
            Some((i, tick))
        })
        .collect()
}

/// The tick of each of `cells` cells of a track for `total` list items; `items` are `(item, tick)` pairs
/// (items past `total` are left out). The result is always `cells` long.
pub fn project(
    cells: usize,
    total: usize,
    items: impl IntoIterator<Item = (usize, Tick)>,
) -> Vec<Option<Tick>> {
    let mut out = vec![None; cells];
    if cells == 0 || total == 0 {
        return out;
    }
    for (item, tick) in items {
        if item >= total {
            continue;
        }
        let cell = (item * cells / total).min(cells - 1);
        out[cell] = Some(match out[cell] {
            Some(Tick::Add) if tick == Tick::Del => Tick::Modified,
            Some(Tick::Del) if tick == Tick::Add => Tick::Modified,
            Some(old) => old.max(tick),
            None => tick,
        });
    }
    out
}

impl DiffPane {
    /// Whether the ruler is drawn: rows built, in either layout.
    pub fn ruler_shown(&self) -> bool {
        !self.loading && !self.rows.lines.is_empty()
    }

    /// The rows the ruler marks, as `(row, tick)`: every changed row, then the cursor row.
    pub fn ruler_rows(&self) -> Vec<(usize, Tick)> {
        let mut marks = self.ruler_changes().as_ref().clone();
        marks.push((self.cursor, Tick::Cursor));
        marks
    }

    fn ruler_changes(&self) -> Rc<Vec<(usize, Tick)>> {
        let mut slot = self.ruler_cache.borrow_mut();
        match slot.as_ref() {
            Some((r, c)) if Arc::ptr_eq(r, &self.rows) => c.clone(),
            _ => {
                let c = Rc::new(changes(&self.rows));
                *slot = Some((self.rows.clone(), c.clone()));
                c
            }
        }
    }

    /// The strip over the right edge of the scrollbar.
    pub(super) fn ruler(&self, colors: MinimapColors) -> AnyElement {
        let total = self.item_count();
        let changes = self.ruler_changes();
        let cursor = self.item_of_row(self.cursor);
        let items: Vec<(usize, Tick)> = changes
            .iter()
            .map(|(row, t)| (self.item_of_row(*row), *t))
            .chain(Some((cursor, Tick::Cursor)))
            .collect();
        let strip = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let (x0, y0) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
                let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                let cells = (h / CELL_PX).floor().max(1.0) as usize;
                let cell_h = h / cells as f32;
                for (i, tick) in project(cells, total, items.iter().copied())
                    .into_iter()
                    .enumerate()
                {
                    let Some(tick) = tick else { continue };
                    let colour = match tick {
                        Tick::Add => colors.add,
                        Tick::Del => colors.del,
                        Tick::Modified => colors.modified,
                        Tick::Cursor => colors.cursor,
                    };
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(x0), px(y0 + i as f32 * cell_h)),
                            size(px(w), px(cell_h.max(2.0))),
                        ),
                        colour,
                    ));
                }
            },
        )
        .size_full();
        div()
            .debug_selector(|| "diff-ruler".to_string())
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(zpx(STRIP_W))
            .child(strip)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_land_proportionally_on_the_track() {
        let cells = project(10, 100, [(0, Tick::Add), (55, Tick::Del), (99, Tick::Add)]);
        assert_eq!(cells.len(), 10);
        assert_eq!(cells[0], Some(Tick::Add));
        assert_eq!(cells[5], Some(Tick::Del));
        assert_eq!(cells[9], Some(Tick::Add));
        assert_eq!(cells.iter().flatten().count(), 3);
    }

    #[test]
    fn the_cursor_wins_and_an_add_with_a_delete_is_a_modification() {
        let cells = project(
            4,
            8,
            [
                (0, Tick::Add),
                (1, Tick::Del),
                (3, Tick::Cursor),
                (2, Tick::Add),
            ],
        );
        assert_eq!(cells[0], Some(Tick::Modified));
        assert_eq!(cells[1], Some(Tick::Cursor));
        assert_eq!(project(0, 8, [(1, Tick::Add)]), Vec::<Option<Tick>>::new());
    }
}
