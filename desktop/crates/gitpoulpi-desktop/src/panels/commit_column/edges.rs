//! The parts' boundaries, dragged with the pointer as in the terminal UI's commit column
//! (`commit_column::drag_boundary`, `column_resize`): a press on a boundary fixes every part where it is,
//! the drag sizes that one part and the row scrolls sideways instead of squeezing the others; a double
//! press fits the part to its content (the `=` key's twin).
//!
//! As in the Log (`panels/log/columns.rs`), a part left of Message holds its grab on its right edge, a part
//! right of it on its left edge, so Message takes up the change. `ui.column_resize` picks the grab:
//! `line` is a band over the header and the rows with a resting tick on the header, `header` is the next
//! part's first header cell only, filled while hovered or held.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, Context, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use super::CommitColumn;
use crate::panels::log::order::{self, LogColumn};
use crate::prefs::Col;
use crate::theme::Skin;
use crate::zoom::zpx;

/// A part's boundary held by the pointer.
#[derive(Clone, Copy, Debug)]
pub(super) struct EdgeDrag {
    pub(super) col: Col,
    /// The part the boundary sizes.
    pub(super) part: LogColumn,
    pub(super) start_x: f32,
    /// The part's width when pressed, in screen pixels.
    pub(super) start_w: f32,
    /// The grab is on the part's left edge: the part grows against the pointer.
    pub(super) left_edge: bool,
}

/// The header row's height (`paint.rs`).
pub(super) const HEADER_H: f32 = 26.0;

impl CommitColumn {
    /// Where each shown part starts in the row and how wide it is, in screen pixels.
    pub fn part_spans(&self) -> Vec<(LogColumn, f32, f32)> {
        let (layout, _) = self.layout();
        let mut x = 0.0;
        self.order
            .shown()
            .into_iter()
            .map(|c| {
                let w = match (order::sized(c), c) {
                    (Some(s), _) => layout.get(s),
                    (None, LogColumn::Changes) => crate::zoom::scale(crate::panels::log::CHANGES_W),
                    (None, _) => layout.message_w,
                };
                let at = x;
                x += w;
                (c, at, w)
            })
            .collect()
    }

    /// The width a part has now, at 100 % zoom (what the widths hold).
    pub fn part_width(&self, col: Col) -> f32 {
        self.layout_base().0.get(col)
    }

    /// Fixes every shown part at the width it is drawn at, so that moving one boundary moves nothing else
    /// (the terminal UI's `pin_widths`).
    fn pin_widths(&mut self) {
        let drawn = self.layout_base().0;
        for col in self.order.shown_sized() {
            self.widths.set(col, drawn.get(col));
        }
        self.manual = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn press_edge(
        &mut self,
        part: LogColumn,
        col: Col,
        left_edge: bool,
        x: f32,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.part = part;
        if clicks >= 2 {
            self.edge = None;
            let line = self.fit(window, cx);
            cx.emit(super::ColumnEvent::Say(line));
            return;
        }
        self.pin_widths();
        self.edge = Some(EdgeDrag {
            col,
            part,
            start_x: x,
            start_w: self.layout().0.get(col),
            left_edge,
        });
        cx.notify();
    }

    /// The pointer moved to window `x` while a boundary is held.
    pub(super) fn edge_moved(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.edge else {
            return;
        };
        let dx = x - drag.start_x;
        let signed = if drag.left_edge { -dx } else { dx };
        self.widths.set(
            drag.col,
            (drag.start_w + signed) / crate::zoom::live_factor(),
        );
        cx.notify();
    }

    /// The button went up: the part keeps its width.
    pub(super) fn edge_released(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.edge.take() {
            let line = self.part_width_line(drag.part);
            cx.emit(super::ColumnEvent::Say(line));
            cx.notify();
        }
    }

    /// Every sized part's grab, placed in the box that holds the header and the rows.
    pub(super) fn edge_grips(&self, skin: &Skin, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let header_mode = crate::prefs::PrefsStore::get(cx).ui().column_resize
            == gitpoulpi_config::ColumnResize::Header;
        let spans = self.part_spans();
        let message_at = spans.iter().position(|(c, ..)| *c == LogColumn::Message);
        spans
            .iter()
            .enumerate()
            .filter_map(|(i, (col, at, w))| {
                let sized = order::sized(*col)?;
                let left_edge = message_at.is_some_and(|m| i > m);
                let x = if left_edge { *at } else { at + w } - self.hscroll;
                Some(if header_mode {
                    self.header_grip(*col, sized, left_edge, x, skin, cx)
                } else {
                    self.line_grip(*col, sized, left_edge, x, skin, cx)
                })
            })
            .collect()
    }

    fn lit(&self, col: Col) -> bool {
        self.edge.is_some_and(|d| d.col == col) || self.hovered_edge == Some(col)
    }

    fn hover_listener(
        col: Col,
        me: WeakEntity<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        move |over, _, cx| {
            let _ = me.update(cx, |this, cx| {
                let now = if *over {
                    Some(col)
                } else {
                    this.hovered_edge.filter(|c| *c != col)
                };
                if this.hovered_edge != now {
                    this.hovered_edge = now;
                    cx.notify();
                }
            });
        }
    }

    fn press_listener(
        part: LogColumn,
        col: Col,
        left_edge: bool,
        me: WeakEntity<Self>,
    ) -> impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut App) + 'static {
        move |ev, window, cx| {
            let _ = me.update(cx, |this, cx| {
                this.press_edge(
                    part,
                    col,
                    left_edge,
                    ev.position.x.as_f32(),
                    ev.click_count,
                    window,
                    cx,
                )
            });
            cx.stop_propagation();
        }
    }

    /// `line`: the band over the header and the rows, lit while hovered or held; at rest a thin muted tick
    /// on the header row only.
    fn line_grip(
        &self,
        part: LogColumn,
        col: Col,
        left_edge: bool,
        x: f32,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lit = self.lit(col);
        let name = format!("commit-col-edge-{}", col as usize);
        let tick = format!("{name}-tick");
        let band = crate::util::splitter::grip(
            name,
            crate::util::splitter::Line::Vertical,
            lit,
            None,
            skin,
        )
        .when(!lit, |band| {
            band.child(
                div()
                    .debug_selector(move || tick.clone())
                    .absolute()
                    .top_0()
                    .h(zpx(HEADER_H))
                    .w(px(1.0))
                    .left(px(
                        (crate::zoom::scale(crate::util::splitter::GRIP) - 1.0) / 2.0
                    ))
                    .bg(skin.muted),
            )
        })
        .absolute()
        .top_0()
        .bottom_0()
        .h_auto()
        .left(px(x - crate::zoom::scale(crate::util::splitter::GRIP) / 2.0))
        .on_hover(Self::hover_listener(col, cx.entity().downgrade()))
        .on_mouse_down(
            MouseButton::Left,
            Self::press_listener(part, col, left_edge, cx.entity().downgrade()),
        );
        gpui_kit::deferred(band).with_priority(1).into_any_element()
    }

    /// `header`: one cell on the next part's first header cell, no resting mark, filled while hovered or
    /// held (the terminal UI's resize-strip block).
    fn header_grip(
        &self,
        part: LogColumn,
        col: Col,
        left_edge: bool,
        x: f32,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lit = self.lit(col);
        let name = format!("commit-col-edge-{}", col as usize);
        let cell = crate::zoom::scale(crate::util::splitter::GRIP);
        let grip = div()
            .id(gpui_kit::ElementId::Name(name.clone().into()))
            .debug_selector(move || name.clone())
            .absolute()
            .top_0()
            .h(zpx(HEADER_H))
            .w(px(cell))
            .left(px(x))
            .cursor_col_resize()
            .when(lit, |d| d.bg(skin.accent))
            .on_hover(Self::hover_listener(col, cx.entity().downgrade()))
            .on_mouse_down(
                MouseButton::Left,
                Self::press_listener(part, col, left_edge, cx.entity().downgrade()),
            );
        gpui_kit::deferred(grip).with_priority(1).into_any_element()
    }
}
