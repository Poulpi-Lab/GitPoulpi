//! A combobox's list hanging from its field: the terminal UI's `Combo` popup (`combo.rs`) for the fields
//! that live in the window's chrome and panes (the toolbar's profile field, the tab bar's workspace chip,
//! the Refs pane's hosting provider and filter fields).
//!
//! The list opens under its field, or above it when the room below is too short (the terminal UI's
//! `render_popup` rule); the choice in force is marked `✓`, a row may carry a colour swatch, the highlighted
//! row is banded. Up / Down move, Enter picks, Esc and Tab close, a click away closes; a list longer than
//! [`SEARCH_ABOVE`] rows gets a search line that typing fills.
//!
//! A list that takes a typed value ([`ComboPopup::with_custom`], the terminal UI's `allow_custom`: the
//! hosting sections' repository) always has the search line, which says "type your own value" while
//! empty; typed text no row holds adds a last row `Use "text"` that picks it. While its rows are still
//! loading and there are none, the list says so.
//!
//! The owner keeps the [`ComboPopup`] entity, subscribes to its [`ComboEvent`] and draws [`overlay`].

use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    anchored, deferred, div, AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Point, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::theme::Skin;
use crate::zoom::zpx;

/// A list longer than this gets a search line (the terminal UI's combobox).
pub const SEARCH_ABOVE: usize = 7;

/// The height of one row, in logical pixels (zoomed).
const ROW_H: f32 = 22.0;

/// Rows the list shows at once; a longer one scrolls (wheel, and the highlight is kept in view).
pub const MAX_ROWS: usize = 12;

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct ComboRow {
    pub label: String,
    pub value: String,
    /// The choice in force (marked `✓`).
    pub current: bool,
    /// A colour chip before the label (a workspace's colour).
    pub swatch: Option<Hsla>,
}

impl ComboRow {
    pub fn new(label: impl Into<String>, value: impl Into<String>, current: bool) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            current,
            swatch: None,
        }
    }

    pub fn with_swatch(mut self, swatch: Hsla) -> Self {
        self.swatch = Some(swatch);
        self
    }
}

/// What the list tells its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComboEvent {
    /// A row was picked (its value); the list is done.
    Picked(String),
    /// Closed without a choice.
    Closed,
}

/// The room above and under a menu's rows (the ref, commit, file and pane menus, the menu bar's menus).
pub const MENU_PAD_Y: f32 = 4.0;

/// An open list.
pub struct ComboPopup {
    rows: Vec<ComboRow>,
    /// The highlighted row, as an index into `shown()`.
    cursor: usize,
    filter: String,
    /// Where the field was drawn: the list hangs from it.
    field: Bounds<Pixels>,
    focus: FocusHandle,
    /// The list's selector prefix: `{prefix}-list`, `{prefix}-row-{n}`.
    prefix: &'static str,
    /// A typed value no row holds may be picked.
    custom: bool,
    /// The rows are still coming.
    loading: bool,
    /// The rows' own scroll.
    scroll: gpui_kit::ScrollHandle,
    /// The highlight the rows were last scrolled to.
    scrolled_to: std::cell::Cell<Option<usize>>,
    /// The room under the last row, as a menu has (`with_menu_pad`).
    menu_pad: bool,
}

impl EventEmitter<ComboEvent> for ComboPopup {}

/// The list opened last (for tests: it is open while the entity lives).
struct Current(gpui_kit::WeakEntity<ComboPopup>);
impl gpui_kit::Global for Current {}

/// The open list, if any.
pub fn current(cx: &App) -> Option<Entity<ComboPopup>> {
    cx.try_global::<Current>().and_then(|c| c.0.upgrade())
}

impl Focusable for ComboPopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ComboPopup {
    pub fn new(
        rows: Vec<ComboRow>,
        field: Bounds<Pixels>,
        prefix: &'static str,
        cx: &mut Context<Self>,
    ) -> Self {
        let cursor = rows.iter().position(|r| r.current).unwrap_or(0);
        let me = cx.weak_entity();
        cx.set_global(Current(me));
        Self {
            rows,
            cursor,
            filter: String::new(),
            field,
            focus: cx.focus_handle(),
            prefix,
            custom: false,
            loading: false,
            scroll: gpui_kit::ScrollHandle::new(),
            scrolled_to: std::cell::Cell::new(None),
            menu_pad: false,
        }
    }

    /// The list is a menu (the "Open in" list): the menus' room under its last row (`MENU_PAD_Y`), so that
    /// row does not touch the edge.
    pub fn with_menu_pad(mut self) -> Self {
        self.menu_pad = true;
        self
    }

    /// The highlight starts on the row whose value is `value` (a list with no `✓` row, such as the "Open in"
    /// list, which starts on its last-used or default entry).
    pub fn with_cursor_on(mut self, value: &str) -> Self {
        if let Some(i) = self.rows.iter().position(|r| r.value == value) {
            self.cursor = i;
        }
        self
    }

    /// The list takes a typed value too.
    pub fn with_custom(mut self) -> Self {
        self.custom = true;
        self
    }

    /// New rows (a list that finished loading); `loading` while more are coming.
    pub fn set_rows(&mut self, rows: Vec<ComboRow>, loading: bool, cx: &mut Context<Self>) {
        if self.rows != rows || self.loading != loading {
            self.rows = rows;
            self.loading = loading;
            self.cursor = self.cursor.min(self.total().saturating_sub(1));
            cx.notify();
        }
    }

    /// The typed text the `Use "text"` row offers: a custom list, something typed, and no row with that
    /// label or value (the terminal UI's `custom_row`).
    pub fn custom_row(&self) -> Option<String> {
        let q = self.filter.trim();
        (self.custom
            && !q.is_empty()
            && !self
                .rows
                .iter()
                .any(|r| r.label.eq_ignore_ascii_case(q) || r.value.eq_ignore_ascii_case(q)))
        .then(|| q.to_string())
    }

    /// The rows drawn: the ones the search keeps and the `Use "text"` row.
    fn total(&self) -> usize {
        self.shown().len() + usize::from(self.custom_row().is_some())
    }

    /// The rows, in order.
    pub fn rows(&self) -> &[ComboRow] {
        &self.rows
    }

    /// The highlighted row's value.
    pub fn highlighted(&self) -> Option<&str> {
        let shown = self.shown();
        shown
            .get(self.cursor)
            .and_then(|i| self.rows.get(*i))
            .map(|r| r.value.as_str())
    }

    /// The selector prefix of the list and its rows (`{prefix}-row-{n}`).
    pub fn prefix(&self) -> &'static str {
        self.prefix
    }

    /// The field the list hangs from.
    pub fn field(&self) -> Bounds<Pixels> {
        self.field
    }

    /// Whether the list has a search line.
    pub fn searchable(&self) -> bool {
        self.custom || self.rows.len() > SEARCH_ABOVE
    }

    /// The rows the search keeps (substring of the label, any case), as indexes into `rows`.
    fn shown(&self) -> Vec<usize> {
        let q = self.filter.trim().to_lowercase();
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, r)| q.is_empty() || r.label.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    fn pick_at(&mut self, shown_ix: usize, cx: &mut Context<Self>) {
        let shown = self.shown();
        if let Some(row) = shown.get(shown_ix).and_then(|i| self.rows.get(*i)) {
            cx.emit(ComboEvent::Picked(row.value.clone()));
        } else if shown_ix == shown.len() {
            if let Some(text) = self.custom_row() {
                cx.emit(ComboEvent::Picked(text));
            }
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.keystroke(&ev.keystroke, cx) {
            cx.stop_propagation();
        }
    }

    /// A key while the list has the keyboard; `true` when the list used it. The keystroke interceptor
    /// calls this first ([`on_keystroke`]): the panes' own bindings (Refs' `h` / `j` / `k` / `l`, the
    /// hosting rows' Up / Down / Enter) would otherwise take the key before the list sees it.
    fn keystroke(&mut self, ks: &gpui_kit::Keystroke, cx: &mut Context<Self>) -> bool {
        let ctrl = ks.modifiers.control;
        if ks.modifiers.alt || ks.modifiers.platform {
            return false;
        }
        let n = self.total();
        let last = n.saturating_sub(1);
        match ks.key.as_str() {
            "escape" | "tab" => {
                cx.emit(ComboEvent::Closed);
                return true;
            }
            "enter" => {
                self.pick_at(self.cursor, cx);
                return true;
            }
            "down" => self.cursor = (self.cursor + 1).min(last),
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "n" | "j" if ctrl => self.cursor = (self.cursor + 1).min(last),
            "p" | "k" if ctrl => self.cursor = self.cursor.saturating_sub(1),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "pageup" => self.cursor = self.cursor.saturating_sub(SEARCH_ABOVE),
            "pagedown" => self.cursor = (self.cursor + SEARCH_ABOVE).min(last),
            "backspace" if self.searchable() => {
                self.filter.pop();
                self.cursor = 0;
            }
            "u" if ctrl && self.searchable() => {
                self.filter.clear();
                self.cursor = 0;
            }
            _ if !ctrl && self.searchable() => {
                let typed = ks.key_char.as_deref().unwrap_or("");
                if typed.is_empty() || typed.chars().any(char::is_control) {
                    return false;
                }
                self.filter.push_str(typed);
                self.cursor = 0;
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// The list's height: its rows, the search line and the border.
    fn height(&self) -> Pixels {
        let rows = self.total().clamp(1, MAX_ROWS) + usize::from(self.searchable());
        zpx(ROW_H * rows as f32 + 2.0)
    }

    /// Where the list goes: under the field when the window has room below it, else above it (the
    /// terminal UI's rule), its left edge on the field's.
    fn placement(&self, window: &Window) -> (Point<Pixels>, gpui_kit::Anchor) {
        let below = self.field.bottom_left();
        let room_below = window.viewport_size().height - below.y;
        if self.height() <= room_below || room_below >= self.field.origin.y {
            (below, gpui_kit::Anchor::TopLeft)
        } else {
            (self.field.origin, gpui_kit::Anchor::BottomLeft)
        }
    }
}

/// The key context of an open list (with `GpMenu`, which keeps the global keys out of the way).
pub const CONTEXT: &str = "GpMenuCombo";

/// The keystroke interceptor's turn: a key while an open list has the keyboard goes to the list first.
pub fn on_keystroke(event: &gpui_kit::KeystrokeEvent, cx: &mut App) -> bool {
    if !event.context_stack.iter().any(|c| c.contains(CONTEXT)) {
        return false;
    }
    let Some(view) = current(cx) else {
        return false;
    };
    view.update(cx, |v, cx| v.keystroke(&event.keystroke, cx))
}

/// The open list drawn over the window, hanging from its field.
pub fn overlay(view: &Entity<ComboPopup>, window: &Window, cx: &App) -> AnyElement {
    overlay_at(view, 3, window, cx)
}

/// The open list of a field inside a dialog: drawn over the dialog's layer, which paints above the
/// window's own lists.
pub fn overlay_in_dialog(view: &Entity<ComboPopup>, window: &Window, cx: &App) -> AnyElement {
    overlay_at(view, gpui_kit::base::POPUP_PRIORITY, window, cx)
}

fn overlay_at(view: &Entity<ComboPopup>, priority: usize, window: &Window, cx: &App) -> AnyElement {
    let (at, corner) = view.read(cx).placement(window);
    deferred(
        anchored()
            .position(at)
            .anchor(corner)
            .snap_to_window_with_margin(zpx(2.0))
            .child(div().occlude().child(view.clone())),
    )
    .with_priority(priority)
    .into_any_element()
}

impl Render for ComboPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let prefix = self.prefix;
        let me = cx.entity().downgrade();
        let row_h = zpx(ROW_H);
        let shown = self.shown();
        let mut list = v_flex()
            .id(SharedString::from(format!("{prefix}-list")))
            .debug_selector(move || format!("{prefix}-list"))
            // `GpMenu`: the global keys stay out of the way while the list has the keyboard (the
            // interceptor's `in_popup` looks for that identifier, so a letter typed into the search is
            // not a shortcut), and no tooltip is drawn over it (`util::tip`).
            .key_context("GpMenu GpMenuCombo")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(ComboEvent::Closed)))
            .min_w(self.field.size.width.max(zpx(120.0)))
            .max_w(zpx(460.0))
            .max_h(window.viewport_size().height - zpx(4.0))
            .bg(skin.side_bg)
            .border_1()
            .border_color(skin.accent)
            .text_sm()
            .text_color(skin.text)
            .when(self.menu_pad, |d| d.pb(zpx(MENU_PAD_Y)));
        if self.searchable() {
            let hint = if self.custom {
                gitpoulpi_i18n::msg::combo::TYPE_TO_USE_OWN.get()
            } else {
                gitpoulpi_i18n::msg::combo::TYPE_TO_SEARCH.get()
            };
            let search = crate::util::caret::search_line(
                SharedString::from(format!("{prefix}-search")),
                &self.focus,
                &self.filter,
                hint,
                &skin,
            );
            list = list.child(
                div()
                    .debug_selector(move || format!("{prefix}-search"))
                    .h(row_h)
                    .flex_none()
                    .px(zpx(6.0))
                    .flex()
                    .items_center()
                    .bg(skin.input_bg)
                    .child(search),
            );
        }
        let custom = self.custom_row();
        if self.scrolled_to.get() != Some(self.cursor) {
            self.scrolled_to.set(Some(self.cursor));
            self.scroll.scroll_to_item(self.cursor);
        }
        let mut body = v_flex()
            .id(SharedString::from(format!("{prefix}-rows")))
            .debug_selector(move || format!("{prefix}-rows"))
            .max_h(zpx(ROW_H * MAX_ROWS as f32))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        if shown.is_empty() && custom.is_none() {
            let (text, color) = if self.loading {
                (gitpoulpi_i18n::msg::combo::LOADING.get(), skin.muted)
            } else {
                (gitpoulpi_i18n::msg::combo::NO_MATCH.get(), skin.disabled)
            };
            body = body.child(
                div()
                    .h(row_h)
                    .px(zpx(6.0))
                    .flex()
                    .items_center()
                    .text_color(color)
                    .child(text),
            );
        }
        let labels = shown
            .into_iter()
            .map(|i| {
                let row = &self.rows[i];
                (row.label.clone(), row.current, row.swatch)
            })
            .chain(custom.map(|text| (gitpoulpi_i18n::msg::combo::use_value(text), false, None)));
        for (n, (label, current, swatch)) in labels.enumerate() {
            let mark = if current { "\u{2713}" } else { "" };
            let me = me.clone();
            let (sel, hover) = (skin.selection, skin.hover);
            let highlighted = n == self.cursor;
            body = body.child(
                div()
                    .id(SharedString::from(format!("{prefix}-row-{n}")))
                    .debug_selector(move || format!("{prefix}-row-{n}"))
                    .h(row_h)
                    .flex_none()
                    .px(zpx(6.0))
                    .flex()
                    .gap(zpx(6.0))
                    .items_center()
                    .whitespace_nowrap()
                    .when(highlighted, |d| {
                        d.bg(sel).font_weight(gpui_kit::FontWeight::BOLD)
                    })
                    .hover(move |d| d.bg(hover))
                    .child(div().w(zpx(12.0)).flex_none().child(mark))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(label)),
                    )
                    // The colour chip ends the row (the terminal UI's two-cell swatch).
                    .when_some(swatch, |d, color| {
                        d.child(div().flex_none().w(zpx(16.0)).h(zpx(14.0)).bg(color))
                    })
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |v, cx| v.pick_at(n, cx));
                    }),
            );
        }
        list.child(body)
    }
}

/// An open list and its subscription, as an owner keeps them.
pub struct Open<T> {
    pub view: Entity<ComboPopup>,
    /// What the list is for.
    pub target: T,
    pub back_to: Option<FocusHandle>,
    pub _sub: gpui_kit::Subscription,
}
