//! The diff's scrollbar handle: a stable content height.
//!
//! The list measures a row when it first paints it and guesses the rest, so the content height the stock
//! handle reports grows and shrinks while the pane scrolls: the thumb moves under the pointer and one drag
//! never reaches the last line. This handle scales every item to one fixed unit instead (the item count times
//! the line height), so the thumb size and position depend on the line count only, and the end of the track is
//! the end of the list (`scroll_to_end`, the one place that needs no measure).

use gpui_kit::component::scroll::ScrollbarHandle;
use gpui_kit::{point, px, Bounds, ListOffset, ListState, Pixels, Point, Size};

/// A [`ListState`] seen by the scrollbar as `unit` pixels per item.
#[derive(Clone)]
pub(super) struct StableScroll {
    list: ListState,
    unit: f32,
}

impl StableScroll {
    pub(super) fn new(list: &ListState, unit: f32) -> Self {
        Self {
            list: list.clone(),
            unit: unit.max(1.0),
        }
    }

    fn total(&self) -> f32 {
        self.list.item_count() as f32 * self.unit
    }

    fn max(&self) -> f32 {
        (self.total() - self.list.viewport_bounds().size.height.as_f32()).max(0.0)
    }

    /// Where the list is, in the stable unit.
    pub(super) fn position(&self) -> f32 {
        let top = self.list.logical_scroll_top();
        let within = top.offset_in_item.as_f32().clamp(0.0, self.unit);
        (top.item_ix as f32 * self.unit + within).min(self.max())
    }

    /// Moves the list to `y` in the stable unit; the end of the track is the end of the list.
    pub(super) fn go_to(&self, y: f32) {
        let y = y.clamp(0.0, self.max());
        if y >= self.max() - 0.5 {
            self.list.scroll_to_end();
            return;
        }
        let item = (y / self.unit).floor();
        self.list.scroll_to(ListOffset {
            item_ix: item as usize,
            offset_in_item: px(y - item * self.unit),
        });
    }
}

impl ScrollbarHandle for StableScroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.list.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        point(px(0.0), px(-self.position()))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.go_to(-offset.y.as_f32());
    }

    fn content_size(&self) -> Size<Pixels> {
        let viewport = self.list.viewport_bounds().size;
        Size {
            width: viewport.width,
            height: px(self.total().max(viewport.height.as_f32())),
        }
    }
}
