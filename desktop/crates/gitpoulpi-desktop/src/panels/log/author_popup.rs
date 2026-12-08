//! The Log's author filter popup as the terminal UI draws it (`author_filter/render.rs`): a box 54 cells
//! wide hanging under the Author header's funnel, its search field first (titled "Filter by author" on its
//! border, the placeholder muted), then the rows: `Clear filter` behind a red cross, and one row per author
//! of the loaded history with the tick of a chosen one, the avatar when avatars are on, the name and the
//! email muted after it; the hint band closes the box, the cross in its top border closes it.
//!
//! The keys are the terminal UI's (`keys_modes.rs`, `InputMode::AuthorFilter`): the list keys move, typing
//! filters (the fuzzy scorer over `name email`, the highlight on the first author that matches, else on
//! Clear), Enter or a click on an author adds or removes it and the popup stays, Enter or a click on Clear
//! drops the filter and closes it, Esc clears the typed text first and closes when there is none (the
//! filter stays), as does a click anywhere else.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, point, AnyElement, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};
use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_core::fuzzy::{score, Anchor};
use gitpoulpi_i18n::msg::author_filter as m;

use super::authors::{build_authors, AuthorEntry};
use super::LogPanel;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The key context of the open popup: a menu (it owns the keyboard, `commands::keys::in_popup`) with a text
/// field (`Input`: the Log's letters and space bar are text here).
pub const CONTEXT: &str = "GpMenuLogAuthors";

gpui_kit::actions!(
    gp_log_authors,
    [
        AuthorsUp,
        AuthorsDown,
        AuthorsPageUp,
        AuthorsPageDown,
        AuthorsHome,
        AuthorsEnd,
        AuthorsEnter,
        AuthorsEscape
    ]
);

/// The popup's width in terminal cells, and the most rows it lists before it scrolls (`render.rs`).
const WIDTH_CELLS: f32 = 54.0;
const MAX_ROWS: usize = 10;
/// One terminal cell at 100 %, and one row.
const CELL_W: f32 = 8.0;
const ROW_H: f32 = 22.0;

/// Binds the popup's keys in its own context, inside the Log's: the deeper context wins.
pub fn init(cx: &mut gpui_kit::App) {
    use gpui_kit::KeyBinding;
    let ctx = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", AuthorsUp, ctx),
        KeyBinding::new("down", AuthorsDown, ctx),
        KeyBinding::new("pageup", AuthorsPageUp, ctx),
        KeyBinding::new("pagedown", AuthorsPageDown, ctx),
        KeyBinding::new("home", AuthorsHome, ctx),
        KeyBinding::new("end", AuthorsEnd, ctx),
        KeyBinding::new("enter", AuthorsEnter, ctx),
        KeyBinding::new("escape", AuthorsEscape, ctx),
    ]);
}

/// A row of the popup: the Clear row, or an author (an index into the entries).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Clear,
    Author(usize),
}

pub(super) struct AuthorPopup {
    draft: String,
    /// The highlighted row, an index into [`AuthorPopup::rows`].
    selected: usize,
    /// The first row on screen.
    top: usize,
    entries: Vec<AuthorEntry>,
    focus: FocusHandle,
    back_to: Option<FocusHandle>,
}

impl AuthorPopup {
    /// Clear, then the authors the typed text matches, best first (all of them while nothing is typed).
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
        std::iter::once(Row::Clear)
            .chain(hits.into_iter().map(|(_, i)| Row::Author(i)))
            .collect()
    }

    /// The text changed: the highlight goes to the first author that matches, else to Clear.
    fn edited(&mut self) {
        self.selected = usize::from(self.rows().len() > 1);
        self.top = 0;
    }

    /// Keeps the highlighted row inside the rows on screen.
    fn reveal(&mut self) {
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected > self.top + MAX_ROWS {
            self.top = self.selected + 1 - (MAX_ROWS + 1);
        }
    }
}

/// Where the funnel was last painted (the popup hangs under it).
pub(super) type FunnelAt = Rc<Cell<Option<Bounds<Pixels>>>>;

impl LogPanel {
    /// Opens the author filter popup under the funnel, the first author highlighted.
    pub fn open_author_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = build_authors(&self.data.nodes, &self.authors);
        let focus = cx.focus_handle();
        let back_to = window.focused(cx).or_else(|| Some(self.focus.clone()));
        self.author_popup = Some(AuthorPopup {
            draft: String::new(),
            selected: usize::from(!entries.is_empty()),
            top: 0,
            entries,
            focus: focus.clone(),
            back_to,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Whether the author filter popup is open.
    pub fn author_popup_open(&self) -> bool {
        self.author_popup.is_some()
    }

    /// The popup's rows as drawn: `x Clear filter`, then `[tick] name  email`.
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
                        "\u{2713}"
                    } else {
                        " "
                    };
                    format!("{tick} {}  {}", e.name, e.email)
                        .trim_end()
                        .to_string()
                }
            })
            .collect()
    }

    /// The highlighted row of the open popup.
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

    fn close_author_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.author_popup.take() {
            let to = p.back_to.unwrap_or_else(|| self.focus.clone());
            to.focus(window, cx);
            cx.notify();
        }
    }

    /// Enter on row `ix` (or a click on it): Clear drops the filter and closes, an author is added or
    /// taken out and the popup stays.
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

    /// The list keys (`popup_list::nav`): one row, a page, the ends.
    fn author_popup_move(&mut self, to: impl Fn(usize, usize) -> usize, cx: &mut Context<Self>) {
        if let Some(p) = self.author_popup.as_mut() {
            let count = p.rows().len();
            p.selected = to(p.selected, count).min(count.saturating_sub(1));
            p.reveal();
            cx.notify();
        }
    }

    /// Esc: the typed text first, then the popup (the filter stays).
    fn author_popup_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.author_popup.as_mut() {
            Some(p) if !p.draft.is_empty() => {
                p.draft.clear();
                p.edited();
                cx.notify();
            }
            Some(_) => self.close_author_popup(window, cx),
            None => {}
        }
    }

    /// Typing, Backspace and a paste in the field.
    fn author_popup_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let Some(p) = self.author_popup.as_mut() else {
            return;
        };
        if crate::paste::is_paste_key(ks) {
            if let Some(text) = crate::paste::clipboard_text(cx) {
                p.draft
                    .push_str(&crate::paste::clean(&text, crate::paste::Rule::OneLine, 0));
                p.edited();
            }
        } else if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        } else if ks.key == "backspace" {
            p.draft.pop();
            p.edited();
        } else if ks.key == "space" {
            p.draft.push(' ');
            p.edited();
        } else if let Some(text) = ks
            .key_char
            .as_deref()
            .filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()))
        {
            p.draft.push_str(text);
            p.edited();
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The popup, hanging under the funnel (centred in the Log before the funnel was ever painted).
    pub(super) fn author_popup_overlay(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.author_popup.as_ref()?;
        let rows = p.rows();
        let (accent, muted, text, selection, hover, danger, panel, field_bg) = (
            skin.accent,
            skin.muted,
            skin.text,
            skin.selection,
            skin.hover,
            skin.danger,
            skin.dropdown_bg,
            skin.dropdown_bg,
        );
        let avatars = super::avatar::placement(crate::prefs::PrefsStore::get(cx).ui())
            != gitpoulpi_config::AvatarPlacement::Off;
        // The field: its title on the top border, the placeholder muted, the caret after the text.
        let field_text = if p.draft.is_empty() {
            div().text_color(muted).child(m::PLACEHOLDER.get())
        } else {
            div()
                .text_color(text)
                .child(SharedString::from(format!("{}\u{2588}", p.draft)))
        };
        // The terminal UI's box: the rounded frame is an overlay with the title in a notch of its top line, so
        // no line runs through the text; the field has no border of its own (one pixel more padding instead).
        let field = div()
            .debug_selector(|| "author-popup-field".into())
            .relative()
            .h(zpx(34.0))
            .px(zpx(10.0) + gpui_kit::px(1.0))
            .flex()
            .items_center()
            .bg(field_bg)
            .rounded(zpx(6.0))
            .child(field_text)
            .child(crate::util::titled_frame::border(
                "author-popup-frame",
                div()
                    .debug_selector(|| "author-popup-title".into())
                    .h(zpx(14.0))
                    .line_height(zpx(14.0))
                    .px(zpx(3.0))
                    .text_xs()
                    .text_color(accent)
                    .child(m::TITLE.get()),
                zpx(14.0),
                zpx(8.0),
                accent,
                zpx(6.0),
            ));

        let nothing = rows.len() <= 1 && !p.draft.trim().is_empty();
        let mut list = v_flex().py(zpx(2.0));
        for (ix, row) in rows.iter().enumerate().skip(p.top).take(MAX_ROWS + 1) {
            let current = ix == p.selected;
            let mut line = h_flex()
                .id(("author-popup-row", ix))
                .debug_selector(move || format!("author-popup-row-{ix}"))
                .h(zpx(ROW_H))
                .px(zpx(6.0))
                .gap(zpx(6.0))
                .items_center()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_color(text)
                .cursor_pointer()
                .when(current, |d| {
                    d.bg(selection).font_weight(gpui_kit::FontWeight::BOLD)
                })
                .when(!current, |d| d.hover(move |d| d.bg(hover)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.author_popup_activate(ix, window, cx);
                }));
            match row {
                Row::Clear => {
                    line = line
                        .child(div().text_color(danger).child("\u{2715}"))
                        .child(m::CLEAR.get());
                }
                Row::Author(i) => {
                    let e = &p.entries[*i];
                    let chosen = self.authors.contains(&e.key);
                    line = line.child(
                        div()
                            .w(zpx(CELL_W))
                            .flex_none()
                            .text_color(accent)
                            .child(if chosen { "\u{2713}" } else { "" }),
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
                                    .ml(zpx(CELL_W))
                                    .min_w_0()
                                    .truncate()
                                    .text_color(muted)
                                    .child(SharedString::from(e.email.clone())),
                            )
                        });
                }
            }
            list = list.child(line);
        }
        if nothing {
            list = list.child(
                div()
                    .debug_selector(|| "author-popup-empty".into())
                    .h(zpx(ROW_H))
                    .px(zpx(6.0 + 2.0 * CELL_W))
                    .flex()
                    .items_center()
                    .text_color(muted)
                    .child(m::EMPTY.get()),
            );
        }
        let hint = div()
            .debug_selector(|| "author-popup-hint".into())
            .px(zpx(6.0))
            .py(zpx(4.0))
            .text_color(muted)
            .child(m::HINT.get());
        let cross = div()
            .id("author-popup-close")
            .debug_selector(|| "author-popup-close".into())
            .absolute()
            .top(zpx(0.0))
            .right(zpx(10.0))
            .line_height(zpx(16.0))
            .h(zpx(16.0))
            .px(zpx(4.0))
            .bg(panel)
            .text_color(accent)
            .cursor_pointer()
            .hover(move |d| d.text_color(danger))
            .child("\u{2715}")
            .on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.close_author_popup(window, cx);
            }));
        let popup = div()
            .id("author-popup")
            .debug_selector(|| "author-popup".into())
            .key_context(
                gpui_kit::KeyContext::parse(&format!("{CONTEXT} Input")).unwrap_or_default(),
            )
            .track_focus(&p.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.author_popup_key(ev, cx)))
            .on_action(cx.listener(|this, _: &AuthorsUp, _, cx| {
                this.author_popup_move(|s, _| s.saturating_sub(1), cx)
            }))
            .on_action(
                cx.listener(|this, _: &AuthorsDown, _, cx| {
                    this.author_popup_move(|s, _| s + 1, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &AuthorsPageUp, _, cx| {
                this.author_popup_move(|s, _| s.saturating_sub(MAX_ROWS), cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsPageDown, _, cx| {
                this.author_popup_move(|s, _| s + MAX_ROWS, cx)
            }))
            .on_action(
                cx.listener(|this, _: &AuthorsHome, _, cx| this.author_popup_move(|_, _| 0, cx)),
            )
            .on_action(cx.listener(|this, _: &AuthorsEnd, _, cx| {
                this.author_popup_move(|_, n| n.saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|this, _: &AuthorsEnter, window, cx| {
                let ix = this.author_popup.as_ref().map_or(0, |p| p.selected);
                this.author_popup_activate(ix, window, cx);
            }))
            .on_action(cx.listener(|this, _: &AuthorsEscape, window, cx| {
                this.author_popup_escape(window, cx)
            }))
            .relative()
            .w(zpx(WIDTH_CELLS * CELL_W))
            // The band the field's title sits in belongs to the popup (the terminal UI's border row).
            .pt(zpx(8.0))
            .text_sm()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(
                cx.listener(|this, _, window, cx| this.close_author_popup(window, cx)),
            )
            .child(field)
            // The rows and the hint band in one frame under the field (the terminal UI's side and bottom
            // borders).
            .child(
                v_flex()
                    .bg(panel)
                    .border_l_1()
                    .border_r_1()
                    .border_b_1()
                    .border_color(accent)
                    .rounded_b(zpx(6.0))
                    .shadow_md()
                    .px(zpx(4.0))
                    .child(list)
                    .child(hint),
            )
            .child(cross);
        let placed = match self.funnel_at.get() {
            Some(b) => div().child(
                gpui_kit::anchored()
                    .position(point(b.left(), b.bottom()))
                    .snap_to_window_with_margin(zpx(8.0))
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
