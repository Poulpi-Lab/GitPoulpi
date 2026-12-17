//! The help overlay (`?`, the palette's "help", `ui show keys`): the terminal UI's popup, drawn with the
//! same content. A filter field on top (its title names the keys), the tabs (the key bindings, then one
//! guide per area of the user docs), the body, and a hint band whose second line is the link to the matching
//! user docs page (`Ctrl+D` or a click).
//!
//! The content is `gitpoulpi_app::help_text` (the key table: sections, the key column and its description,
//! resolved from the user's keymap) and `gitpoulpi_app::help_guide` (the guide tabs); the terminal UI wraps
//! the same entries to its cells, this view lets the window wrap them. The keybinding *editor* is a Settings
//! page, as in the terminal UI.

use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::{FrameFill as _, Movable as _};
use crate::zoom::zpx;
use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_app::help_guide::{docs_url, entries, TABS};
use gitpoulpi_app::help_text::{help_rows, HelpRow};
use gitpoulpi_app::keymap::{self, Action, Ctx};
use gitpoulpi_i18n::msg;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, point, px, App, AppContext as _, Context, Entity, Focusable as _, FontWeight, Global,
    InteractiveElement as _, IntoElement, KeystrokeEvent, ParentElement as _, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};

use crate::commands::status;
use crate::theme::Skin;
use crate::util::select_text;

/// Key context of the overlay: the filter field would take Left / Right / Tab / Up / Down for itself, so
/// the keystroke interceptor ([`on_keystroke`]) gives them their popup meaning (the tabs, the scroll).
pub const CONTEXT: &str = "GpHelp";

/// The share of the window the popup takes: the terminal UI's `centered_rect(70, 80)`.
pub const WIDTH_PERCENT: f32 = 0.70;
/// See [`WIDTH_PERCENT`].
pub const HEIGHT_PERCENT: f32 = 0.80;

thread_local! {
    /// The active tab (kept while the popup is closed: it reopens where it was).
    static TAB: Cell<usize> = const { Cell::new(0) };
}

/// The active tab.
pub fn tab() -> usize {
    TAB.get().min(TABS.len() - 1)
}

/// Selects tab `i` (clamped).
pub fn set_tab(i: usize) {
    TAB.set(i.min(TABS.len() - 1));
}

struct Active(WeakEntity<HelpView>);
impl Global for Active {}

/// The overlay that has the keyboard, if one is open (tests drive it).
pub fn current(cx: &App) -> Option<Entity<HelpView>> {
    cx.try_global::<Active>().and_then(|a| a.0.upgrade())
}

/// One line of the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// An empty line between two sections.
    Gap,
    /// A section title of the key table.
    Section(String),
    /// A lead-in line of the key table; the items after it sit one step further in.
    Lead(String),
    /// A key column and its description.
    Item {
        keys: String,
        text: String,
        nested: bool,
    },
    /// A guide entry's title.
    GuideTitle(String),
    /// A guide entry's text.
    GuideText(String),
}

/// The body of `tab` for `filter`: the key table under the user's keymap, or the guide entries.
pub fn lines(km: &keymap::Keymap, tab: usize, filter: &str) -> Vec<Line> {
    if tab == 0 {
        return help_rows(km, filter.trim())
            .into_iter()
            .map(|r| match r {
                HelpRow::Gap => Line::Gap,
                HelpRow::Section(t) => Line::Section(t),
                HelpRow::Lead(t) => Line::Lead(t),
                HelpRow::Item { keys, text, nested } => Line::Item { keys, text, nested },
            })
            .collect();
    }
    let mut out = Vec::new();
    for (head, text) in entries(tab, filter.trim()) {
        if !out.is_empty() {
            out.push(Line::Gap);
        }
        out.push(Line::GuideTitle(head));
        out.push(Line::GuideText(text));
    }
    out
}

/// How many text lines the filter left (the terminal UI's count in the filtered title).
fn counted(lines: &[Line]) -> u64 {
    lines.iter().filter(|l| !matches!(l, Line::Gap)).count() as u64
}

/// The title on the filter box's border.
pub fn title_for(tab: usize, filter: &str, lines: &[Line]) -> String {
    let filtered = !filter.is_empty();
    match (tab, filtered) {
        (0, false) => msg::help_page::TITLE.get().to_string(),
        (0, true) => msg::help_page::title_filtered(counted(lines), filter),
        (_, false) => msg::help_tabs::TITLE.get().to_string(),
        (_, true) => msg::help_tabs::title_filtered(filter),
    }
}

/// The docs link row: the page's address from `docs/` on (the whole one is wider than the popup).
pub fn link_text(tab: usize) -> String {
    let url = docs_url(tab);
    let shown = url.split_once("/main/").map_or(url.as_str(), |(_, p)| p);
    msg::help_page::docs_link(shown)
}

pub struct HelpView {
    input: Entity<InputState>,
    lines: Rc<Vec<Line>>,
    scroll: ScrollHandle,
    _subs: Vec<Subscription>,
}

impl HelpView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut HelpView, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.refresh(cx);
                }
            },
        )];
        let mut this = Self {
            input,
            lines: Rc::new(Vec::new()),
            scroll: ScrollHandle::new(),
            _subs: subs,
        };
        this.refresh(cx);
        this
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let filter = self.input.read(cx).value().to_string();
        self.lines = Rc::new(lines(&keymap::current(), tab(), &filter));
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// The text of the filter field.
    pub fn filter(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// The body as it is shown.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The active tab.
    pub fn tab(&self) -> usize {
        tab()
    }

    pub fn set_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        self.refresh(cx);
    }

    /// Switches to tab `i` (the filter narrows the new tab too).
    pub fn select_tab(&mut self, i: usize, cx: &mut Context<Self>) {
        set_tab(i);
        self.refresh(cx);
    }

    /// The next (`+1`) or previous (`-1`) tab, wrapping round.
    pub fn step_tab(&mut self, delta: i32, cx: &mut Context<Self>) {
        let n = TABS.len() as i32;
        self.select_tab((tab() as i32 + delta).rem_euclid(n) as usize, cx);
    }

    /// Scrolls the body by `delta` (positive: down), clamped to the content.
    pub fn scroll_by(&mut self, delta: gpui_kit::Pixels, cx: &mut Context<Self>) {
        let max = self.scroll.max_offset().y;
        let mut off = self.scroll.offset();
        off.y = (off.y - delta).clamp(-max, px(0.));
        self.scroll.set_offset(off);
        cx.notify();
    }

    /// How far the body is scrolled (tests).
    pub fn scrolled(&self) -> gpui_kit::Pixels {
        -self.scroll.offset().y
    }

    /// The rows a page key jumps: the visible height.
    fn page(&self) -> gpui_kit::Pixels {
        (self.scroll.bounds().size.height - zpx(24.0)).max(zpx(24.0))
    }

    /// Opens the active tab's docs page; the status line's answer.
    pub fn open_docs(&self, cx: &mut App) {
        let url = docs_url(tab());
        cx.open_url(&url);
        status::set(cx, msg::help_page::opened_docs(&url));
    }

    /// Row `ix` of the body. Its words are selectable (a drag, then `Ctrl+C`, as in the terminal UI's
    /// popup): each column is one run, in reading order, and a key with its description copies as the
    /// terminal UI's one row (the keys, the blanks up to the text column, the description).
    fn render_line(ix: usize, line: &Line, skin: &Skin) -> gpui_kit::AnyElement {
        let id_of = |col: u64| format!("help-text-{ix}-{col}");
        let cell = |id: String, run: select_text::SelectLine| {
            div()
                .debug_selector({
                    let id = id.clone();
                    move || id
                })
                .child(run)
        };
        let run = |col: u64, text: &str| {
            let id = id_of(col);
            cell(
                id.clone(),
                select_text::line(id, text.to_string()).order(ix as u64 * 2 + col),
            )
        };
        match line {
            Line::Gap => div().h(zpx(10.0)).into_any_element(),
            // The terminal UI's shortcuts body is plain text, its section titles included.
            Line::Section(t) => div()
                .text_sm()
                .text_color(skin.text)
                .child(run(0, t))
                .into_any_element(),
            Line::Lead(t) => div()
                .pl(zpx(8.0))
                .text_sm()
                .text_color(skin.text)
                .child(run(0, t))
                .into_any_element(),
            Line::Item { keys, text, nested } => h_flex()
                .items_start()
                .gap(zpx(10.0))
                .pl(zpx(if *nested { 24.0 } else { 8.0 }))
                .text_sm()
                .text_color(skin.text)
                .child(
                    div()
                        .flex_none()
                        .w(zpx(if *nested { 150.0 } else { 166.0 }))
                        .child(cell(
                            id_of(0),
                            select_text::line(id_of(0), keys.clone())
                                .order(ix as u64 * 2)
                                .row_head(id_of(1), gitpoulpi_app::help_text::key_gap(keys)),
                        )),
                )
                .child(
                    div().flex_1().min_w_0().child(cell(
                        id_of(1),
                        select_text::line(id_of(1), text.clone())
                            .order(ix as u64 * 2 + 1)
                            .row_tail(id_of(0)),
                    )),
                )
                .into_any_element(),
            Line::GuideTitle(t) => div()
                .pl(zpx(8.0))
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(skin.accent)
                .child(run(0, t))
                .into_any_element(),
            Line::GuideText(t) => div()
                .pl(zpx(24.0))
                .text_sm()
                .text_color(skin.text)
                .child(run(0, t))
                .into_any_element(),
        }
    }
}

impl Render for HelpView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let active = tab();
        let filter = self.input.read(cx).value().to_string();
        // The terminal UI's title carries its keys after a dash: the title alone, the keys behind an info
        // icon after it.
        let (title, hint) = crate::util::info_hint::split_at_dash(
            &title_for(active, &filter, &self.lines),
            !filter.is_empty(),
        );
        let height = window.viewport_size().height * HEIGHT_PERCENT;

        let tabs = h_flex()
            .gap(zpx(4.0))
            .px(zpx(8.0))
            .h(zpx(24.0))
            .items_center()
            .children(TABS.iter().enumerate().map(|(i, t)| {
                let me = me.clone();
                div()
                    .id(("help-tab", i))
                    .debug_selector(move || format!("help-tab-{i}"))
                    .px(zpx(8.0))
                    .text_sm()
                    .cursor_pointer()
                    .when(i == active, |d| {
                        d.bg(skin.accent)
                            .text_color(skin.on_button)
                            .font_weight(FontWeight::BOLD)
                    })
                    .when(i != active, |d| {
                        d.text_color(skin.muted).hover(|h| h.bg(skin.hover))
                    })
                    .child(SharedString::from(t.label.get()))
                    .nav_spot()
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| this.select_tab(i, cx));
                    })
            }));

        let body = div()
            .id("help-body")
            .debug_selector(|| "help-body".into())
            // The terminal's help offers its body to the `Ctrl+N` badges, as every list popup does.
            .nav_spot()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(zpx(10.0))
            .py(zpx(4.0))
            .children(
                self.lines
                    .iter()
                    .enumerate()
                    .map(|(ix, l)| Self::render_line(ix, l, &skin)),
            );

        let link = {
            let me = me.clone();
            div()
                .id("help-link")
                .debug_selector(|| "help-link".into())
                .px(zpx(10.0))
                .text_sm()
                .underline()
                .text_color(skin.accent)
                .cursor_pointer()
                .child(SharedString::from(link_text(active)))
                .nav_spot()
                .on_click(move |_, _, cx| {
                    let _ = me.update(cx, |this, cx| this.open_docs(cx));
                })
        };

        v_flex()
            .key_context(CONTEXT)
            .id("help-popup")
            .debug_selector(|| "help-popup".into())
            .w_full()
            .frame_body(height)
            .border_1()
            .border_color(skin.accent)
            .rounded(zpx(4.0))
            .bg(skin.bg)
            .child(
                div()
                    .relative()
                    .mx(zpx(8.0))
                    .mt(zpx(14.0))
                    .mb(zpx(4.0))
                    // One pixel more on every side: the border is the titled frame's overlay.
                    .px(zpx(6.0) + px(1.0))
                    .py(zpx(2.0) + px(1.0))
                    .child(crate::util::titled_frame::border(
                        "help-frame",
                        div()
                            .id("help-title")
                            .debug_selector(|| "help-title".into())
                            .h(zpx(20.0))
                            .px(zpx(4.0))
                            .flex()
                            .items_center()
                            .gap(zpx(4.0))
                            .text_xs()
                            .text_color(skin.accent)
                            .child(SharedString::from(title))
                            .children(hint.map(|hint| {
                                crate::util::info_hint::icon("help-title-info", hint, skin.accent)
                            })),
                        zpx(20.0),
                        zpx(8.0),
                        skin.accent,
                        zpx(4.0),
                    ))
                    .child(
                        div()
                            .child(Input::new(&self.input).appearance(false))
                            .nav_spot(),
                    ),
            )
            .child(tabs)
            .child(body)
            .child(
                v_flex()
                    .flex_none()
                    .pb(zpx(6.0))
                    .child(
                        div()
                            .px(zpx(10.0))
                            .text_xs()
                            .text_color(skin.muted)
                            .child(msg::help_tabs::HINT.get()),
                    )
                    .child(link),
            )
    }
}

/// Shows the help in a dialog the terminal UI's size, the filter field focused.
pub fn open(window: &mut Window, cx: &mut App) -> Entity<HelpView> {
    let view = cx.new(|cx| HelpView::new(window, cx));
    cx.set_global(Active(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, window, cx| {
            let view = view.clone();
            let width = window.viewport_size().width * WIDTH_PERCENT;
            dialog
                .close_button(true)
                .overlay_closable(true)
                .centered()
                .w(width)
                .p_0()
                .framed(
                    crate::movable::Frame::resizable("help", 40, 10).centered(),
                    view.clone(),
                    window,
                    cx,
                )
        }
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

/// The keys of the open overlay, ahead of its filter field (the terminal UI's own list): `Esc` clears the
/// filter, then closes; the help key closes outright; `Tab` / `Right` and `Shift+Tab` / `Left` step the
/// tabs, `Alt+1`..`Alt+8` jump; Up / Down / PageUp / PageDown / Home / End scroll; `Ctrl+D` opens the docs
/// page, `Ctrl+U` clears the filter. `true` when the key was taken.
pub fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    let ks = &event.keystroke;
    let m = &ks.modifiers;
    let shift = m.shift;
    // The help key closes outright, whatever the filter holds.
    if let Some(chord) = crate::commands::keys::chord_of(ks) {
        if keymap::current().action_for(Ctx::Global, chord) == Some(Action::GlobalHelp) {
            window.close_dialog(cx);
            return true;
        }
    }
    let line = zpx(24.0);
    match ks.key.as_str() {
        "escape" => {
            let empty = view.read(cx).filter(cx).is_empty();
            if empty {
                window.close_dialog(cx);
            } else {
                view.update(cx, |v, cx| v.set_filter("", window, cx));
            }
        }
        "tab" if !m.control && !m.alt => {
            view.update(cx, |v, cx| v.step_tab(if shift { -1 } else { 1 }, cx))
        }
        "right" if !m.control && !m.alt && !shift => view.update(cx, |v, cx| v.step_tab(1, cx)),
        "left" if !m.control && !m.alt && !shift => view.update(cx, |v, cx| v.step_tab(-1, cx)),
        d if m.alt
            && !m.control
            && d.len() == 1
            && ('1'..='9').contains(&d.chars().next().unwrap()) =>
        {
            let i = d.chars().next().unwrap() as usize - '1' as usize;
            view.update(cx, |v, cx| v.select_tab(i, cx));
        }
        "down" if !m.control && !m.alt => view.update(cx, |v, cx| v.scroll_by(line, cx)),
        "up" if !m.control && !m.alt => view.update(cx, |v, cx| v.scroll_by(-line, cx)),
        "pagedown" => view.update(cx, |v, cx| {
            let page = v.page();
            v.scroll_by(page, cx)
        }),
        "pageup" => view.update(cx, |v, cx| {
            let page = v.page();
            v.scroll_by(-page, cx)
        }),
        "home" if m.control => view.update(cx, |v, cx| v.scroll_by(px(-1.0e6), cx)),
        "end" if m.control => view.update(cx, |v, cx| v.scroll_by(px(1.0e6), cx)),
        "d" if m.control && !m.alt => view.update(cx, |v, cx| v.open_docs(cx)),
        "u" if m.control && !m.alt => view.update(cx, |v, cx| v.set_filter("", window, cx)),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::keymap::Keymap;

    #[test]
    fn the_key_table_is_the_terminal_uis_content() {
        let km = Keymap::defaults();
        let lines = lines(&km, 0, "");
        assert_eq!(
            lines.first(),
            Some(&Line::Section(msg::help_section::GLOBAL.get().to_string()))
        );
        assert!(lines
            .iter()
            .any(|l| matches!(l, Line::Item { keys, .. } if keys == "Ctrl+P")));
    }

    #[test]
    fn the_filter_narrows_the_current_tab_and_a_guide_tab_lists_entries() {
        let km = Keymap::defaults();
        assert!(lines(&km, 0, "no such shortcut anywhere").is_empty());
        let guide = lines(&km, 1, "");
        assert!(matches!(guide.first(), Some(Line::GuideTitle(_))));
        assert!(lines(&km, 1, "zzzzzzzz").is_empty());
    }

    #[test]
    fn a_remapped_key_shows_in_the_table() {
        let km = keymap::test_keymap(&[("global", "palette", &["Ctrl+Q"])]);
        assert!(lines(&km, 0, "")
            .iter()
            .any(|l| matches!(l, Line::Item { keys, .. } if keys == "Ctrl+Q")));
    }
}
