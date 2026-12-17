//! Painting the Activity Log and taking its keys, in the terminal UI's order (`activity_log::panel_paint`):
//! the title, the tabs, the Scope box, the toolbar of the tab (Git operations: Copy diagnostics; Application:
//! the Level box and the filter, the level toggles with their counts, the buttons), the list, the notice row
//! and the hint row. The keys are the terminal UI's (`panel::on_key`), so the hint line is true.

use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::{FrameFill as _, Movable as _};
use crate::zoom::zpx;
use gitpoulpi_i18n::msg::activity_log as m;
use gitpoulpi_log::Level;
use gpui_kit::base::actions::{Cancel, Confirm};
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, list, px, AnyElement, App, AppContext as _, Context, Entity, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::activity_log::{current, ActivityView, OpenLog, Popup};
use super::log_model::{entry_details, entry_header_parts, level_name, Levels, LogTab, Scope};
use super::widgets::{chip, tab_chip};
use crate::theme::Skin;
use crate::util::grab::Grab as _;
use crate::util::select_text;

/// How far one Left / Right press scrolls the lines sideways (the terminal UI scrolls 8 columns).
const HSTEP: f32 = 64.0;

/// The height of a one-line row (a header, an Application line, the buttons: the Copy and remedy buttons
/// need their 26 pixels), and the least height of a detail line (a long one wraps onto more).
const ROW_H: f32 = 26.0;
/// The left padding of an open entry's detail lines and buttons, under the header's words.
const DETAIL_INDENT: f32 = 40.0;
/// The width of a header's fold arrow and the blank after it (`\u{25B8} `), where the pointing hand shows.
const FOLD_ARROW_W: f32 = 12.0;

/// What one row of the list shows.
enum Row {
    /// A Git operations entry's header (its index).
    Header(usize),
    /// A detail line of an open entry (the entry's id, the text, muted when `true`): wrapped at the list's
    /// width, never scrolled sideways.
    Detail(u64, String, bool),
    /// An open entry's Copy button and its remedies.
    Buttons(usize),
    /// A line of the Application tab: its text, level and the record it belongs to.
    Line(String, Level, usize),
}

gpui_kit::actions!(gp_activity, [LogTabKey, LogBackTabKey]);

/// Tab and Shift+Tab in the Activity Log (they win over the framework's focus walk).
pub fn init_keys(cx: &mut gpui_kit::App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", LogTabKey, Some("GpActivity")),
        gpui_kit::KeyBinding::new("shift-tab", LogBackTabKey, Some("GpActivity")),
    ]);
}

impl Focusable for ActivityView {
    fn focus_handle(&self, _: &App) -> gpui_kit::FocusHandle {
        self.focus.clone()
    }
}

impl ActivityView {
    fn rows(&self) -> Vec<Row> {
        let sc = self.scoping();
        let mut rows = Vec::new();
        match self.tab {
            LogTab::Git => {
                for (i, e) in self.git.iter().enumerate() {
                    rows.push(Row::Header(i));
                    if !self.expanded.contains(&e.id) {
                        continue;
                    }
                    for (text, muted) in entry_details(e) {
                        rows.push(Row::Detail(e.id, text, muted));
                    }
                    rows.push(Row::Buttons(i));
                }
            }
            LogTab::App => {
                for (i, r) in self.app.iter().enumerate() {
                    rows.push(Row::Line(super::log_model::record_line(r, &sc), r.level, i));
                    for more in r.message.lines().skip(1) {
                        rows.push(Row::Line(format!("    {more}"), r.level, i));
                    }
                }
            }
        }
        rows
    }

    /// What identifies row `row` for the list: the same key means the same row with the same height.
    fn row_key(&self, row: &Row) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        match row {
            Row::Header(i) => (0u8, self.git[*i].id).hash(&mut h),
            Row::Detail(id, text, muted) => (1u8, id, text, muted).hash(&mut h),
            Row::Buttons(i) => (2u8, self.git[*i].id).hash(&mut h),
            Row::Line(text, level, _) => (3u8, text, *level as u8).hash(&mut h),
        }
        h.finish()
    }

    /// Tells the list which rows changed since it last heard, keeping the measured heights (and so the
    /// scroll) of the rows before and after the change. Another zoom measures every row again.
    pub(super) fn sync_rows(&mut self) {
        let rows = self.rows();
        self.sync_keys(&rows);
    }

    fn sync_keys(&mut self, rows: &[Row]) {
        let keys: Vec<u64> = rows.iter().map(|r| self.row_key(r)).collect();
        let zoom = crate::zoom::live_factor();
        if (zoom - self.measured_zoom).abs() > f32::EPSILON {
            self.measured_zoom = zoom;
            self.widest.set(0.0);
            self.scroll.reset(keys.len());
            self.row_keys = keys;
            return;
        }
        if keys == self.row_keys {
            return;
        }
        let old = &self.row_keys;
        let head = old.iter().zip(&keys).take_while(|(a, b)| a == b).count();
        let tail = old[head..]
            .iter()
            .rev()
            .zip(keys[head..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        // A list scrolled to its top stays there: the newest rows land on top and are what to see.
        let top = self.scroll.logical_scroll_top();
        let at_top = top.item_ix == 0 && top.offset_in_item <= gpui_kit::px(0.0);
        self.scroll
            .splice(head..old.len() - tail, keys.len() - head - tail);
        if at_top {
            self.scroll.scroll_to(gpui_kit::ListOffset::default());
        }
        self.row_keys = keys;
    }

    /// Escape: closes the open list; leaves the filter box; else closes the window.
    pub fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup.take().is_some() {
            cx.notify();
            return;
        }
        if self.filter.read(cx).focus_handle(cx).is_focused(window) {
            return self.focus_list(window, cx);
        }
        window.close_dialog(cx);
    }

    /// Enter: picks the open list's row, else opens an entry's details (Git operations) or shows the
    /// operation of the selected line (Application).
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, _, at)) = self.popup.as_ref() {
            let at = *at;
            return self.pick(at, cx);
        }
        if self.filter.read(cx).focus_handle(cx).is_focused(window) {
            return self.focus_list(window, cx);
        }
        match self.tab {
            LogTab::Git => self.toggle_entry(self.selected, cx),
            LogTab::App => self.show_operation(cx),
        }
    }

    /// Tab and Shift+Tab: the other tab, or out of the filter box.
    pub fn tab_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup.is_some() {
            return;
        }
        if self.filter.read(cx).focus_handle(cx).is_focused(window) {
            return self.focus_list(window, cx);
        }
        let next = match self.tab {
            LogTab::Git => LogTab::App,
            LogTab::App => LogTab::Git,
        };
        self.set_tab(next, cx);
    }

    /// A key typed in the panel (the filter box takes its own while it has the focus).
    pub fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        // A box's list, open, owns the keyboard.
        if self.popup.is_some() {
            match ks.key.as_str() {
                "up" => self.move_popup(-1, cx),
                "down" => self.move_popup(1, cx),
                "pageup" => self.move_popup(-8, cx),
                "pagedown" => self.move_popup(8, cx),
                "home" => self.move_popup(isize::MIN / 2, cx),
                "end" => self.move_popup(isize::MAX / 2, cx),
                "enter" => {
                    let at = self.popup.as_ref().map_or(0, |(_, _, at)| *at);
                    self.pick(at, cx);
                }
                "escape" => {
                    self.popup = None;
                    cx.notify();
                }
                _ => {}
            }
            return;
        }
        if ks.modifiers.control {
            if ks.key == "p" {
                window.defer(cx, crate::commands::palette::open);
            }
            return;
        }
        // The filter box has the focus: Escape, Enter and Tab leave it.
        if self.filter.read(cx).focus_handle(cx).is_focused(window) {
            if matches!(ks.key.as_str(), "escape" | "enter" | "tab") {
                self.focus_list(window, cx);
            }
            return;
        }
        match ks.key.as_str() {
            "left" => return self.scroll_by(-HSTEP, cx),
            "right" => return self.scroll_by(HSTEP, cx),
            "escape" | "q" => return window.close_dialog(cx),
            "tab" => {
                let next = match self.tab {
                    LogTab::Git => LogTab::App,
                    LogTab::App => LogTab::Git,
                };
                return self.set_tab(next, cx);
            }
            "d" => {
                let backend = self.backend.clone();
                return crate::commands::activity_ops::copy_diagnostics(&backend, window, cx);
            }
            "g" if self.tab != LogTab::Git => return self.set_tab(LogTab::Git, cx),
            "p" if self.tab != LogTab::App => return self.set_tab(LogTab::App, cx),
            "s" => return self.open_scope_list(cx),
            _ => {}
        }
        match self.tab {
            LogTab::Git => self.git_key(ks.key.as_str(), window, cx),
            LogTab::App => self.app_key(ks.key.as_str(), window, cx),
        }
    }

    fn git_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "up" | "k" => self.move_selection(-1, cx),
            "down" | "j" => self.move_selection(1, cx),
            "pageup" => self.move_selection(-5, cx),
            "pagedown" => self.move_selection(5, cx),
            "home" => {
                self.hscroll = 0.0;
                self.select(0, cx)
            }
            "end" => self.select(usize::MAX, cx),
            "enter" | "space" => self.toggle_entry(self.selected, cx),
            "c" => self.copy_entry(self.selected, cx),
            "r" => self.run_remedy(self.selected, 0, window, cx),
            "o" => self.run_remedy(self.selected, 1, window, cx),
            _ => {}
        }
    }

    fn app_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "up" | "k" => self.move_selection(-1, cx),
            "down" | "j" => self.move_selection(1, cx),
            "pageup" => self.move_selection(-8, cx),
            "pagedown" => self.move_selection(8, cx),
            "home" => {
                self.hscroll = 0.0;
                self.select(0, cx)
            }
            "end" => self.select(usize::MAX, cx),
            "enter" => self.show_operation(cx),
            "]" => self.step_problem(true, cx),
            "[" => self.step_problem(false, cx),
            "l" => self.open_level_list(cx),
            "/" => self.focus_filter(window, cx),
            "c" => self.copy_all(cx),
            "o" => self.open_folder(cx),
            "x" => self.ask_clear(cx),
            "1" => self.toggle_level(Level::Error, cx),
            "2" => self.toggle_level(Level::Warn, cx),
            "3" => self.toggle_level(Level::Info, cx),
            "4" => self.toggle_level(Level::Debug, cx),
            "5" => self.toggle_level(Level::Trace, cx),
            "a" => self.set_levels(Levels::all(), cx),
            "n" => self.set_levels(Levels::none(), cx),
            _ => {}
        }
    }

    /// A click on a line of the Application tab: selects it, and when it names a failure opens that
    /// operation's entry.
    pub fn click_app(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.select(ix, cx);
        if self.app.get(ix).is_some_and(|r| r.level <= Level::Warn) {
            self.show_operation(cx);
        }
    }

    /// Notes how wide one-line row `text` is laid out (its padding included): how far the rows may scroll
    /// sideways. `bold` is the byte range drawn in bold (a header's operation).
    fn note_width(
        &self,
        text: &str,
        bold: std::ops::Range<usize>,
        mono: bool,
        window: &mut Window,
    ) -> f32 {
        let mut font = window.text_style().font();
        if mono {
            font.family = crate::fonts::MONO_FAMILY.into();
        }
        let run = |len: usize, weight: gpui_kit::FontWeight| gpui_kit::TextRun {
            len,
            font: gpui_kit::Font {
                weight,
                ..font.clone()
            },
            color: gpui_kit::Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let normal = gpui_kit::FontWeight::NORMAL;
        let runs: Vec<_> = [
            run(bold.start, normal),
            run(bold.end - bold.start, gpui_kit::FontWeight::BOLD),
            run(text.len() - bold.end, normal),
        ]
        .into_iter()
        .filter(|r| r.len > 0)
        .collect();
        // `text_sm` at the window's rem (the zoom follows it).
        let rem = window.rem_size();
        let size = gpui_kit::rems(0.875).to_pixels(rem);
        let w = window
            .text_system()
            .shape_line(text.to_string().into(), size, &runs, None)
            .width
            .as_f32();
        // `px_3` on both sides, and a little room so the ellipsis goes once the end shows.
        let wide = w + 2.0 * gpui_kit::rems(0.75).to_pixels(rem).as_f32() + 2.0;
        if wide > self.widest.get() {
            self.widest.set(wide);
        }
        wide
    }

    /// The ellipsis at the right edge of a one-line row whose text runs past it (`wide`: the row's laid out
    /// width with its padding), on the row's own background, so the text under it stays one whole
    /// selectable run. `None` while the row fits, or before the list was laid out once.
    fn ellipsis(
        &self,
        ix: usize,
        wide: f32,
        selected: bool,
        color: gpui_kit::Hsla,
        skin: &Skin,
        cx: &App,
    ) -> Option<AnyElement> {
        use gpui_kit::component::ActiveTheme as _;
        let room = self.room;
        if room <= 0.0 || wide - self.hscroll <= room + 0.5 {
            return None;
        }
        let ground = if selected {
            skin.selection
        } else {
            *cx.theme().tokens.background
        };
        Some(
            div()
                .debug_selector(move || format!("activity-ellipsis-{ix}"))
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .flex()
                .items_center()
                .pl(zpx(4.0))
                .pr_3()
                .bg(ground)
                .group_hover(row_group(ix), |d| d.bg(skin.hover))
                .text_color(color)
                .child("\u{2026}")
                .into_any_element(),
        )
    }

    /// `badged`: the row wears the list's one `Ctrl+N` badge (the first entry shown, as in the terminal).
    fn render_row(
        &self,
        ix: usize,
        row: &Row,
        skin: &Skin,
        badged: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sc = self.scoping();
        match row {
            Row::Header(i) => {
                let i = *i;
                let e = &self.git[i];
                // The click names the entry, not its row: an operation landing on top before the next frame
                // moves the rows.
                let id = e.id;
                let open = self.expanded.contains(&e.id);
                let h = entry_header_parts(e, &sc);
                let (clock, title, args, rest) = (h.clock, h.title, h.args, h.rest);
                let dot = match e.level {
                    Level::Error => skin.danger,
                    Level::Warn => skin.warning,
                    _ => skin.success,
                };
                let (line, text, bold) =
                    header_text(ix, open, &clock, dot, &title, &args, &rest, skin);
                let wide = self.note_width(&text, bold, false, window);
                let selected = self.selected == i;
                let ellipsis = self.ellipsis(ix, wide, selected, skin.muted, skin, cx);
                h_flex()
                    .id(("activity-line", ix))
                    .debug_selector(move || format!("activity-header-{i}"))
                    .group(row_group(ix))
                    .relative()
                    .w_full()
                    .min_w_0()
                    .h(zpx(ROW_H))
                    .px_3()
                    .items_center()
                    .overflow_hidden()
                    .text_sm()
                    .when(self.selected == i, |d| d.bg(skin.selection))
                    .hover(|d| d.bg(skin.hover))
                    .child(
                        // One line, clipped at the row's edge (where the ellipsis goes) and scrolled
                        // sideways.
                        div()
                            .relative()
                            .flex_none()
                            .whitespace_nowrap()
                            .ml(px(-self.hscroll))
                            .child(line)
                            // The fold arrow is a control: the pointing hand over it, drawn over the
                            // text's I-beam (the newest painted shape wins). The rest of the line keeps
                            // the I-beam, and a drag from the arrow still selects.
                            .child(
                                div()
                                    .debug_selector(move || format!("activity-fold-{i}"))
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .h_full()
                                    .w(zpx(FOLD_ARROW_W))
                                    .point_hover(),
                            ),
                    )
                    .children(ellipsis)
                    .when(badged, |d| d.nav_spot())
                    // A drag over the words selects them: it is not a click (the terminal UI's rule).
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if select_text::dragged(window, cx) {
                            return;
                        }
                        if let Some(i) = this.git_index(id) {
                            this.toggle_entry(i, cx);
                        }
                    }))
                    .into_any_element()
            }
            // The whole line, wrapped at the list's width over as many lines as it needs (a word longer than
            // the width breaks where it reaches the edge), as the terminal UI wraps an entry's reason.
            Row::Detail(_, text, muted) => h_flex()
                .debug_selector(move || format!("activity-detail-{ix}"))
                .w_full()
                .min_h(zpx(ROW_H))
                .py(zpx(2.0))
                .pl(zpx(DETAIL_INDENT))
                .pr_3()
                .items_center()
                .text_sm()
                .text_color(if *muted { skin.muted } else { skin.text })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .child(select_text::line(text_id(ix), text.clone()).order(ix as u64)),
                )
                .into_any_element(),
            Row::Buttons(i) => {
                let i = *i;
                let id = self.git[i].id;
                let remedies = self.git[i].remedies();
                h_flex()
                    .h(zpx(ROW_H))
                    .pl(zpx(DETAIL_INDENT))
                    .gap_2()
                    .items_center()
                    .child(
                        chip(("activity-copy", i), m::COPY.get(), "", true, false, skin)
                            .debug_selector(move || format!("activity-copy-{i}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(i) = this.git_index(id) {
                                    this.copy_entry(i, cx);
                                }
                            })),
                    )
                    .children(remedies.into_iter().enumerate().map(|(nth, r)| {
                        chip(
                            ("activity-remedy", i * 8 + nth),
                            r.label(),
                            "",
                            true,
                            false,
                            skin,
                        )
                        .debug_selector(move || format!("activity-remedy-{i}-{nth}"))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                if let Some(i) = this.git_index(id) {
                                    this.run_remedy(i, nth, window, cx);
                                }
                            },
                        ))
                    }))
                    .into_any_element()
            }
            Row::Line(text, level, record) => {
                let record = *record;
                let color = match level {
                    Level::Error => skin.danger,
                    Level::Warn => skin.warning,
                    Level::Info => skin.text,
                    Level::Debug | Level::Trace => skin.muted,
                };
                let wide = self.note_width(text, 0..0, true, window);
                let ellipsis = self.ellipsis(ix, wide, self.selected == record, color, skin, cx);
                h_flex()
                    .id(("activity-line", ix))
                    .debug_selector(move || format!("activity-app-line-{ix}"))
                    .group(row_group(ix))
                    .relative()
                    .w_full()
                    .min_w_0()
                    .h(zpx(ROW_H))
                    .px_3()
                    .items_center()
                    .overflow_hidden()
                    .font_family(crate::fonts::MONO_FAMILY)
                    .text_sm()
                    .text_color(color)
                    .when(self.selected == record, |d| d.bg(skin.selection))
                    .hover(|d| d.bg(skin.hover))
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .ml(px(-self.hscroll))
                            .child(select_text::line(text_id(ix), text.clone()).order(ix as u64)),
                    )
                    .children(ellipsis)
                    .when(badged, |d| d.nav_spot())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !select_text::dragged(window, cx) {
                            this.click_app(record, cx)
                        }
                    }))
                    .into_any_element()
            }
        }
    }

    /// The box showing `text` that opens its list on a click.
    fn combo(
        &self,
        id: &'static str,
        text: String,
        width: f32,
        which: Popup,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        h_flex()
            .id(id)
            .debug_selector(move || id.to_string())
            .w(zpx(width))
            .h(zpx(26.0))
            .px_2()
            .items_center()
            .justify_between()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(skin.border)
            .text_sm()
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .child(div().truncate().child(SharedString::from(text)))
            .child(div().text_color(skin.muted).child("\u{25BE}"))
            .nav_spot()
            .on_click(cx.listener(move |this, _, _, cx| match which {
                Popup::Scope => this.open_scope_list(cx),
                Popup::Level => this.open_level_list(cx),
            }))
    }
}

impl Render for ActivityView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let tabs = h_flex()
            .gap_1()
            .child(
                tab_chip(
                    "log-tab-git",
                    m::TAB_GIT.get(),
                    self.tab == LogTab::Git,
                    &skin,
                )
                .debug_selector(|| "log-tab-git".into())
                .nav_spot()
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(LogTab::Git, cx))),
            )
            .child(
                tab_chip(
                    "log-tab-app",
                    m::TAB_APPLICATION.get(),
                    self.tab == LogTab::App,
                    &skin,
                )
                .debug_selector(|| "log-tab-app".into())
                .nav_spot()
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(LogTab::App, cx))),
            );
        let scope_row = h_flex()
            .px_3()
            .gap_2()
            .items_center()
            .child(
                div()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(m::SCOPE_LABEL.get()),
            )
            .child(self.combo(
                "log-scope",
                self.scope_text(),
                320.0,
                Popup::Scope,
                &skin,
                cx,
            ));
        let counts = self.counts();
        let toolbar: AnyElement = match self.tab {
            LogTab::Git => h_flex()
                .px_3()
                .gap_2()
                .child(
                    chip(
                        "log-diagnostics",
                        m::COPY_DIAGNOSTICS.get(),
                        "",
                        true,
                        false,
                        &skin,
                    )
                    .debug_selector(|| "log-diagnostics".into())
                    .nav_spot()
                    .on_click(cx.listener(|this, _, window, cx| {
                        let backend = this.backend.clone();
                        crate::commands::activity_ops::copy_diagnostics(&backend, window, cx);
                    })),
                )
                .into_any_element(),
            LogTab::App => {
                let toggles = h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(skin.muted)
                            .child(m::SHOW_LABEL.get()),
                    )
                    .children(Level::ALL.into_iter().enumerate().map(|(i, level)| {
                        let enabled = level <= self.view_level;
                        let on = enabled && self.levels.shows(level);
                        let text = if enabled {
                            format!(
                                "{} {} {}",
                                if on { "\u{2611}" } else { "\u{2610}" },
                                level_name(level),
                                counts[level as usize]
                            )
                        } else {
                            format!("\u{2610} {}", level_name(level))
                        };
                        chip(("log-level", i), text, "", enabled, false, &skin)
                            .debug_selector(move || format!("log-level-{i}"))
                            .nav_spot()
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_level(level, cx)),
                            )
                    }))
                    .child(
                        chip("log-all", m::SHOW_ALL.get(), "", true, false, &skin)
                            .debug_selector(|| "log-all".into())
                            .nav_spot()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.set_levels(Levels::all(), cx)),
                            ),
                    )
                    .child(
                        chip("log-none", m::SHOW_NONE.get(), "", true, false, &skin)
                            .debug_selector(|| "log-none".into())
                            .nav_spot()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.set_levels(Levels::none(), cx)),
                            ),
                    );
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .px_3()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(skin.muted)
                                    .child(m::LEVEL_LABEL.get()),
                            )
                            .child(self.combo(
                                "log-level-box",
                                level_name(self.view_level).to_string(),
                                140.0,
                                Popup::Level,
                                &skin,
                                cx,
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(skin.muted)
                                    .child(m::FILTER_LABEL.get()),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "log-filter".into())
                                    .w(zpx(240.0))
                                    .child(
                                        div()
                                            .child(Input::new(&self.filter).cleanable(true))
                                            .nav_spot(),
                                    ),
                            ),
                    )
                    .child(h_flex().px_3().child(toggles))
                    .child(
                        h_flex()
                            .px_3()
                            .gap_2()
                            .child(
                                chip("log-copy-all", m::COPY_ALL.get(), "", true, false, &skin)
                                    .debug_selector(|| "log-copy-all".into())
                                    .nav_spot()
                                    .on_click(cx.listener(|this, _, _, cx| this.copy_all(cx))),
                            )
                            .child(
                                chip("log-folder", m::OPEN_FOLDER.get(), "", true, false, &skin)
                                    .debug_selector(|| "log-folder".into())
                                    .nav_spot()
                                    .on_click(cx.listener(|this, _, _, cx| this.open_folder(cx))),
                            )
                            .child(
                                chip(
                                    "log-diagnostics",
                                    m::COPY_DIAGNOSTICS.get(),
                                    "",
                                    true,
                                    false,
                                    &skin,
                                )
                                .debug_selector(|| "log-diagnostics".into())
                                .nav_spot()
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        let backend = this.backend.clone();
                                        crate::commands::activity_ops::copy_diagnostics(
                                            &backend, window, cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                chip("log-clear", m::CLEAR_LOG.get(), "", true, false, &skin)
                                    .debug_selector(|| "log-clear".into())
                                    .nav_spot()
                                    .on_click(cx.listener(|this, _, _, cx| this.ask_clear(cx))),
                            ),
                    )
                    .into_any_element()
            }
        };
        let rows = self.rows();
        self.sync_keys(&rows);
        // The list's width as last laid out (its state is not to be read while it lays its rows out).
        self.room = self.scroll.viewport_bounds().size.width.as_f32();
        // A reveal asks again until its row shows whole (the rows on the way had no height yet).
        if let Some(r) = self.revealing.take() {
            let row = r.row;
            let view = self.scroll.viewport_bounds();
            // Every row from the top one down to it must have been laid out: a row on the way never
            // measured counts as no height, so the row looks in view until that one is laid out and
            // pushes it down past the bottom.
            let now = self.scroll.logical_scroll_top();
            let measured = (now.item_ix..row).all(|ix| self.scroll.bounds_for_item(ix).is_some());
            let shown = measured
                && self.scroll.bounds_for_item(row).is_some_and(|b| {
                    // A row never laid out has no height yet: not shown.
                    b.size.height > gpui_kit::px(0.0)
                        && b.top() >= view.top()
                        && b.bottom() <= view.bottom()
                });
            // The last ask moved the list: it is getting there, the count starts again.
            let left = if now != r.top {
                super::activity_log::REVEAL_FRAMES
            } else {
                r.left.saturating_sub(1)
            };
            if !shown && left > 0 && r.total > 0 && row < self.row_keys.len() {
                self.scroll.scroll_to_reveal_item(row);
                self.revealing = Some(super::activity_log::Revealing {
                    row,
                    left,
                    total: r.total - 1,
                    top: now,
                });
                window.request_animation_frame();
            }
        }
        let count = rows.len();
        let list: AnyElement = if count == 0 {
            div()
                .debug_selector(|| "activity-empty".into())
                .flex_1()
                .p_3()
                .text_sm()
                .text_color(skin.muted)
                .child(match self.tab {
                    LogTab::Git => m::GIT_EMPTY.get(),
                    LogTab::App => m::APP_EMPTY.get(),
                })
                .into_any_element()
        } else {
            let rows = std::rc::Rc::new(rows);
            // The `Ctrl+N` badge goes on the first entry shown: from the list's top row as it was last laid
            // out.
            let top = self.scroll.logical_scroll_top().item_ix;
            let first = (top..count).find(|ix| matches!(rows[*ix], Row::Header(_) | Row::Line(..)));
            let list = list(
                self.scroll.clone(),
                cx.processor(move |this, ix: usize, window, cx| {
                    let skin = cx.global::<Skin>().clone();
                    this.render_row(ix, &rows[ix], &skin, first == Some(ix), window, cx)
                }),
            )
            .size_full();
            // A sideways wheel or Shift + the wheel scrolls the lines sideways, as Left / Right do (the
            // terminal UI's `ScrollLeft` / `ScrollRight` over the panel).
            let me = cx.entity().downgrade();
            div()
                .debug_selector(|| "activity-lines".into())
                .relative()
                .flex_1()
                .min_h_0()
                .child(crate::util::side_wheel::catcher(move |dx, _, cx| {
                    // Taken even at the start: the list under it would turn it into a vertical scroll.
                    me.update(cx, |this, cx| this.scroll_by(-dx, cx)).is_ok()
                }))
                .child(list)
                .into_any_element()
        };
        // The notice row: what the last action said, else (Application) how the toggles work.
        let notice = self
            .note
            .clone()
            .or_else(|| (self.tab == LogTab::App).then(|| m::HINT_LEVELS.get().to_string()));
        let hint = match self.tab {
            LogTab::Git => m::HINT_GIT.get(),
            LogTab::App => m::HINT_APPLICATION.get(),
        };
        let popup = self.popup.clone().map(|(which, options, at)| {
            let top = match which {
                Popup::Scope => 96.0,
                Popup::Level => 128.0,
            };
            let list = v_flex()
                .id("log-popup")
                .debug_selector(|| "log-popup".into())
                .occlude()
                .absolute()
                .top(zpx(top))
                .left(match which {
                    Popup::Scope => zpx(68.0),
                    Popup::Level => zpx(68.0),
                })
                .w(zpx(340.0))
                .max_h(zpx(260.0))
                .overflow_y_scroll()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border_focused)
                .bg(skin.bg)
                .children(options.into_iter().enumerate().map(|(ix, (label, _))| {
                    div()
                        .id(("log-popup-row", ix))
                        .debug_selector(move || format!("log-popup-row-{ix}"))
                        .h(zpx(24.0))
                        .px_2()
                        .flex()
                        .items_center()
                        .text_sm()
                        .when(ix == at, |d| d.bg(skin.selection))
                        .hover(|d| d.bg(skin.hover))
                        .child(SharedString::from(label))
                        .on_click(cx.listener(move |this, _, _, cx| this.pick(ix, cx)))
                }));
            // Above everything of the dialog it is in (dialogs are deferred at 10 and up).
            gpui_kit::deferred(list).with_priority(gpui_kit::base::POPUP_PRIORITY)
        });
        v_flex()
            .key_context("GpActivity")
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            // Tab is the framework's focus walk unless the panel binds it: here it switches the tab (or
            // leaves the filter), like the terminal UI's.
            .on_action(cx.listener(|this, _: &LogTabKey, window, cx| this.tab_key(window, cx)))
            .on_action(cx.listener(|this, _: &LogBackTabKey, window, cx| this.tab_key(window, cx)))
            // The dialog binds Enter to its own "confirm": here it is the terminal UI's Enter.
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.enter(window, cx)))
            // Esc (the kit's Cancel) closes an open list, then leaves the filter, then closes the window.
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.escape(window, cx)))
            .relative()
            .w_full()
            .frame_body(zpx(600.0))
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "log-title".into())
                    .px_3()
                    .pt_2()
                    .pr(zpx(40.0))
                    .text_sm()
                    // The terminal UI's dialog title (`dialog_kit::panel`): the text colour, bold.
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.text)
                    .child(m::TITLE.get()),
            )
            .child(h_flex().px_2().child(tabs))
            .child(scope_row)
            .child(toolbar)
            .child(
                v_flex()
                    .debug_selector(|| "activity-list".into())
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(list),
            )
            .child(
                div()
                    .debug_selector(|| "log-notice".into())
                    .px_3()
                    .h(zpx(20.0))
                    .overflow_hidden()
                    .text_xs()
                    .text_color(skin.accent)
                    .child(SharedString::from(notice.unwrap_or_default())),
            )
            .child(
                div()
                    .debug_selector(|| "log-hint".into())
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(hint),
            )
            .children(popup)
    }
}

/// Shows the Activity Log on `tab` in a dialog; the open one is reused. `scope` `ThisRepo` means "where it
/// was opened from": the repository in front, or every repository from Home, Radar or Workspaces (the last explicit choice for
/// that entry point wins).
pub fn open(
    tab: LogTab,
    scope: Scope,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<ActivityView>> {
    // Home, Radar and Workspaces have no repository in front: "where it was opened from" is every one.
    let home = crate::app::tabs::shell_of(cx)
        .is_some_and(|s| !matches!(s.read(cx).active_tab(), crate::app::tabs::Which::Repo(_)));
    let scope = match scope {
        Scope::ThisRepo => remembered(cx, home)
            .filter(|r| !(home && *r == Scope::ThisRepo))
            .unwrap_or(if home { Scope::All } else { Scope::ThisRepo }),
        other => other,
    };
    if let Some(existing) = current(cx).filter(|_| window.has_active_dialog(cx)) {
        existing.update(cx, |v, cx| {
            v.set_tab(tab, cx);
            if v.scope != scope {
                v.scope = scope;
                v.refilter();
                cx.notify();
            }
        });
        return Some(existing);
    }
    let backend = shown_backend(cx)?;
    let view = cx.new(|cx| ActivityView::new(backend, tab, scope, home, window, cx));
    cx.set_global(OpenLog(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, window, cx| {
            let view = view.clone();
            dialog
                .close_button(true)
                .overlay_closable(true)
                .w(zpx(920.0))
                .p_0()
                .framed(
                    crate::movable::Frame::resizable("activity_log", 60, 14),
                    view.clone(),
                    window,
                    cx,
                )
        }
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus.clone();
        handle.focus(window, cx);
    });
    Some(view)
}

/// The last explicit scope choice for an entry point (`[repository tab, Home]`), for the session.
#[derive(Default)]
struct Remembered([Option<Scope>; 2]);
impl gpui_kit::Global for Remembered {}

/// The link whose feed the log shows: the repository in front, else the one Home keeps (a page with no
/// repository of its own).
pub(crate) fn shown_backend(cx: &App) -> Option<crate::daemon::Shared> {
    match crate::app::workspace_of(cx) {
        Some(ws) => Some(ws.read(cx).backend().clone()),
        None => crate::app::tabs::shell_of(cx).map(|s| s.read(cx).home().read(cx).backend.clone()),
    }
}

fn remembered(cx: &App, home: bool) -> Option<Scope> {
    cx.try_global::<Remembered>()
        .and_then(|r| r.0[usize::from(home)].clone())
}

/// An explicit choice in the Scope box: what this entry point opens on next time.
pub(super) fn remember(cx: &mut App, home: bool, scope: Scope) {
    if !cx.has_global::<Remembered>() {
        cx.set_global(Remembered::default());
    }
    cx.global_mut::<Remembered>().0[usize::from(home)] = Some(scope);
}

/// The hover group of list row `ix` (its ellipsis lights with it).
fn row_group(ix: usize) -> SharedString {
    format!("activity-row-{ix}").into()
}

/// The id of the selectable text of list row `ix` (tests drag over it).
pub fn text_id(ix: usize) -> String {
    format!("activity-text-{ix}")
}

/// A Git operations header as one selectable run, in the terminal UI's colours: the fold arrow and the
/// clock muted, the level dot, the operation in bold, its arguments and the rest muted. With the run come its
/// text and the byte range drawn in bold (for measuring it).
#[allow(clippy::too_many_arguments)]
fn header_text(
    ix: usize,
    open: bool,
    clock: &str,
    dot: gpui_kit::Hsla,
    title: &str,
    args: &str,
    rest: &str,
    skin: &Skin,
) -> (select_text::SelectLine, String, std::ops::Range<usize>) {
    let lead = format!("{} {clock}  ", if open { "\u{25BE}" } else { "\u{25B8}" });
    let bullet = "\u{25CF} ";
    let text = format!("{lead}{bullet}{title}{args}{rest}");
    let colour = |c: gpui_kit::Hsla| gpui_kit::HighlightStyle {
        color: Some(c),
        ..Default::default()
    };
    let a = lead.len();
    let b = a + bullet.len();
    let c = b + title.len();
    let mut runs = vec![(0..a, colour(skin.muted)), (a..b, colour(dot))];
    if c > b {
        runs.push((
            b..c,
            gpui_kit::HighlightStyle {
                font_weight: Some(gpui_kit::FontWeight::BOLD),
                ..Default::default()
            },
        ));
    }
    if text.len() > c {
        runs.push((c..text.len(), colour(skin.muted)));
    }
    let line = select_text::line(text_id(ix), text.clone())
        .order(ix as u64)
        .highlights(runs);
    (line, text, b..c)
}
