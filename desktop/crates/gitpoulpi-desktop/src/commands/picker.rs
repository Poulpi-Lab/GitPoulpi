//! The searchable list dialog: a filter field over a list of rows, one selected. The command palette
//! and the theme, language and graph colour pickers are all this view over a different row source.
//!
//! Keyboard: type to filter (the highlight goes to the first match), Up / Down / PageUp / PageDown /
//! Home / End move (the terminal UI's `popup_list::nav`: Home and End are the list's, not the field's),
//! Enter runs (with nothing matching, the palette and the theme, language and graph colour pickers close and
//! say so, as in the terminal UI), Escape (or the close button) closes. A row can be dimmed: it still runs, but its reason is shown under the list.

use super::dialog_badges::NavSpot as _;
use crate::movable::{FrameFill as _, Movable as _};
use crate::zoom::zpx;
use std::rc::Rc;

use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, uniform_list, App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
};

use crate::theme::Skin;

pub(super) const CONTEXT: &str = "GpPicker";

/// The picker that has the keyboard: the text field would take Up and Down for itself, so the
/// keystroke interceptor ([`navigate`]) moves the selection instead.
struct ActivePicker(gpui_kit::WeakEntity<Picker>);
impl Global for ActivePicker {}

/// The picker that has the keyboard, if one is open (tests drive it).
pub fn current(cx: &App) -> Option<Entity<Picker>> {
    cx.try_global::<ActivePicker>().and_then(|a| a.0.upgrade())
}

/// Moves the selection for a navigation key typed while a picker is open: Up / Down, PageUp /
/// PageDown, Home / End, Ctrl+K / Ctrl+J (the terminal UI's spelling). `true` when the key was taken.
pub fn navigate(key: &str, ctrl: bool, cx: &mut App) -> bool {
    let delta: isize = match (key, ctrl) {
        ("up", false) | ("k", true) => -1,
        ("down", false) | ("j", true) => 1,
        ("pageup", false) => -(PAGE as isize),
        ("pagedown", false) => PAGE as isize,
        ("home", false) => isize::MIN,
        ("end", false) => isize::MAX,
        _ => return false,
    };
    let Some(picker) = cx.try_global::<ActivePicker>().and_then(|a| a.0.upgrade()) else {
        return false;
    };
    picker.update(cx, |p, cx| p.step(delta, cx));
    true
}

/// What a row does when chosen (after the picker closed).
pub type RunFn = Rc<dyn Fn(&mut Window, &mut App)>;

/// One row of a picker.
#[derive(Clone)]
pub struct PickRow {
    pub label: SharedString,
    /// Right-aligned: the key that runs the same thing, or a value.
    pub shortcut: SharedString,
    /// Why the row cannot do its job right now (shown under the list while it is selected).
    pub reason: Option<SharedString>,
    pub dim: bool,
    /// A rule is drawn above the row (the divider between the groups of a menu).
    pub rule_above: bool,
    pub run: RunFn,
}

/// Rows for a query (already trimmed of nothing: the raw text of the field).
pub type Provider = Rc<dyn Fn(&str, &App) -> Vec<PickRow>>;

/// What the highlighted row shows before it is chosen (a theme, a language): the terminal UI's live preview.
pub type PreviewFn = Rc<dyn Fn(&PickRow, &mut App)>;
/// Puts back what was in force when the picker closes without a choice (Esc, the cross, a click away).
pub type RestoreFn = Rc<dyn Fn(&mut App)>;

/// The share of the window the command palette takes: the terminal UI's `centered_rect(62, 72)`.
pub const PALETTE_WIDTH_PERCENT: f32 = 0.62;
/// See [`PALETTE_WIDTH_PERCENT`].
pub const PALETTE_HEIGHT_PERCENT: f32 = 0.72;

/// How many rows a page key jumps.
const PAGE: usize = 10;

/// The texts around the list.
#[derive(Clone)]
pub struct Texts {
    /// The header: `(shown, total)` rows.
    pub title: Rc<dyn Fn(usize, usize) -> String>,
    pub placeholder: SharedString,
    /// Shown when no row matches.
    pub empty: SharedString,
}

pub struct Picker {
    texts: Texts,
    total: usize,
    input: Entity<InputState>,
    provider: Provider,
    rows: Rc<Vec<PickRow>>,
    selected: usize,
    scroll: UniformListScrollHandle,
    /// This is the command palette (its rows are catalogue commands).
    palette: bool,
    /// A band under the list (the terminal UI's picker hint), shown when no row has a reason to show.
    hint: Option<SharedString>,
    /// The live preview of the highlighted row, and what puts the stored value back.
    preview: Option<(PreviewFn, RestoreFn)>,
    /// A preview is on screen.
    previewing: bool,
    /// A row was chosen: closing keeps what it did.
    chosen: bool,
    /// Enter with no row closes the picker and puts this in the status line (the terminal UI's palette:
    /// "no matching command"); without it such an Enter does nothing.
    no_match: Option<SharedString>,
    _subs: Vec<Subscription>,
}

/// Emitted when a row was chosen, so the host can close its dialog.
pub struct Chosen;
impl EventEmitter<Chosen> for Picker {}

impl Picker {
    pub fn new(
        texts: Texts,
        provider: Provider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = texts.placeholder.clone();
        let total = provider("", cx).len();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut Picker, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => this.refresh(cx),
                InputEvent::PressEnter { .. } => this.confirm(window, cx),
                _ => {}
            },
        )];
        let mut this = Self {
            texts,
            total,
            input,
            provider,
            rows: Rc::new(Vec::new()),
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            palette: false,
            hint: None,
            preview: None,
            previewing: false,
            chosen: false,
            no_match: None,
            _subs: subs,
        };
        this.refresh(cx);
        this
    }

    /// Re-runs the row source for the current text.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().to_string();
        self.rows = Rc::new((self.provider)(&query, cx));
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        // Typing moves the highlight to the first match: it is previewed, as a move is.
        if !query.is_empty() {
            self.show_preview(cx);
        }
        cx.notify();
    }

    /// Previews the highlighted row while it moves (a theme repaints the window, a language its texts);
    /// closing without a choice runs `restore`. The highlight starts on the row marked current (`*`).
    pub fn set_preview(&mut self, preview: PreviewFn, restore: RestoreFn, cx: &mut Context<Self>) {
        self.preview = Some((preview, restore));
        if let Some(at) = self
            .rows
            .iter()
            .position(|r| r.shortcut.trim_start().starts_with('*'))
        {
            self.selected = at;
            self.scroll.scroll_to_item(at, ScrollStrategy::Center);
        }
        self._subs.push(cx.on_release(|this: &mut Picker, cx| {
            if let (false, true, Some((_, restore))) = (this.chosen, this.previewing, &this.preview)
            {
                restore(cx);
            }
        }));
        cx.notify();
    }

    fn show_preview(&mut self, cx: &mut Context<Self>) {
        let Some((preview, _)) = self.preview.clone() else {
            return;
        };
        if let Some(row) = self.rows.get(self.selected).cloned() {
            self.previewing = true;
            preview(&row, cx);
        }
    }

    /// Types `text` into the field (tests and "open the palette with a query").
    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        self.refresh(cx);
    }

    /// The text in the search field.
    pub fn query_text(&self, cx: &gpui_kit::App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// The header: `Command Palette (shown/total)`.
    pub fn title_text(&self) -> String {
        (self.texts.title)(self.rows.len(), self.total)
    }

    /// The count the header shows after the slash (the command palette says how many commands exist, as the
    /// terminal UI does, not how many this window lists).
    pub fn set_total(&mut self, total: usize, cx: &mut Context<Self>) {
        self.total = total;
        cx.notify();
    }

    /// Marks this picker as the command palette.
    pub fn mark_palette(&mut self) {
        self.palette = true;
        self.no_match = Some(gitpoulpi_i18n::msg::palette::NO_MATCH_STATUS.get().into());
    }

    /// Enter with no matching row closes the picker with `text` in the status line, as the terminal UI's
    /// pickers do.
    pub fn close_on_no_match(&mut self, text: impl Into<SharedString>) {
        self.no_match = Some(text.into());
    }

    /// Whether this is the command palette.
    pub fn is_palette(&self) -> bool {
        self.palette
    }

    /// Under the list: why the highlighted row cannot run (`\u{26A0} needs an open repository`), else, in
    /// the palette, the way to the row's shortcut or the general hint (the terminal UI's band).
    pub fn footer_text(&self) -> Option<SharedString> {
        match self.rows.get(self.selected) {
            Some(r) if r.reason.is_some() => {
                r.reason.as_ref().map(|w| format!("\u{26A0} {w}").into())
            }
            Some(r) if self.palette => {
                let key = gitpoulpi_app::keymap::current()
                    .shown(gitpoulpi_app::keymap::Action::PaletteConfigureShortcut);
                if !key.is_empty() && super::palette::bind_action_of(&r.label).is_some() {
                    Some(gitpoulpi_i18n::msg::palette::hint_with_shortcut(key).into())
                } else {
                    Some(gitpoulpi_i18n::msg::palette::HINT.get().into())
                }
            }
            _ => self.hint.clone(),
        }
    }

    /// A band under the list (the terminal UI's picker `hint`).
    pub fn set_hint(&mut self, hint: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.hint = Some(hint.into());
        cx.notify();
    }

    /// The label of the highlighted row.
    pub fn selected_label(&self) -> Option<SharedString> {
        self.rows.get(self.selected).map(|r| r.label.clone())
    }

    pub fn rows(&self) -> &[PickRow] {
        &self.rows
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The field's focus handle.
    pub fn field_focus(&self, cx: &App) -> gpui_kit::FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }

    /// Moves the selection by `delta` rows, clamped to the list.
    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let last = self.rows.len() - 1;
        let before = self.selected;
        self.selected = self.selected.saturating_add_signed(delta).min(last);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        if self.selected != before {
            self.show_preview(cx);
        }
        cx.notify();
    }

    /// Runs the selected row and tells the host to close.
    pub fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(self.selected, window, cx);
    }

    fn choose(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix) else {
            // Nothing matches: the terminal UI closes and says so (a preview is put back, as on Esc).
            if self.rows.is_empty() {
                if let Some(text) = self.no_match.clone() {
                    cx.emit(Chosen);
                    super::status::set(cx, text);
                }
            }
            return;
        };
        let run = row.run.clone();
        self.chosen = true;
        cx.emit(Chosen);
        // After the dialog is gone: the row may open another one.
        window.defer(cx, move |window, cx| run(window, cx));
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let rows = self.rows.clone();
        let selected = self.selected;
        let me = cx.entity().downgrade();
        // The shortcut column is as wide as its longest key (the terminal UI right-aligns it), and a command
        // palette row ends in the "set its shortcut" button.
        let key_w = rows
            .iter()
            .map(|r| r.shortcut.chars().count())
            .max()
            .unwrap_or(0) as f32
            * 7.0;
        let palette = self.palette;
        let list = uniform_list("picker-rows", rows.len(), {
            let skin = skin.clone();
            let rows = rows.clone();
            move |range, _window, _cx| {
                let first = range.start;
                range
                    .map(|ix| {
                        let row = &rows[ix];
                        let me = me.clone();
                        let (text, muted) = if row.dim {
                            (skin.muted, skin.muted)
                        } else {
                            (skin.text, skin.muted)
                        };
                        let bindable =
                            palette && super::palette::bind_action_of(&row.label).is_some();
                        let me_key = me.clone();
                        h_flex()
                            .id(("pick", ix))
                            .w_full()
                            .h(zpx(26.0))
                            .px_3()
                            .gap_3()
                            .items_center()
                            .text_sm()
                            .text_color(text)
                            .debug_selector(move || format!("pick-row-{ix}"))
                            .when(row.rule_above, |d| d.border_t_1().border_color(skin.border))
                            .when(ix == selected, |d| {
                                d.bg(skin.selection).font_weight(gpui_kit::FontWeight::BOLD)
                            })
                            .hover(|d| d.bg(skin.hover))
                            // An unavailable row reads as inert, as in the terminal UI.
                            .when(row.dim, |d| d.opacity(0.55))
                            .child(div().flex_1().min_w_0().truncate().child(row.label.clone()))
                            .child(
                                div()
                                    .flex_none()
                                    .w(zpx(key_w))
                                    .flex()
                                    .justify_end()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(row.shortcut.clone()),
                            )
                            .when(palette, |d| {
                                d.child(if bindable {
                                    div()
                                        .id(("pick-key", ix))
                                        .debug_selector(move || format!("pick-key-{ix}"))
                                        .flex_none()
                                        .w(zpx(28.0))
                                        .flex()
                                        .justify_center()
                                        .rounded(zpx(3.0))
                                        .text_xs()
                                        .bg(skin.hover)
                                        .text_color(skin.text)
                                        .cursor_pointer()
                                        .child("[k]")
                                        .on_click(move |_, window, cx| {
                                            cx.stop_propagation();
                                            let _ = me_key.update(cx, |this, cx| {
                                                this.selected = ix;
                                                cx.notify();
                                            });
                                            window.defer(cx, |window, cx| {
                                                super::settings_ops::configure_shortcut(window, cx)
                                            });
                                        })
                                        .into_any_element()
                                } else {
                                    div().flex_none().w(zpx(28.0)).into_any_element()
                                })
                            })
                            .on_click(move |_, window, cx| {
                                let _ = me.update(cx, |this, cx| this.choose(ix, window, cx));
                            })
                            // The `Ctrl+N` badges offer the first row shown, as the terminal's list popups do.
                            .when(ix == first, |d| d.nav_spot())
                    })
                    .collect()
            }
        })
        .flex_1()
        .min_h_0()
        .track_scroll(&self.scroll);

        let reason = self.footer_text();
        let title = self.title_text();
        let body = if rows.is_empty() {
            div()
                .flex_1()
                .p_3()
                .text_sm()
                .text_color(skin.muted)
                .child(self.texts.empty.clone())
                .into_any_element()
        } else {
            list.into_any_element()
        };
        v_flex()
            .key_context(CONTEXT)
            .id("picker-popup")
            .debug_selector(|| "picker-popup".into())
            .w_full()
            // The command palette is tall, as in the terminal UI (`centered_rect(62, 72)`).
            // Resized by the user, it takes the frame's height instead.
            .when(palette, |d| {
                d.frame_body(window.viewport_size().height * PALETTE_HEIGHT_PERCENT)
            })
            .when(!palette, |d| d.fills_frame())
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .pr(zpx(40.0))
                    .text_sm()
                    .text_color(skin.muted)
                    .child(title),
            )
            .child(
                div().p_2().border_b_1().border_color(skin.border).child(
                    div()
                        .child(Input::new(&self.input).cleanable(true))
                        .nav_spot(),
                ),
            )
            .child(
                if palette {
                    div().flex_1().min_h_0().flex().child(body)
                } else {
                    div().frame_body(zpx(360.0)).flex().child(body)
                }
                .debug_selector(|| "picker-body".into()),
            )
            .child(
                div()
                    .h(zpx(24.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(skin.border)
                    .text_xs()
                    .text_color(skin.muted)
                    .child(reason.unwrap_or_default()),
            )
    }
}

/// Opens a picker in a dialog with a close button; the field has the keyboard.
pub fn open(window: &mut Window, cx: &mut App, texts: Texts, provider: Provider) -> Entity<Picker> {
    let picker = cx.new(|cx| Picker::new(texts, provider, window, cx));
    cx.set_global(ActivePicker(picker.downgrade()));
    let host = picker.clone();
    window
        .subscribe(&picker, cx, |_, _: &Chosen, window, cx| {
            window.close_dialog(cx)
        })
        .detach();
    window.open_dialog(cx, {
        let picker = picker.clone();
        move |dialog, window, cx| {
            let picker = picker.clone();
            let dialog = dialog.close_button(true).overlay_closable(true);
            // The terminal UI's palette is its own movable window, the other pickers another.
            use crate::movable::Frame;
            let frame = if picker.read(cx).is_palette() {
                Frame::resizable("palette", 40, 8).centered()
            } else {
                Frame::resizable("picker", 30, 10)
            };
            let dialog = if picker.read(cx).is_palette() {
                dialog
                    .centered()
                    .w(window.viewport_size().width * PALETTE_WIDTH_PERCENT)
            } else {
                dialog.w(zpx(680.0))
            };
            dialog.p_0().framed(frame, picker.clone(), window, cx)
        }
    });
    let focus = host.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).field_focus(cx);
        handle.focus(window, cx);
    });
    picker
}
