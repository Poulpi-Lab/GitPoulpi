//! The column's own commands, each the keyboard twin of a mouse gesture: the width (the splitter), the
//! part the keys size and its width (a header boundary), moving it (dragging its header), fitting, showing
//! and hiding parts (the header's menu), the sideways scroll (the wheel). Every one returns the line the
//! status line shows.

use gitpoulpi_i18n::msg;
use std::rc::Rc;

use gitpoulpi_app::palette::vocab::commit_column::{Part, Side};
use gitpoulpi_i18n::msg::commit_column as m;
use gitpoulpi_i18n::msg::{log_draw, log_table};
use gpui_kit::{Context, Window};

use super::parts::column_of;
use super::{CommitColumn, MIN_WIDTH, PART_STEP, SCROLL_STEP, WIDTH_STEP};
use crate::commands::picker::{self, PickRow, Provider, RunFn};
use crate::panels::log::order;
use crate::prefs::{resolve_shown, scroll_layout, ColumnLayout, ColumnWidths};

/// The widest the column can be asked to be (the window keeps what it needs beside it).
const MAX_WIDTH: f32 = 2400.0;

impl CommitColumn {
    /// The widths drawn for the room there is, and the whole row's width when it scrolls sideways.
    pub(super) fn layout(&self) -> (ColumnLayout, Option<f32>) {
        let (layout, whole) = self.layout_base();
        let f = crate::zoom::live_factor();
        (layout.scaled(f), whole.map(|w| w * f))
    }

    /// The layout at 100 % zoom (what the widths hold) for the pane measured in screen pixels.
    pub(super) fn layout_base(&self) -> (ColumnLayout, Option<f32>) {
        let show = self.order.shown_sized();
        // The Changes part has its fixed width, as in the Log; the others share what is left.
        let changes = self.changes_width_base();
        let avail = (self.avail.get() / crate::zoom::live_factor() - changes).max(0.0);
        if self.manual {
            let (layout, whole) = scroll_layout(&self.widths, avail, &show);
            (layout, (whole > avail + 0.5).then_some(whole + changes))
        } else {
            (resolve_shown(&self.widths, avail, &show), None)
        }
    }

    /// The Changes part's width at 100 % zoom, 0 while it is hidden.
    fn changes_width_base(&self) -> f32 {
        if self.order.shown().contains(&order::LogColumn::Changes) {
            crate::panels::log::CHANGES_W
        } else {
            0.0
        }
    }

    fn max_scroll(&self) -> f32 {
        self.layout()
            .1
            .map_or(0.0, |w| (w - self.avail.get()).max(0.0))
    }

    /// The column `delta` pixels wider or narrower (the splitter's keyboard twin).
    pub fn resize(&mut self, delta: f32, cx: &mut Context<Self>) -> String {
        self.width = (self.width() + delta).clamp(MIN_WIDTH, MAX_WIDTH);
        cx.notify();
        msg::desktop::commit_column_width(
            msg::commit_column::TITLE.get(),
            self.width.round() as i64,
        )
    }

    /// The column back to its default width.
    pub fn reset_width(&mut self, cx: &mut Context<Self>) {
        self.width = 0.0;
        cx.notify();
    }

    pub fn widen(&mut self, cx: &mut Context<Self>) -> String {
        self.resize(WIDTH_STEP, cx)
    }

    pub fn narrow(&mut self, cx: &mut Context<Self>) -> String {
        self.resize(-WIDTH_STEP, cx)
    }

    /// Scrolls the rows sideways (the wheel's twin).
    pub fn scroll_h(&mut self, forward: bool, cx: &mut Context<Self>) -> String {
        let max = self.max_scroll();
        if max <= 0.0 {
            return m::NOTHING_TO_SCROLL.get().to_string();
        }
        let dx = if forward { SCROLL_STEP } else { -SCROLL_STEP };
        self.hscroll = (self.hscroll + dx).clamp(0.0, max);
        cx.notify();
        String::new()
    }

    /// The part the keys size: the picked one while it is shown, else the first shown.
    fn current_part(&mut self) -> order::LogColumn {
        if !self.order.shown().contains(&self.part) {
            self.part = self
                .order
                .step_pick(None, true)
                .unwrap_or(order::LogColumn::Message);
        }
        self.part
    }

    pub(super) fn part_width_line(&self, col: order::LogColumn) -> String {
        let (layout, _) = self.layout();
        let w = order::sized(col).map_or(layout.message_w, |c| layout.get(c));
        msg::desktop::column_width_px(
            order::title(col),
            (w / crate::zoom::live_factor()).round() as u32,
        )
    }

    /// `Tab`: the next shown part is the one the keys size.
    pub fn next_part(&mut self, cx: &mut Context<Self>) -> String {
        let now = self.current_part();
        self.part = self.order.step_pick(Some(now), true).unwrap_or(now);
        self.scroll_to_part();
        cx.notify();
        self.part_width_line(self.part)
    }

    /// Brings the part the keys size into view when the row scrolls sideways.
    fn scroll_to_part(&mut self) {
        let (layout, whole) = self.layout();
        let Some(whole) = whole else {
            return;
        };
        let (mut x, mut w) = (0.0, 0.0);
        for c in self.order.shown() {
            let cw = order::sized(c).map_or(layout.message_w, |s| layout.get(s));
            if c == self.part {
                w = cw;
                break;
            }
            x += cw;
        }
        let view = self.avail.get();
        let at = self.hscroll;
        let wanted = if x < at || w >= view {
            x
        } else if x + w > at + view {
            x + w - view
        } else {
            at
        };
        self.hscroll = wanted.clamp(0.0, (whole - view).max(0.0));
    }

    /// `<` / `>`: moves the part the keys size one place among the shown ones.
    pub fn move_part(&mut self, side: Side, cx: &mut Context<Self>) -> String {
        let col = self.current_part();
        let title = order::title(col);
        if !self.order.move_column(col, side) {
            return m::part_at_edge(title);
        }
        self.save_parts(cx);
        self.scroll_to_part();
        cx.notify();
        match side {
            Side::Left => m::part_moved_left(title),
            Side::Right => m::part_moved_right(title),
        }
    }

    /// `]` / `[`: the part the keys size wider or narrower (a header boundary's twin).
    pub fn resize_part(&mut self, wider: bool, cx: &mut Context<Self>) -> String {
        let col = self.current_part();
        let Some(sized) = order::sized(col) else {
            return log_table::COLUMN_FIT_MESSAGE.get().to_string();
        };
        // From what is drawn: a narrow column may be showing less than the preference.
        let now = self.layout_base().0.get(sized);
        let step = if wider { PART_STEP } else { -PART_STEP };
        self.widths.set(sized, now + step);
        self.manual = true;
        self.scroll_to_part();
        cx.notify();
        self.part_width_line(col)
    }

    /// `0`: every part back to its automatic width.
    pub fn reset_widths(&mut self, cx: &mut Context<Self>) -> String {
        self.widths = ColumnWidths::default();
        self.manual = false;
        self.hscroll = 0.0;
        cx.notify();
        m::WIDTHS_RESET.get().to_string()
    }

    /// `=`: the part the keys size fitted to its content (a double click on its boundary's twin).
    pub fn fit(&mut self, window: &Window, cx: &mut Context<Self>) -> String {
        let col = self.current_part();
        let Some(sized) = order::sized(col) else {
            return log_table::COLUMN_FIT_MESSAGE.get().to_string();
        };
        let w = self.log.read(cx).natural_width(sized, window, cx);
        self.widths.set(sized, w);
        self.manual = true;
        self.scroll_to_part();
        cx.notify();
        msg::desktop::column_fitted_px(order::title(col), self.widths.get(sized).round() as u32)
    }

    /// `+`: every shown part fitted to its content.
    pub fn fit_all(&mut self, window: &Window, cx: &mut Context<Self>) -> String {
        for col in self.order.shown_sized() {
            let w = self.log.read(cx).natural_width(col, window, cx);
            self.widths.set(col, w);
        }
        self.manual = true;
        cx.notify();
        log_table::COLUMNS_FITTED_ALL.get().to_string()
    }

    /// Shows or hides one part (the header menu's twin) and remembers it.
    pub fn toggle_shown(&mut self, part: Part, cx: &mut Context<Self>) -> String {
        let col = column_of(part);
        if !self.order.toggle(col) {
            return m::COLUMN_ALWAYS_SHOWN.get().to_string();
        }
        if self.order.hidden.contains(&self.part) {
            self.part = order::LogColumn::Message;
        }
        self.save_parts(cx);
        cx.notify();
        let title = order::title(col);
        if self.order.hidden.contains(&col) {
            m::column_hidden(title)
        } else {
            m::column_shown(title)
        }
    }

    /// Picks a part with the pointer (a click on its header name): the keys then size it.
    pub(super) fn pick(&mut self, col: order::LogColumn, cx: &mut Context<Self>) {
        self.part = col;
        cx.notify();
    }

    /// The rows of the header's menu: a check row per part, then fit and reset.
    fn chooser_rows(&self, me: gpui_kit::WeakEntity<CommitColumn>) -> Vec<PickRow> {
        let row = |label: String, mark: &str, run: RunFn| PickRow {
            label: label.into(),
            shortcut: mark.to_string().into(),
            reason: None,
            dim: false,
            rule_above: false,
            run,
        };
        let say = |text: String, cx: &mut gpui_kit::App| crate::commands::status::set(cx, text);
        let mut rows = Vec::new();
        for col in order::ALL {
            let part = part_of(col);
            let on = !self.order.hidden.contains(&col);
            let title = order::title(col);
            let label = if order::hideable(col) {
                title.to_string()
            } else {
                format!("{title} {}", log_draw::ALWAYS_SHOWN.get())
            };
            let who = me.clone();
            rows.push(row(
                label,
                if on { "[x]" } else { "[ ]" },
                Rc::new(move |window, cx| {
                    let text = who
                        .update(cx, |this, cx| {
                            let text = this.toggle_shown(part, cx);
                            // The checkboxes keep the chooser open.
                            this.open_chooser(window, cx);
                            text
                        })
                        .unwrap_or_default();
                    say(text, cx);
                }),
            ));
        }
        let who = me.clone();
        rows.push(row(
            log_draw::COLUMN_MENU_FIT_ALL.get().to_string(),
            "",
            Rc::new(move |window, cx| {
                let text = who
                    .update(cx, |this, cx| this.fit_all(window, cx))
                    .unwrap_or_default();
                say(text, cx);
            }),
        ));
        rows.push(row(
            log_draw::COLUMN_MENU_RESET.get().to_string(),
            "",
            Rc::new(move |_, cx| {
                let text = me
                    .update(cx, |this, cx| this.reset_widths(cx))
                    .unwrap_or_default();
                say(text, cx);
            }),
        ));
        rows
    }

    /// Opens the parts chooser (right-click the header, or the palette).
    pub fn open_chooser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let provider: Provider = Rc::new(move |query, cx| {
            let rows = me
                .upgrade()
                .map(|c| c.read(cx).chooser_rows(me.clone()))
                .unwrap_or_default();
            crate::commands::palette::filtered(rows, query)
        });
        let title = m::COLUMNS_MENU_TITLE.get();
        // After the update that asked: the list reads this column.
        window.defer(cx, move |window, cx| {
            picker::open(
                window,
                cx,
                crate::commands::palette::simple_texts(title, title),
                provider,
            );
        });
    }
}

/// The shared vocabulary's part of a Log column.
pub fn part_of(col: order::LogColumn) -> Part {
    use order::LogColumn as C;
    match col {
        C::Ref => Part::Refs,
        C::Graph => Part::Graph,
        C::Message => Part::Title,
        C::Author => Part::Author,
        C::Date => Part::Date,
        C::Changes => Part::Changes,
        C::Sha => Part::Sha,
    }
}
