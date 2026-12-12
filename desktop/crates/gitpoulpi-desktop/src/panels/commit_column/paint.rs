//! Painting the commit column: its title row with the close cross, the parts' header, the Log's rows, the
//! scrollbar and the splitter on its right edge.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg::commit_column as m;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::{
    ColumnEvent, CommitColumn, Drag, Leave, OpenMenu, PageDown, PageUp, RowDown, RowEnd, RowHome,
    RowUp, CONTEXT, MIN_WIDTH,
};
use crate::panels::log::order;
use crate::theme::Skin;

impl CommitColumn {
    /// Moves the Log's selection (the column's keys are the Log's: Up and Down pick a commit). The
    /// column lists commits only, so a step skips the working changes and the stashes.
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.log.update(cx, |l, cx| {
            let rows = l.commit_rows();
            if rows.is_empty() {
                return;
            }
            let at = l.selected_row();
            let pos = rows.iter().position(|r| *r >= at).unwrap_or(rows.len() - 1);
            let pos = pos.saturating_add_signed(delta).min(rows.len() - 1);
            l.select(rows[pos], cx);
        });
    }

    fn jump(&mut self, last: bool, cx: &mut Context<Self>) {
        self.log.update(cx, |l, cx| {
            let rows = l.commit_rows();
            let ix = if last { rows.last() } else { rows.first() };
            if let Some(ix) = ix.copied() {
                l.select(ix, cx);
            }
        });
    }

    fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let (layout, whole) = self.layout();
        let shown = self.order.shown();
        let mut cells = h_flex().h_full().flex_none();
        for (i, col) in shown.iter().copied().enumerate() {
            let sized = order::sized(col);
            let picked = self.part == col;
            let (accent, hover) = (skin.accent, skin.hover);
            let label: SharedString = order::title(col).into();
            let cell = h_flex()
                .id(("commit-col-head", i))
                .h_full()
                .items_center()
                .px_2()
                .cursor_pointer()
                .font_weight(FontWeight::BOLD)
                .text_color(if picked { accent } else { skin.header_fg })
                .hover(move |s| s.bg(hover))
                .child(div().truncate().child(label))
                .when(picked, |d| d.border_b_2().border_color(accent));
            let cell = match sized {
                Some(c) => cell.w(px(layout.get(c))).flex_none(),
                None if col == order::LogColumn::Changes => cell
                    .w(px(crate::zoom::scale(crate::panels::log::CHANGES_W)))
                    .flex_none(),
                None => match whole {
                    Some(_) => cell.w(px(layout.message_w)).flex_none(),
                    None => cell.flex_1().min_w_0(),
                },
            };
            cells = cells.child(
                cell.on_click(cx.listener(move |this, _, _, cx| this.pick(col, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, window, cx| this.open_chooser(window, cx)),
                    ),
            );
        }
        let strip = match whole {
            Some(w) => cells.w(px(w)).ml(px(-self.hscroll)),
            None => cells.w_full(),
        };
        let avail = self.avail.clone();
        let me = cx.entity().downgrade();
        let probe = gpui_kit::canvas(
            move |bounds, _, cx| {
                let width = bounds.size.width.as_f32();
                if (avail.get() - width).abs() > 0.5 {
                    avail.set(width);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        h_flex()
            .relative()
            .flex_none()
            .h(zpx(super::edges::HEADER_H))
            .w_full()
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(skin.border)
            .child(probe)
            .child(strip)
    }

    fn title_row(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let hover = skin.hover;
        h_flex()
            .flex_none()
            .h(zpx(28.0))
            .px_2()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .child(div().flex_1().truncate().child(m::TITLE.get()))
            .child(
                div()
                    .id("commit-column-close")
                    .p(zpx(4.0))
                    .rounded(zpx(3.0))
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(
                        Icon::new(AssetIcon::Close)
                            .size(zpx(12.0))
                            .text_color(skin.muted),
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ColumnEvent::Close))),
            )
    }

    /// The splitter on the right edge: a drag widens or narrows the column.
    fn splitter(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width();
        crate::util::splitter::grip(
            "commit-column-splitter",
            crate::util::splitter::Line::Vertical,
            self.drag.is_some(),
            Some(skin.border),
            skin,
        )
        .absolute()
        .top_0()
        .right(zpx(-crate::util::splitter::GRIP / 2.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                this.drag = Some(Drag {
                    start_x: ev.position.x.as_f32(),
                    // Screen pixels: the width is kept at 100 %.
                    start_w: crate::zoom::scale(width),
                });
                cx.stop_propagation();
            }),
        )
    }

    /// The window-wide pointer listeners while the splitter or a part's boundary is held, so the drag
    /// follows the pointer off the column and ends wherever the button goes up. Listeners are registered
    /// while painting, so they live in a canvas.
    fn drag_tracker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let held = self.drag.is_some() || self.edge.is_some();
        gpui_kit::canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !held {
                    return;
                }
                let moving = entity.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    moving.update(cx, |this, cx| {
                        if ev.pressed_button != Some(MouseButton::Left) {
                            this.pointer_up(cx);
                            return;
                        }
                        let x = ev.position.x.as_f32();
                        if let Some(drag) = this.drag {
                            let w = drag.start_w + x - drag.start_x;
                            this.width = (w / crate::zoom::live_factor()).max(MIN_WIDTH);
                            cx.notify();
                        }
                        this.edge_moved(x, cx);
                    });
                });
                let up = entity.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        up.update(cx, |this, cx| this.pointer_up(cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    /// The button went up: the splitter or the boundary lets go.
    fn pointer_up(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
        self.edge_released(cx);
    }
}

impl Render for CommitColumn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        // The list is the commits: no row for the working changes nor for the stashes.
        let (commit_rows, selected) = {
            let log = self.log.read(cx);
            let rows = log.commit_rows();
            let at = log.selected_row();
            let pos = rows.iter().position(|r| *r == at);
            (rows, pos)
        };
        let rows_total = commit_rows.len();
        // The list follows the selection when it moved (a key, a click in the Log), not on every frame.
        if let Some(selected) = selected {
            if self.followed.get() != Some(selected) {
                self.followed.set(Some(selected));
                self.scroll
                    .scroll_to_item(selected, ScrollStrategy::Nearest);
            }
        }
        let (layout, whole) = self.layout();
        let content = whole.map(|w| (w, self.hscroll));
        let rows = self.log.read(cx).column_rows(
            self.log.downgrade(),
            layout,
            self.order.shown(),
            content,
            self.focus.clone(),
            cx,
        );
        let list = uniform_list(
            "commit-column-rows",
            rows_total,
            move |range, window, cx| {
                let (Some(first), Some(last)) = (
                    commit_rows.get(range.start).copied(),
                    commit_rows.get(range.end.saturating_sub(1)).copied(),
                ) else {
                    return Vec::new();
                };
                // The Log's rows of that span, less any stash row between two commits.
                let drawn = rows(first..last + 1, window, cx);
                (first..=last)
                    .zip(drawn)
                    .filter(|(ix, _)| commit_rows.binary_search(ix).is_ok())
                    .map(|(_, row)| row)
                    .collect()
            },
        )
        .size_full()
        .track_scroll(&self.scroll);
        let focused = self.focus.contains_focused(window, cx);
        v_flex()
            .id("commit-column")
            .relative()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &RowUp, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step(-n, cx)
            }))
            .on_action(cx.listener(|this, _: &RowDown, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step(n, cx)
            }))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step(-20 * n, cx)
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step(20 * n, cx)
            }))
            .on_action(cx.listener(|this, _: &RowHome, _, cx| this.jump(false, cx)))
            .on_action(cx.listener(|this, _: &RowEnd, _, cx| this.jump(true, cx)))
            .on_action(cx.listener(|_, _: &OpenMenu, _, cx| cx.emit(ColumnEvent::Menu)))
            .on_action(cx.listener(|_, _: &Leave, _, cx| cx.emit(ColumnEvent::Leave)))
            // No frame: the splitter's hairline on the right edge is the column's only line; the
            // keyboard is the focus frame over its edges (`util::focus_mark`).
            .child(self.title_row(&skin, cx))
            .child(
                // The header and the rows, with the parts' boundaries over both.
                v_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.header(&skin, cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(list)
                            .child(Scrollbar::vertical(&self.scroll)),
                    )
                    .children(self.edge_grips(&skin, cx)),
            )
            // Deferred: the half of its band past the edge is over the view beside the column, painted
            // later in the tree.
            .child(gpui_kit::deferred(self.splitter(&skin, cx)))
            .child(self.drag_tracker(cx))
            .when(focused, |d| {
                d.child(crate::util::focus_mark::frame("commit-column", &skin))
            })
            .children(self.log.read(cx).menu().cloned())
    }
}
