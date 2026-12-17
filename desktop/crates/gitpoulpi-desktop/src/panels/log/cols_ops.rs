//! The Log's columns by keyboard and menu: `Shift+C` picks a column; while one is picked `Tab` / `Shift+Tab`
//! change it, `<` / `>` move it, `[` / `]` size it, `=` fits it, `0` puts every width back and `s` switches
//! the layout; `Esc` or `Enter` leave. Each is the twin of a header gesture (click to pick, a boundary drag
//! to size, the right-click chooser for the rest). The order and the hidden columns are kept in
//! `desktop.toml` (`order.rs`), the widths per repository (`columns.rs`).

use gitpoulpi_i18n::msg;
use std::rc::Rc;

use gitpoulpi_app::palette::vocab::commit_column::Side;
use gitpoulpi_app::palette::vocab::log_table::LogColumnCmd;
use gitpoulpi_config::LogColumnsLayout;
use gitpoulpi_i18n::msg::{log_draw, log_table as m};
use gpui_kit::{Context, Window};

use super::order::{self, LogColumn};
use super::LogPanel;
use crate::commands::picker::{PickRow, RunFn};
use crate::prefs::PrefsStore;

/// What one `[` / `]` changes a width by, in pixels.
pub const KEY_STEP: f32 = 16.0;
/// What one `Shift+Left` / `Shift+Right` scrolls the columns by, in pixels.
pub const SCROLL_STEP: f32 = 64.0;

impl LogPanel {
    /// The column the keys act on, while one is picked.
    pub fn picked_column(&self) -> Option<LogColumn> {
        self.columns.picked
    }

    /// Picks `col` (or drops the pick) and brings it into view.
    pub fn pick_column(&mut self, col: Option<LogColumn>, cx: &mut Context<Self>) {
        self.columns.picked = col;
        if let Some(col) = col {
            self.show_column(col);
        }
        cx.notify();
    }

    /// Leaves the column pick (`Esc`, `Enter`).
    pub fn leave_column_pick(&mut self, cx: &mut Context<Self>) {
        if self.columns.picked.take().is_some() {
            cx.notify();
        }
    }

    /// Where `col` starts in the row and how wide it is.
    fn column_span(&self, col: LogColumn) -> Option<(f32, f32)> {
        self.columns
            .spans()
            .into_iter()
            .find(|(c, ..)| *c == col)
            .map(|(_, x, w)| (x, w))
    }

    /// Scrolls the `scroll` layout so `col` is fully in view (nothing in the `fit` layout).
    pub(super) fn show_column(&mut self, col: LogColumn) {
        if !self.columns.scrolling {
            return;
        }
        let Some((x, w)) = self.column_span(col) else {
            return;
        };
        let view = self.columns.measured();
        let at = self.columns.hscroll();
        let wanted = if x < at || w >= view {
            x
        } else if x + w > at + view {
            x + w - view
        } else {
            at
        };
        self.columns.set_hscroll(wanted);
    }

    /// Scrolls the columns sideways by `dx` pixels. `false` in the `fit` layout, where there is nothing to
    /// scroll.
    pub fn scroll_columns(&mut self, dx: f32, cx: &mut Context<Self>) -> bool {
        if !self.columns.scrolling {
            return false;
        }
        self.columns.set_hscroll(self.columns.hscroll() + dx);
        cx.notify();
        true
    }

    /// Writes the order and the hidden columns.
    pub(super) fn save_order(&self, cx: &mut Context<Self>) {
        let (order, hidden) = self.columns.order.names();
        PrefsStore::set_log_columns(cx, order, hidden);
    }

    /// Shows or hides `col`. Returns the status line.
    pub fn toggle_column(&mut self, col: LogColumn, cx: &mut Context<Self>) -> String {
        if !self.columns.order.toggle(col) {
            return log_draw::ALWAYS_SHOWN.get().to_string();
        }
        if self.columns.picked == Some(col) && self.columns.order.hidden.contains(&col) {
            self.columns.picked = None;
        }
        self.save_order(cx);
        cx.notify();
        let shown = !self.columns.order.hidden.contains(&col);
        if shown {
            msg::desktop::column_shown(order::title(col))
        } else {
            msg::desktop::column_hidden(order::title(col))
        }
    }

    /// Flips the `fit` and `scroll` layouts. Returns the status line.
    pub fn toggle_columns_layout(&mut self, cx: &mut Context<Self>) -> String {
        let next = if self.columns.scrolling {
            LogColumnsLayout::Fit
        } else {
            LogColumnsLayout::Scroll
        };
        PrefsStore::set_log_columns_layout(cx, next);
        self.columns.scrolling = next == LogColumnsLayout::Scroll;
        self.columns.set_hscroll(self.columns.hscroll());
        cx.notify();
        match next {
            LogColumnsLayout::Fit => m::LAYOUT_NOW_FIT.get().to_string(),
            LogColumnsLayout::Scroll => m::LAYOUT_NOW_SCROLL.get().to_string(),
        }
    }

    /// Runs a column command. Returns the status line (empty when there is nothing to say).
    pub fn column_cmd(
        &mut self,
        cmd: LogColumnCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> String {
        match cmd {
            LogColumnCmd::Chooser => {
                self.open_column_chooser(window, cx);
                return String::new();
            }
            LogColumnCmd::ScrollLeft | LogColumnCmd::ScrollRight => {
                let dx = if cmd == LogColumnCmd::ScrollLeft {
                    -SCROLL_STEP
                } else {
                    SCROLL_STEP
                };
                return if self.scroll_columns(dx, cx) {
                    String::new()
                } else {
                    m::COLUMNS_FIT_PANE.get().to_string()
                };
            }
            LogColumnCmd::ToggleLayout => return self.toggle_columns_layout(cx),
            LogColumnCmd::ResetWidth => {
                self.reset_widths(cx);
                return m::COLUMN_WIDTH_RESET.get().to_string();
            }
            LogColumnCmd::FitAllToContent => {
                self.fit_all(window, cx);
                return m::COLUMNS_FITTED_ALL.get().to_string();
            }
            _ => {}
        }
        let order = &self.columns.order;
        let current = self.columns.picked.filter(|c| order.shown().contains(c));
        let col = match cmd {
            LogColumnCmd::NextColumn => order.step_pick(current, true),
            LogColumnCmd::PrevColumn => order.step_pick(current, false),
            _ => current.or_else(|| order.step_pick(None, true)),
        };
        let Some(col) = col else {
            return String::new();
        };
        self.pick_column(Some(col), cx);
        let title = order::title(col);
        match cmd {
            LogColumnCmd::Pick | LogColumnCmd::NextColumn | LogColumnCmd::PrevColumn => {
                m::column_picked(title)
            }
            LogColumnCmd::Move(side) => {
                if self.columns.order.move_column(col, side) {
                    self.save_order(cx);
                    self.show_column(col);
                    cx.notify();
                    match side {
                        Side::Left => m::column_moved_left(title),
                        Side::Right => m::column_moved_right(title),
                    }
                } else {
                    m::column_at_edge(title)
                }
            }
            LogColumnCmd::Wider => self.resize_column(col, KEY_STEP, cx),
            LogColumnCmd::Narrower => self.resize_column(col, -KEY_STEP, cx),
            LogColumnCmd::FitToContent
                if order::sized(col).is_none() && !self.message_sized_here(col) =>
            {
                m::COLUMN_FIT_MESSAGE.get().to_string()
            }
            LogColumnCmd::FitToContent => self.fit_column(col, window, cx),
            _ => String::new(),
        }
    }

    /// `[` / `]`: the picked column `dx` pixels wider or narrower (the twin of dragging its boundary).
    fn resize_column(&mut self, col: LogColumn, dx: f32, cx: &mut Context<Self>) -> String {
        let Some(sized) = order::sized(col) else {
            // The `scroll` layout's Message has a width of its own (its edge's twin); the `fit` layout's
            // takes what the others leave.
            if self.message_sized_here(col) {
                let now = self.columns.layout_base().message_w;
                self.columns.widths.set_message(now + dx);
                self.persist_columns(cx);
                self.show_column(col);
                cx.notify();
                return msg::desktop::column_width_px(
                    order::title(col),
                    self.columns.widths.message_w.round() as u32,
                );
            }
            return m::COLUMN_FIT_MESSAGE.get().to_string();
        };
        // From what is drawn: a narrow window may be showing less than the preference.
        let now = self.columns.layout_base().get(sized);
        self.columns.widths.set(sized, now + dx);
        self.persist_columns(cx);
        self.show_column(col);
        cx.notify();
        msg::desktop::column_width_px(
            order::title(col),
            self.columns.widths.get(sized).round() as u32,
        )
    }

    /// Fits `col` to what it holds (the chooser's "Fit this column" row). Returns the status line.
    fn fit_column(&mut self, col: LogColumn, window: &Window, cx: &mut Context<Self>) -> String {
        let title = order::title(col);
        match order::sized(col) {
            Some(sized) => {
                self.fit(sized, window, cx);
                self.persist_columns(cx);
                self.show_column(col);
                cx.notify();
                msg::desktop::column_fitted_px(title, self.columns.widths.get(sized).round() as u32)
            }
            None if self.message_sized_here(col) => {
                self.fit_message(window, cx);
                self.persist_columns(cx);
                self.show_column(col);
                cx.notify();
                msg::desktop::column_fitted_px(title, self.columns.widths.message_w.round() as u32)
            }
            None if col == LogColumn::Message => m::COLUMN_FIT_MESSAGE.get().to_string(),
            None => String::new(),
        }
    }

    /// `col` is Message in the `scroll` layout, where it has a width of its own (dragged, stepped, fitted),
    /// as the terminal UI's scroll widths.
    fn message_sized_here(&self, col: LogColumn) -> bool {
        col == LogColumn::Message && self.columns.scrolling
    }

    /// The rows of the chooser, in the terminal UI's order: a check row per column (Message listed but
    /// fixed), a rule, the layout, the fit row of `target` (the column right-clicked or picked), fit all,
    /// reset.
    pub(super) fn chooser_rows(
        &self,
        me: gpui_kit::WeakEntity<LogPanel>,
        target: Option<LogColumn>,
    ) -> Vec<PickRow> {
        let row = |label: String, mark: String, rule_above: bool, run: RunFn| -> PickRow {
            PickRow {
                label: label.into(),
                shortcut: mark.into(),
                reason: None,
                dim: false,
                rule_above,
                run,
            }
        };
        let mut rows = Vec::new();
        for col in order::ALL {
            let on = !self.columns.order.hidden.contains(&col);
            let title = order::title(col);
            let label = if order::hideable(col) {
                title.to_string()
            } else {
                format!("{title} {}", log_draw::ALWAYS_SHOWN.get())
            };
            let who = me.clone();
            let mut r = row(
                label,
                if on { "[x]" } else { "[ ]" }.to_string(),
                false,
                Rc::new(move |window, cx| {
                    let _ = who.update(cx, |this, cx| {
                        let text = this.toggle_column(col, cx);
                        this.say(text, cx);
                        // The checkboxes keep the chooser open.
                        this.open_column_chooser_for(target, window, cx);
                    });
                }),
            );
            r.dim = !order::hideable(col);
            rows.push(r);
        }
        let who = me.clone();
        rows.push(row(
            log_draw::COLUMN_MENU_SCROLL.get().to_string(),
            if self.columns.scrolling { "[x]" } else { "[ ]" }.to_string(),
            true,
            Rc::new(move |window, cx| {
                let _ = who.update(cx, |this, cx| {
                    let text = this.toggle_columns_layout(cx);
                    this.say(text, cx);
                    this.open_column_chooser_for(target, window, cx);
                });
            }),
        ));
        if let Some(col) = target {
            let who = me.clone();
            let mut r = row(
                log_draw::column_menu_fit(order::title(col)),
                String::new(),
                false,
                Rc::new(move |window, cx| {
                    let _ = who.update(cx, |this, cx| {
                        let text = this.fit_column(col, window, cx);
                        this.say(text, cx);
                    });
                }),
            );
            // Message (outside the `scroll` layout) and Changes have no width of their own to fit: dimmed,
            // like the terminal UI's.
            if order::sized(col).is_none() && !self.message_sized_here(col) {
                r.dim = true;
                r.reason = (col == LogColumn::Message)
                    .then(|| m::COLUMN_FIT_MESSAGE.get().to_string().into());
            }
            rows.push(r);
        }
        let who = me.clone();
        rows.push(row(
            log_draw::COLUMN_MENU_FIT_ALL.get().to_string(),
            String::new(),
            false,
            Rc::new(move |window, cx| {
                let _ = who.update(cx, |this, cx| {
                    let text = this.column_cmd(LogColumnCmd::FitAllToContent, window, cx);
                    this.say(text, cx);
                });
            }),
        ));
        rows.push(row(
            log_draw::COLUMN_MENU_RESET.get().to_string(),
            String::new(),
            false,
            Rc::new(move |window, cx| {
                let _ = me.update(cx, |this, cx| {
                    let text = this.column_cmd(LogColumnCmd::ResetWidth, window, cx);
                    this.say(text, cx);
                });
            }),
        ));
        rows
    }

    /// Opens the columns chooser (the palette, the keys): its fit row acts on the picked column.
    pub fn open_column_chooser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.columns.picked;
        self.open_column_chooser_for(target, window, cx);
    }

    /// Opens the columns chooser; `target` is the column its fit row acts on (the one right-clicked).
    pub fn open_column_chooser_for(
        &mut self,
        target: Option<LogColumn>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_chooser(target, window, cx);
    }
}
