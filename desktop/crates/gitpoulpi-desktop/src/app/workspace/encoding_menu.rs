//! The Diff bar's encoding dropdown: the terminal UI's `diff_encoding_menu` (a combobox hanging under the
//! bar's `Auto ▾` button, or under the `...` when the button is hidden behind it). Auto-detect leads, then
//! the editor's encodings, the current one marked; a search line narrows the list, Up and Down move the
//! highlight, Enter or a click picks, Esc and a click away close. The rows and the keys are the Radar
//! combobox's (`panels::radar::combo`), the terminal's `Combo` as plain data.

use gitpoulpi_core::textconv::{Charset, ALL as CHARSETS};
use gitpoulpi_i18n::msg;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    anchored, deferred, div, point, Anchor, AnyElement, App, Bounds, Context, EventEmitter,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window,
};

use super::Workspace;
use crate::panels::radar::combo::{Combo, ComboRow, Outcome, Target};
use crate::theme::Skin;
use crate::zoom::zpx;

/// The value of the Auto-detect row.
const AUTO: &str = "";

/// What the dropdown tells the window.
pub enum EncodingEvent {
    /// A row was picked: the encoding (`None` is Auto-detect).
    Pick(Option<Charset>),
    Close,
    /// A click away: it closes the list and is consumed (it must not open the list again).
    Away,
}

/// The rows of the list: Auto-detect, then every encoding in the editor's order, the current marked.
pub fn rows(current: Option<Charset>) -> Vec<ComboRow> {
    let mut rows = vec![ComboRow {
        label: msg::diff_view::ENC_AUTO_DETECT.get().to_string(),
        value: AUTO.to_string(),
        current: current.is_none(),
        greyed: false,
    }];
    rows.extend(CHARSETS.iter().map(|c| ComboRow {
        label: c.name().to_string(),
        value: c.name().to_string(),
        current: current == Some(*c),
        greyed: false,
    }));
    rows
}

/// The choice a picked value stands for; `None` for a value that is neither (nothing changes then).
pub fn pick_of(value: &str) -> Option<Option<Charset>> {
    if value == AUTO {
        Some(None)
    } else {
        Charset::from_name(value).map(Some)
    }
}

/// The open dropdown.
pub struct EncodingMenu {
    combo: Combo,
    scroll: ScrollHandle,
    focus: FocusHandle,
    /// Where the list starts in the window (under its button): the list takes the height free below it,
    /// as the terminal UI's combobox does, rather than a fixed number of rows.
    top: Option<Pixels>,
}

impl EventEmitter<EncodingEvent> for EncodingMenu {}

impl EncodingMenu {
    pub fn new(current: Option<Charset>, cx: &mut Context<Self>) -> Self {
        let combo = Combo::new(Target::View, rows(current));
        let scroll = ScrollHandle::new();
        scroll.scroll_to_item(combo.cursor);
        Self {
            combo,
            scroll,
            focus: cx.focus_handle(),
            top: None,
        }
    }

    /// The rows the search keeps, in order.
    pub fn labels(&self) -> Vec<String> {
        self.combo
            .shown()
            .into_iter()
            .map(|i| self.combo.rows[i].label.clone())
            .collect()
    }

    /// The highlighted row, as an index into [`labels`](Self::labels).
    pub fn highlighted(&self) -> usize {
        self.combo.cursor
    }

    /// Whether the dropdown has its search line.
    pub fn searchable(&self) -> bool {
        self.combo.searchable()
    }

    /// What was typed to narrow the list.
    pub fn query(&self) -> &str {
        &self.combo.filter
    }

    /// Types into the search line.
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.combo.key(text, Some(text), false);
        cx.notify();
    }

    /// Picks the highlighted row.
    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        let out = self.combo.key("enter", None, false);
        self.settle(out, cx);
    }

    /// A click on the `ix`th row shown.
    pub fn click(&mut self, ix: usize, cx: &mut Context<Self>) {
        let out = self.combo.click(ix);
        self.settle(out, cx);
    }

    fn settle(&mut self, out: Outcome, cx: &mut Context<Self>) {
        match out {
            Outcome::Picked(value) => {
                if let Some(pick) = pick_of(&value) {
                    cx.emit(EncodingEvent::Pick(pick));
                }
            }
            Outcome::Closed => cx.emit(EncodingEvent::Close),
            Outcome::Stay => {}
        }
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let key = if ks.key == "space" {
            " "
        } else {
            ks.key.as_str()
        };
        let typed = ks
            .key_char
            .as_deref()
            .filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()));
        let out = self.combo.key(key, typed, ks.modifiers.control);
        self.scroll.scroll_to_item(self.combo.cursor);
        self.settle(out, cx);
        cx.stop_propagation();
    }
}

impl Focusable for EncodingMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for EncodingMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let (hover, sel) = (skin.hover, skin.selection);
        // As tall as the list wants, capped by the room below the button (the search line, the frame and
        // the window margin off): every encoding shows when the window has the room.
        let list_h = self.top.map_or(zpx(336.0), |top| {
            let search = if self.combo.searchable() {
                zpx(24.0)
            } else {
                gpui_kit::px(0.0)
            };
            (window.viewport_size().height - top - search - zpx(10.0)).max(zpx(72.0))
        });
        let shown = self.combo.shown();
        let cursor = self.combo.cursor;
        let me = cx.entity().downgrade();
        let search = self.combo.searchable().then(|| {
            let (text, color) = if self.combo.filter.is_empty() {
                (
                    format!("\u{2315} {}", msg::combo::TYPE_TO_SEARCH.get()),
                    skin.muted,
                )
            } else {
                (format!("\u{2315} {}\u{2588}", self.combo.filter), skin.text)
            };
            div()
                .debug_selector(|| "encoding-search".into())
                .h(zpx(24.0))
                .flex_none()
                .px_2()
                .flex()
                .items_center()
                .bg(skin.hover)
                .text_color(color)
                .child(SharedString::from(text))
        });
        let rows = shown.iter().enumerate().map(|(n, &i)| {
            let row = &self.combo.rows[i];
            let me = me.clone();
            let mark = if row.current { "\u{2713} " } else { "  " };
            h_flex()
                .id(("encoding-row", n))
                .debug_selector(move || format!("encoding-row-{n}"))
                .h(zpx(24.0))
                .flex_none()
                .px_2()
                .items_center()
                .cursor_pointer()
                .text_color(skin.text)
                .when(n == cursor, |d| {
                    d.bg(sel).font_weight(gpui_kit::FontWeight::BOLD)
                })
                .hover(move |d| d.bg(hover))
                .child(SharedString::from(format!("{mark}{}", row.label)))
                .on_click(move |_, _, cx| {
                    let _ = me.update(cx, |this, cx| this.click(n, cx));
                })
        });
        let none = shown.is_empty().then(|| {
            div()
                .h(zpx(24.0))
                .px_2()
                .flex()
                .items_center()
                .text_color(skin.muted)
                .child(SharedString::from(msg::combo::NO_MATCH.get()))
        });
        gpui_kit::component::v_flex()
            .id("encoding-menu")
            .debug_selector(|| "encoding-menu".into())
            .key_context("GpMenu")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(EncodingEvent::Away)))
            .min_w(zpx(200.0))
            .max_w(zpx(420.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.accent)
            .rounded(zpx(4.0))
            .shadow_md()
            .text_sm()
            .children(search)
            .child(
                div()
                    .id("encoding-list")
                    .debug_selector(|| "encoding-list".into())
                    .max_h(list_h)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .flex()
                    .flex_col()
                    .children(rows)
                    .children(none),
            )
    }
}

/// An open encoding dropdown and where the keyboard goes back to.
pub(in crate::app) struct OpenEncoding {
    view: gpui_kit::Entity<EncodingMenu>,
    at: Bounds<Pixels>,
    back_to: Option<FocusHandle>,
    _sub: gpui_kit::Subscription,
}

impl Workspace {
    /// Opens the encoding list under the bar's button (`Auto ▾`, or the `...` that holds it).
    pub fn open_encoding_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::AppContext as _;
        if !self.diff_is_open() {
            return;
        }
        // The click away that just closed the list is the one that landed on the button.
        if self
            .encoding_closed_at
            .take()
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(300))
        {
            return;
        }
        let current = self.diff.read(cx).encoding();
        let back_to = window.focused(cx);
        let at = self.encoding_anchor.get();
        let view = cx.new(|cx| {
            let mut menu = EncodingMenu::new(current, cx);
            menu.top = Some(at.origin.y + at.size.height);
            menu
        });
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &EncodingEvent, window, cx| match ev {
                EncodingEvent::Close => this.close_encoding_menu(window, cx),
                EncodingEvent::Away => {
                    this.encoding_closed_at = Some(std::time::Instant::now());
                    this.close_encoding_menu(window, cx)
                }
                EncodingEvent::Pick(pick) => {
                    this.close_encoding_menu(window, cx);
                    let pick = *pick;
                    let said = this.diff.update(cx, |d, cx| d.set_encoding(pick, cx));
                    this.say(said, cx);
                }
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        // The button was painted last frame: the list hangs from where it was.
        self.encoding_menu = Some(OpenEncoding {
            view,
            at,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Closes the list and gives the keyboard back to where it was.
    pub fn close_encoding_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.encoding_menu.take() {
            if let Some(handle) = open.back_to {
                handle.focus(window, cx);
            }
            cx.notify();
        }
    }

    /// The open encoding list, for tests.
    pub fn encoding_menu(&self) -> Option<&gpui_kit::Entity<EncodingMenu>> {
        self.encoding_menu.as_ref().map(|o| &o.view)
    }

    /// The list drawn over the window, under the button it came from.
    pub(in crate::app) fn encoding_overlay(&self) -> Option<AnyElement> {
        let open = self.encoding_menu.as_ref()?;
        let at = point(open.at.origin.x, open.at.origin.y + open.at.size.height);
        let width = open.at.size.width;
        Some(
            deferred(
                anchored()
                    .position(at)
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(div().occlude().min_w(width).child(open.view.clone())),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encoding_list_starts_with_auto_detect_and_marks_the_current_one() {
        let rows = rows(Some(Charset::Windows1252));
        assert_eq!(rows[0].label, msg::diff_view::ENC_AUTO_DETECT.get());
        assert_eq!(rows.len(), CHARSETS.len() + 1);
        let marked: Vec<_> = rows.iter().filter(|r| r.current).collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(marked[0].label, Charset::Windows1252.name());
        assert_eq!(pick_of(""), Some(None));
        assert_eq!(pick_of("nonsense"), None);
    }
}
