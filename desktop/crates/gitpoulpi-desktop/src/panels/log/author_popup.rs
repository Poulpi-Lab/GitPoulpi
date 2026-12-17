//! The Log's author filter popup, hanging under the Author header's funnel: one rounded panel the way the
//! desktop's menus look (`panels/log/menu.rs`: same fill, edge, radius, shadow and font), with no box drawn
//! inside it. From the top: the search field (the toolkit's `Input`, flat: its placeholder, selection,
//! `Ctrl+A`, the mouse placing the caret, a thin blinking caret), a rule, one row per author of the loaded
//! history (a real checkbox that is ticked when the author is in the filter, the avatar when avatars are
//! on, the name, the email muted after it), a rule, the `Clear filter` row behind a red cross, and the
//! hint band. No title and no close cross: the funnel already says what it is, and Esc or a click anywhere
//! else closes it (the owner's call).
//!
//! The keys. In the field: typing filters (the fuzzy scorer over `name email`; the first author that
//! matches is the row Enter acts on, else Clear), Enter toggles that author (or, on Clear, drops the
//! filter and closes), Down takes the keyboard to the first row. On the rows (each row has its own focus,
//! the focused one is banded): Up and Down move (PageUp/PageDown, Home/End too), Space or Enter toggles the
//! author, or on Clear drops the filter and closes; Up on the first row gives the keyboard back to the
//! field with its text selected. Esc in the field clears the typed text first and closes when there is
//! none (the terminal UI's `InputMode::AuthorFilter`), on a row it closes; the filter stays. A click on a
//! row toggles it and gives it the keyboard.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, point, px, AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
};
use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_core::fuzzy::{score, Anchor};
use gitpoulpi_i18n::msg::author_filter as m;

use super::authors::{build_authors, AuthorEntry};
use super::LogPanel;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The key context of the open popup: a menu (it owns the keyboard, `commands::keys::in_popup`).
pub const CONTEXT: &str = "GpMenuLogAuthors";
/// The key context of the rows, so their keys never reach the field (Space is text there).
const ROWS: &str = "GpMenuLogAuthorRows";

gpui_kit::actions!(
    gp_log_authors,
    [
        AuthorsUp,
        AuthorsDown,
        AuthorsPageUp,
        AuthorsPageDown,
        AuthorsHome,
        AuthorsEnd,
        AuthorsToggle,
        AuthorsEscape
    ]
);

/// The popup's width in terminal cells, and the most author rows it shows at once (the terminal UI's
/// `author_filter/render.rs`); more scroll.
const WIDTH_CELLS: f32 = 54.0;
const MAX_ROWS: usize = 10;
/// One terminal cell at 100 %, one row (the menus' row height), and the field's line.
const CELL_W: f32 = 8.0;
const ROW_H: f32 = 26.0;
const FIELD_H: f32 = 30.0;
/// The space above and below the author rows and the Clear row, the hint band's height, and the margin the
/// popup keeps from the window's edges.
const LIST_PAD: f32 = 4.0;
const HINT_H: f32 = 24.0;
const MARGIN: f32 = 8.0;

/// Binds the popup's keys: Esc on the whole popup, the list keys on its rows only.
pub fn init(cx: &mut gpui_kit::App) {
    use gpui_kit::KeyBinding;
    let rows = Some(ROWS);
    cx.bind_keys([
        KeyBinding::new("up", AuthorsUp, rows),
        KeyBinding::new("down", AuthorsDown, rows),
        KeyBinding::new("pageup", AuthorsPageUp, rows),
        KeyBinding::new("pagedown", AuthorsPageDown, rows),
        KeyBinding::new("home", AuthorsHome, rows),
        KeyBinding::new("end", AuthorsEnd, rows),
        KeyBinding::new("enter", AuthorsToggle, rows),
        KeyBinding::new("space", AuthorsToggle, rows),
        KeyBinding::new("escape", AuthorsEscape, Some(CONTEXT)),
    ]);
}

/// A row of the popup: an author (an index into the entries), or Clear (always last).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Author(usize),
    Clear,
}

/// What has the keyboard inside the open popup (tests read it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorPopupFocus {
    Field,
    /// A row, by its place in [`LogPanel::author_popup_rows`].
    Row(usize),
}

pub(super) struct AuthorPopup {
    input: Entity<InputState>,
    /// The field's text, as its last change left it.
    draft: String,
    /// The row Enter acts on, and the one that has the keyboard while the rows have it: an index into
    /// [`AuthorPopup::rows`].
    selected: usize,
    /// The author rows' own scroll (the wheel, the scrollbar, and the keys keeping the selected row in view).
    scroll: ScrollHandle,
    entries: Vec<AuthorEntry>,
    /// One keyboard focus per row that can be listed (every author and Clear), by its place.
    row_focus: Vec<FocusHandle>,
    back_to: Option<FocusHandle>,
    _typed: Subscription,
}

impl AuthorPopup {
    /// The authors the typed text matches, best first (all of them while nothing is typed), then Clear.
    fn rows(&self) -> Vec<Row> {
        let query = self.draft.trim().to_lowercase();
        let mut hits: Vec<(i32, usize)> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if query.is_empty() {
                    return Some((0, i));
                }
                let hay = format!("{} {}", e.name, e.email).to_lowercase();
                score(&hay, &query, Anchor::Whole).map(|s| (s, i))
            })
            .collect();
        hits.sort_by_key(|(s, i)| (-*s, *i));
        hits.into_iter()
            .map(|(_, i)| Row::Author(i))
            .chain(std::iter::once(Row::Clear))
            .collect()
    }

    /// The text changed: Enter goes to the first author that matches, else to Clear (the only row then).
    fn edited(&mut self) {
        self.selected = 0;
        self.to_top();
    }

    /// The author rows back to their first one.
    fn to_top(&self) {
        self.scroll.set_offset(point(px(0.0), px(0.0)));
    }

    /// Keeps the selected author row inside the rows on screen (Clear is always shown, below them).
    fn reveal(&mut self) {
        let authors = self.rows().len() - 1;
        if self.selected < authors {
            self.scroll.scroll_to_item(self.selected);
        }
    }

    fn field_focus(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }

    fn focus_now(&self, window: &Window, cx: &App) -> Option<AuthorPopupFocus> {
        if self.field_focus(cx).is_focused(window) {
            return Some(AuthorPopupFocus::Field);
        }
        self.row_focus
            .iter()
            .position(|f| f.is_focused(window))
            .map(AuthorPopupFocus::Row)
    }
}

/// Where the funnel was last painted (the popup hangs under it).
pub(super) type FunnelAt = Rc<Cell<Option<Bounds<Pixels>>>>;

impl LogPanel {
    /// Opens the author filter popup under the funnel, its field with the keyboard and the first author
    /// as the row Enter acts on.
    pub fn open_author_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = build_authors(&self.data.nodes, &self.authors);
        let back_to = window.focused(cx).or_else(|| Some(self.focus.clone()));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(m::PLACEHOLDER.get()));
        let typed = cx.subscribe(&input, |this: &mut LogPanel, input, ev: &InputEvent, cx| {
            if !matches!(ev, InputEvent::Change) {
                return;
            }
            let text = input.read(cx).value().to_string();
            if let Some(p) = this.author_popup.as_mut() {
                if p.draft != text {
                    p.draft = text;
                    p.edited();
                    cx.notify();
                }
            }
        });
        let row_focus = (0..=entries.len()).map(|_| cx.focus_handle()).collect();
        let field = input.read(cx).focus_handle(cx);
        self.author_popup = Some(AuthorPopup {
            input,
            draft: String::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
            entries,
            row_focus,
            back_to,
            _typed: typed,
        });
        window.defer(cx, move |window, cx| field.focus(window, cx));
        cx.notify();
    }

    /// Whether the author filter popup is open.
    pub fn author_popup_open(&self) -> bool {
        self.author_popup.is_some()
    }

    /// The popup's rows as drawn: `[x] name  email` (`[ ]` for an author left out), then `x Clear filter`.
    pub fn author_popup_rows(&self) -> Vec<String> {
        let Some(p) = &self.author_popup else {
            return Vec::new();
        };
        p.rows()
            .iter()
            .map(|r| match r {
                Row::Clear => format!("\u{2715} {}", m::CLEAR.get()),
                Row::Author(i) => {
                    let e = &p.entries[*i];
                    let tick = if self.authors.contains(&e.key) {
                        "[x]"
                    } else {
                        "[ ]"
                    };
                    format!("{tick} {}  {}", e.name, e.email)
                        .trim_end()
                        .to_string()
                }
            })
            .collect()
    }

    /// The row Enter acts on (and the focused one while the rows have the keyboard).
    pub fn author_popup_selected(&self) -> Option<usize> {
        self.author_popup.as_ref().map(|p| p.selected)
    }

    /// The text typed in the popup's field.
    pub fn author_popup_query(&self) -> String {
        self.author_popup
            .as_ref()
            .map(|p| p.draft.clone())
            .unwrap_or_default()
    }

    /// The field's selected range (byte offsets in [`LogPanel::author_popup_query`]).
    pub fn author_popup_field_selection(&self, cx: &App) -> Option<std::ops::Range<usize>> {
        self.author_popup
            .as_ref()
            .map(|p| p.input.read(cx).selected_range())
    }

    /// What has the keyboard in the open popup: its field, a row, or nothing of it.
    pub fn author_popup_focus(&self, window: &Window, cx: &App) -> Option<AuthorPopupFocus> {
        self.author_popup.as_ref()?.focus_now(window, cx)
    }

    fn close_author_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.author_popup.take() {
            let to = p.back_to.unwrap_or_else(|| self.focus.clone());
            to.focus(window, cx);
            cx.notify();
        }
    }

    /// Enter or Space on row `ix` (or a click on it): Clear drops the filter and closes, an author is
    /// added or taken out and the popup stays.
    fn author_popup_activate(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.author_popup.as_mut() else {
            return;
        };
        p.selected = ix;
        match p.rows().get(ix).copied() {
            Some(Row::Clear) => {
                let text = self.clear_author_filter(cx);
                self.say(text, cx);
                self.close_author_popup(window, cx);
            }
            Some(Row::Author(i)) => {
                let key = p.entries[i].key.clone();
                let text = self.toggle_author(&key, cx);
                self.say(text, cx);
            }
            None => {}
        }
        cx.notify();
    }

    /// Gives the keyboard to row `ix` (clamped to the rows listed).
    fn author_popup_focus_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.author_popup.as_mut() else {
            return;
        };
        let count = p.rows().len();
        p.selected = ix.min(count.saturating_sub(1));
        p.reveal();
        if let Some(f) = p.row_focus.get(p.selected) {
            f.focus(window, cx);
        }
        cx.notify();
    }

    /// The keyboard back to the field, its text selected (Up on the first row).
    fn author_popup_focus_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.author_popup.as_mut() else {
            return;
        };
        p.selected = 0;
        p.to_top();
        p.input.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.notify();
    }

    /// The list keys on a row (`popup_list::nav`): one row, a page, the ends; Up on the first row leaves
    /// for the field.
    fn author_popup_step(
        &mut self,
        to: impl Fn(usize, usize) -> Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.author_popup.as_ref() else {
            return;
        };
        match to(p.selected, p.rows().len()) {
            Some(ix) => self.author_popup_focus_row(ix, window, cx),
            None => self.author_popup_focus_field(window, cx),
        }
    }

    /// Esc: in the field the typed text first, then the popup (the filter stays); on a row, the popup.
    fn author_popup_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.author_popup.as_mut() else {
            return;
        };
        let in_field = p.field_focus(cx).is_focused(window);
        if in_field && !p.draft.is_empty() {
            p.input.update(cx, |s, cx| s.set_value("", window, cx));
            p.draft.clear();
            p.edited();
            cx.notify();
        } else {
            self.close_author_popup(window, cx);
        }
    }

    /// The popup, hanging under the funnel (centred in the Log before the funnel was ever painted).
    pub(super) fn author_popup_overlay(
        &self,
        skin: &Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.author_popup.as_ref()?;
        let rows = p.rows();
        let clear_at = rows.len() - 1;
        let focus = p.focus_now(window, cx);
        let on_rows = matches!(focus, Some(AuthorPopupFocus::Row(_)));
        let avatars = super::avatar::placement(crate::prefs::PrefsStore::get(cx).ui())
            != gitpoulpi_config::AvatarPlacement::Off;

        // The field: the toolkit's input, flat on the panel (no frame of its own), the search mark before.
        let field = h_flex()
            .debug_selector(|| "author-popup-field".into())
            .h(zpx(FIELD_H))
            .px(zpx(10.0))
            .gap(zpx(6.0))
            .items_center()
            .child(div().flex_none().text_color(skin.muted).child("\u{2315}"))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&p.input)
                        .appearance(false)
                        .bordered(false)
                        .small()
                        .px_0(),
                ),
            );
        let rule = || div().h(zpx(1.0)).bg(skin.border);

        let row_base = |ix: usize| {
            let lit = ix == p.selected;
            let focused = focus == Some(AuthorPopupFocus::Row(ix));
            let mut line = h_flex()
                .id(("author-popup-row", ix))
                .debug_selector(move || format!("author-popup-row-{ix}"))
                .h(zpx(ROW_H))
                .flex_none()
                .px(zpx(10.0))
                .gap(zpx(8.0))
                .items_center()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_color(skin.text)
                .cursor_pointer();
            if let Some(f) = p.row_focus.get(ix) {
                line = line.track_focus(f);
            }
            // The focused row is banded (a band of its own: an element keeps one selector, the row's);
            // while the field has the keyboard, the row Enter acts on is lit softly; any other row lights
            // under the pointer.
            line.relative()
                .when(focused, |d| {
                    d.child(
                        div()
                            .debug_selector(|| "author-popup-row-focused".into())
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .bg(skin.selection),
                    )
                })
                .when(lit && !on_rows && !focused, |d| d.bg(skin.hover))
                .when(!focused, |d| d.hover(|d| d.bg(skin.hover)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.author_popup_focus_row(ix, window, cx);
                    this.author_popup_activate(ix, window, cx);
                }))
        };

        // Every author row, in a list of its own scroll (the wheel, its scrollbar, the keys keeping the
        // selected row in view): up to MAX_ROWS tall, less when the window has no room for them. Its
        // children are exactly the author rows, so `scroll_to_item` takes a row's place.
        let shown = if clear_at == 0 && !p.draft.trim().is_empty() {
            1
        } else {
            clear_at
        };
        let want = zpx(ROW_H) * shown.min(MAX_ROWS) as f32 + zpx(2.0 * LIST_PAD);
        let room = window.viewport_size().height
            - zpx(2.0 * MARGIN + FIELD_H + ROW_H + 2.0 * LIST_PAD + 2.0 + HINT_H);
        let list_h = want.min(room).max(zpx(ROW_H + 2.0 * LIST_PAD).min(want));
        let mut list = v_flex()
            .id("author-popup-rows")
            .debug_selector(|| "author-popup-rows".into())
            .size_full()
            .py(zpx(LIST_PAD))
            .overflow_y_scroll()
            .track_scroll(&p.scroll);
        for (ix, row) in rows.iter().enumerate().take(clear_at) {
            let Row::Author(i) = *row else { continue };
            let e = &p.entries[i];
            let chosen = self.authors.contains(&e.key);
            let mut line = row_base(ix).child(
                crate::check::mark(chosen, skin)
                    .debug_selector(move || format!("author-popup-check-{ix}")),
            );
            if avatars {
                line = line.child(super::avatar::avatar(
                    &super::avatar::Who {
                        name: &e.name,
                        email: &e.email,
                        sha: &e.sha,
                    },
                    ix,
                    gitpoulpi_config::AvatarFallback::Initials,
                    16.0,
                    skin,
                    &self.pictures,
                ));
            }
            line = line
                .child(div().flex_none().child(SharedString::from(e.name.clone())))
                .when(!e.email.is_empty(), |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(skin.muted)
                            .child(SharedString::from(e.email.clone())),
                    )
                });
            list = list.child(line);
        }
        if clear_at == 0 && !p.draft.trim().is_empty() {
            list = list.child(
                div()
                    .debug_selector(|| "author-popup-empty".into())
                    .h(zpx(ROW_H))
                    .px(zpx(10.0 + 16.0 + 8.0))
                    .flex()
                    .items_center()
                    .text_color(skin.muted)
                    .child(m::EMPTY.get()),
            );
        }
        let clear = row_base(clear_at)
            .child(
                div()
                    .w(zpx(16.0))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_color(skin.danger)
                    .child("\u{2715}"),
            )
            .child(
                div()
                    .debug_selector(|| "author-popup-clear".into())
                    .child(m::CLEAR.get()),
            );
        let rows_block = v_flex()
            .key_context(ROWS)
            .on_action(cx.listener(|this, _: &AuthorsUp, window, cx| {
                this.author_popup_step(|s, _| s.checked_sub(1), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsDown, window, cx| {
                this.author_popup_step(|s, n| Some((s + 1).min(n - 1)), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsPageUp, window, cx| {
                this.author_popup_step(|s, _| Some(s.saturating_sub(MAX_ROWS)), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsPageDown, window, cx| {
                this.author_popup_step(|s, n| Some((s + MAX_ROWS).min(n - 1)), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsHome, window, cx| {
                this.author_popup_step(|_, _| Some(0), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsEnd, window, cx| {
                this.author_popup_step(|_, n| Some(n - 1), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsToggle, window, cx| {
                let ix = this.author_popup.as_ref().map_or(0, |p| p.selected);
                this.author_popup_activate(ix, window, cx);
            }))
            .child(
                div().relative().flex_none().h(list_h).child(list).child(
                    div()
                        .debug_selector(|| "author-popup-scrollbar".into())
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(zpx(12.0))
                        .child(Scrollbar::vertical(&p.scroll).mode(ScrollbarMode::Always)),
                ),
            )
            .child(rule())
            .child(v_flex().py(zpx(LIST_PAD)).child(clear));
        let hint = div()
            .debug_selector(|| "author-popup-hint".into())
            .px(zpx(10.0))
            .pt(zpx(2.0))
            .pb(zpx(6.0))
            .text_xs()
            .text_color(skin.muted)
            .child(m::HINT.get());

        use gpui_kit::component::input::{Enter, MoveDown};
        let popup = v_flex()
            .id("author-popup")
            .debug_selector(|| "author-popup".into())
            .key_context(CONTEXT)
            // The field's own Down and Enter (a one-line field does nothing with them): Down takes the
            // keyboard to the first row, Enter acts on the row it lights.
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                let in_field = this
                    .author_popup
                    .as_ref()
                    .is_some_and(|p| p.field_focus(cx).is_focused(window));
                if in_field {
                    cx.stop_propagation();
                    this.author_popup_focus_row(0, window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                let at = this
                    .author_popup
                    .as_ref()
                    .filter(|p| p.field_focus(cx).is_focused(window))
                    .map(|p| p.selected);
                if let Some(ix) = at {
                    cx.stop_propagation();
                    this.author_popup_activate(ix, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AuthorsEscape, window, cx| {
                this.author_popup_escape(window, cx)
            }))
            .w(zpx(WIDTH_CELLS * CELL_W))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(4.0))
            .shadow_md()
            .overflow_hidden()
            .text_sm()
            .text_color(skin.text)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(
                cx.listener(|this, _, window, cx| this.close_author_popup(window, cx)),
            )
            .child(field)
            .child(rule())
            .child(rows_block)
            .child(hint);
        let placed = match self.funnel_at.get() {
            Some(b) => div().child(
                gpui_kit::anchored()
                    .position(point(b.left(), b.bottom()))
                    .snap_to_window_with_margin(zpx(MARGIN))
                    .child(popup),
            ),
            None => div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(popup),
        };
        Some(
            gpui_kit::deferred(placed)
                .with_priority(2)
                .into_any_element(),
        )
    }
}
