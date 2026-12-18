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
    scroll::Scrollbar,
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, uniform_list, App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, Global,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Render,
    ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    UniformListScrollHandle, Window,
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

/// Alt+Up / Alt+Down in a picker that reorders its rows (the terminal UI's tab picker): the highlighted
/// row moves and the highlight follows it. `true` when the key was taken.
pub fn reorder_key(key: &str, alt: bool, window: &mut Window, cx: &mut App) -> bool {
    let down = match (key, alt) {
        ("up", true) => false,
        ("down", true) => true,
        _ => return false,
    };
    let Some(picker) = current(cx) else {
        return false;
    };
    let Some(reorder) = picker.read(cx).reorder.clone() else {
        return false;
    };
    let (row, query) = picker.read_with(cx, |p, cx| (p.selected, p.query_text(cx)));
    let to = reorder(row, &query, down, window, cx);
    picker.update(cx, |p, cx| {
        p.refresh(cx);
        if let Some(to) = to {
            p.select(to, cx);
        }
    });
    true
}

/// Moves the row at the given index of the list shown for the query one place down (`true`) or up, and
/// returns the index the moved row has in the list asked again.
pub type ReorderFn = Rc<dyn Fn(usize, &str, bool, &mut Window, &mut App) -> Option<usize>>;

/// The filter keys of a picker with filter buttons: Tab / Shift+Tab step, Alt+1..9 pick one. `true` when
/// the key was taken.
pub fn segment_key(key: &str, alt: bool, shift: bool, cx: &mut App) -> bool {
    let Some(picker) = current(cx) else {
        return false;
    };
    if picker.read(cx).segments.is_none() {
        return false;
    }
    match (key, alt) {
        ("tab", false) => picker.update(cx, |p, cx| p.step_segment(shift, cx)),
        (digit, true) => match digit.parse::<usize>() {
            Ok(n) if n >= 1 => picker.update(cx, |p, cx| p.set_segment(n - 1, cx)),
            _ => return false,
        },
        _ => return false,
    }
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

/// The width of the shortcut column for `rows`, the rows drawn now: their longest key.
pub fn column_width(rows: &[PickRow]) -> f32 {
    rows.iter()
        .map(|r| r.shortcut.chars().count())
        .max()
        .unwrap_or(0) as f32
        * 7.0
}
/// See [`PALETTE_WIDTH_PERCENT`].
pub const PALETTE_HEIGHT_PERCENT: f32 = 0.72;

/// How many rows a page key jumps.
const PAGE: usize = 10;

/// A row of filter buttons under the field (the terminal UI's theme picker: All / Dark / Light /
/// Colored). `active` is shared with the row source, which reads it; Tab / Shift+Tab and Alt+1..9 switch,
/// as a click on a button does, and the list is asked again.
#[derive(Clone)]
pub struct Segments {
    pub labels: Vec<SharedString>,
    pub active: Rc<std::cell::Cell<usize>>,
}

/// What a row shows besides its texts: ticked (the value in force) and colour chips on the right.
#[derive(Clone, Default)]
pub struct Decor {
    pub ticked: bool,
    pub chips: Vec<gpui_kit::Hsla>,
}

/// The [`Decor`] of a row.
pub type DecorFn = Rc<dyn Fn(&PickRow, &App) -> Decor>;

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
    /// No dimming backdrop behind the dialog, so the window shows what a preview really looks like (the
    /// theme and the graph colour pickers); a press away from the dialog still closes it.
    see_through: bool,
    /// A row was chosen: closing keeps what it did.
    chosen: bool,
    /// Enter with no row closes the picker and puts this in the status line (the terminal UI's palette:
    /// "no matching command"); without it such an Enter does nothing.
    no_match: Option<SharedString>,
    /// Filter buttons under the field.
    segments: Option<Segments>,
    /// The tick and the colour chips of each row.
    decor: Option<DecorFn>,
    /// Alt+Up / Alt+Down move the highlighted row (see [`reorder_key`]).
    reorder: Option<ReorderFn>,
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
            see_through: false,
            chosen: false,
            no_match: None,
            segments: None,
            decor: None,
            reorder: None,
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

    /// Opens with no dimming backdrop: the window under it is seen as it is (see `see_through`).
    pub fn set_see_through(&mut self, cx: &mut Context<Self>) {
        self.see_through = true;
        cx.notify();
    }

    /// The dialog has no dimming backdrop.
    pub fn is_see_through(&self) -> bool {
        self.see_through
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

    /// The count the header shows after the slash (the command palette says how many rows it can list with
    /// nothing hidden, as the terminal UI does, not how many this window lists now).
    pub fn set_total(&mut self, total: usize, cx: &mut Context<Self>) {
        self.total = total;
        cx.notify();
    }

    /// Filter buttons under the field (see [`Segments`]).
    pub fn set_segments(&mut self, segments: Segments, cx: &mut Context<Self>) {
        self.segments = Some(segments);
        cx.notify();
    }

    /// Alt+Up / Alt+Down move the highlighted row (see [`reorder_key`]).
    pub fn set_reorder(&mut self, reorder: ReorderFn, cx: &mut Context<Self>) {
        self.reorder = Some(reorder);
        cx.notify();
    }

    /// Highlights row `ix` and brings it into view.
    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.rows.len() {
            self.selected = ix;
            self.scroll.scroll_to_item(ix, ScrollStrategy::Center);
            cx.notify();
        }
    }

    /// The highlighted row's index.
    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// The tick and colour chips of each row (see [`Decor`]).
    pub fn set_decor(&mut self, decor: DecorFn, cx: &mut Context<Self>) {
        self.decor = Some(decor);
        cx.notify();
    }

    /// The filter button in force, if the picker has some.
    pub fn segment(&self) -> Option<usize> {
        self.segments.as_ref().map(|s| s.active.get())
    }

    /// Switches to filter button `ix`; the list is asked again and the highlight goes to the top (the
    /// terminal UI's `set_filter`). A button that does not exist is not reachable.
    pub fn set_segment(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(seg) = self.segments.as_ref() else {
            return;
        };
        if ix >= seg.labels.len() || ix == seg.active.get() {
            return;
        }
        seg.active.set(ix);
        self.refresh(cx);
        self.show_preview(cx);
    }

    /// Tab / Shift+Tab: the next or previous filter button, wrapping round.
    pub fn step_segment(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(seg) = self.segments.as_ref() else {
            return;
        };
        let n = seg.labels.len().max(1);
        let at = seg.active.get();
        self.set_segment((at + if back { n - 1 } else { 1 }) % n, cx);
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

    /// What the empty field shows (the command palette's is empty, as the terminal UI's).
    pub fn placeholder(&self) -> &SharedString {
        &self.texts.placeholder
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

    /// Puts the highlight on the row labelled `label`, if listed (no preview: it is what is in force).
    pub fn select_label(&mut self, label: &str, cx: &mut Context<Self>) {
        if let Some(at) = self.rows.iter().position(|r| r.label.as_ref() == label) {
            self.selected = at;
            self.scroll.scroll_to_item(at, ScrollStrategy::Center);
            cx.notify();
        }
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
        let palette = self.palette;
        let decor = self.decor.clone();
        let list = uniform_list("picker-rows", rows.len(), {
            let skin = skin.clone();
            let rows = rows.clone();
            move |range, _window, cx| {
                let first = range.start;
                // The shortcut column is as wide as the longest key of the rows in view (the terminal UI's
                // `shortcut_w`, right-aligned), and a command palette row ends in the "set its shortcut"
                // button: one long key further down never squeezes the labels on screen.
                let key_w = column_width(&rows[range.clone()]);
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
                        let look = decor.as_ref().map(|d| d(row, cx));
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
                            // The tick of the value in force (the terminal UI's theme list).
                            .when_some(look.as_ref(), |d, look| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .w(zpx(12.0))
                                        .debug_selector(move || format!("pick-tick-{ix}"))
                                        .child(if look.ticked { "\u{2713}" } else { "" }),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .debug_selector(move || format!("pick-label-{ix}"))
                                    .child(row.label.clone()),
                            )
                            .when_some(look.filter(|l| !l.chips.is_empty()), |d, look| {
                                d.child(
                                    h_flex()
                                        .flex_none()
                                        .debug_selector(move || format!("pick-chips-{ix}"))
                                        .children(
                                            look.chips
                                                .into_iter()
                                                .map(|c| div().w(zpx(10.0)).h(zpx(18.0)).bg(c)),
                                        ),
                                )
                            })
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
                                        // The terminal UI's `[k]` (set this command's shortcut), drawn as
                                        // a small keyboard.
                                        .child(
                                            div()
                                                .debug_selector(move || {
                                                    format!("pick-key-icon-{ix}")
                                                })
                                                .child(
                                                    gpui_kit::component::Icon::new(
                                                        gpui_kit::assets::IconName::Keyboard,
                                                    )
                                                    .size(zpx(14.0)),
                                                ),
                                        )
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
            // The list's scrollbar on its right edge, as the terminal UI's list popups draw one.
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .size_full()
                .flex()
                .child(list)
                .child(
                    div()
                        .debug_selector(|| "picker-scrollbar".into())
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(zpx(12.0))
                        .child(Scrollbar::vertical(&self.scroll)),
                )
                .into_any_element()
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
            // With no backdrop to press, a left press away from the dialog (not on its grips, not in the
            // title bar, as the backdrop's) closes it: Esc's way, the preview is put back.
            .when(self.see_through, |d| {
                d.on_mouse_down_out(|ev: &MouseDownEvent, window, cx| {
                    if ev.button == MouseButton::Left
                        && ev.position.y >= gpui_kit::component::TITLE_BAR_HEIGHT
                        && crate::movable::top_id(cx) == Some("picker")
                        && !crate::movable::on_top_dialog(ev.position, cx)
                    {
                        window.close_dialog(cx);
                    }
                })
            })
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
            .when_some(self.segments.clone(), |d, seg| {
                let active = seg.active.get();
                let me = cx.entity().downgrade();
                d.child(
                    h_flex()
                        .debug_selector(|| "picker-segments".into())
                        .px_3()
                        .pt_1()
                        .gap_1()
                        .children(seg.labels.iter().enumerate().map(|(i, label)| {
                            let me = me.clone();
                            div()
                                .id(("pick-seg", i))
                                .debug_selector(move || format!("pick-seg-{i}"))
                                .px_2()
                                .rounded(zpx(3.0))
                                .text_sm()
                                .cursor_pointer()
                                .when(i == active, |d| d.bg(skin.accent).text_color(skin.bg))
                                .when(i != active, |d| {
                                    d.text_color(skin.text).hover(|d| d.bg(skin.hover))
                                })
                                .child(label.clone())
                                .on_click(move |_, _, cx| {
                                    let _ = me.update(cx, |p, cx| p.set_segment(i, cx));
                                })
                        })),
                )
            })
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
    crate::movable::opens_again(cx, "palette");
    crate::movable::opens_again(cx, "picker");
    cx.set_global(ActivePicker(picker.downgrade()));
    let host = picker.clone();
    window
        .subscribe(&picker, cx, |_, _: &Chosen, window, cx| {
            // The row runs with the dialog under the picker on top (arrange or reset it).
            crate::movable::top_leaves(cx);
            window.close_dialog(cx)
        })
        .detach();
    window.open_dialog(cx, {
        let picker = picker.clone();
        move |dialog, window, cx| {
            let picker = picker.clone();
            // Enter belongs to the picker (it runs the row and closes the dialog at once). Left to the dialog,
            // Enter would also close it the deferred way, which hands the keyboard back to where it was when
            // the picker opened once the exit transition ends: after the row ran, so a row that moves the
            // keyboard (Focus Refs Pane...) would see it taken back.
            // A see-through picker has no backdrop at all (the toolkit dims through the backdrop): its
            // root closes it on a press away instead (`Picker::render`).
            let see_through = picker.read(cx).is_see_through();
            let dialog = dialog
                .close_button(true)
                .overlay(!see_through)
                .overlay_closable(true)
                .on_ok(|_, _, _| false);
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
