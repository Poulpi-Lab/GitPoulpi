//! The centre pane when a file is open: GitPoulpi swaps the Log for the diff of the clicked file
//! (Esc goes back).
//!
//! What the rows are (which hunks the whitespace toggle keeps, line numbers, Split pairing, changed
//! words, the binary notice and the LFS card) is the shared `gitpoulpi_app::diff` model (`rows`); this
//! file is the desktop's own layout: a virtualised list (`gpui::list`, so a huge diff paints only the
//! rows in view), word wrap with the line numbers kept in their own column, or one line per row with a
//! horizontal scroll, and the theme's diff colours.

mod agent;
mod gap;
mod minimap;
mod paint;
pub mod review;
mod rows;
mod select;
mod source;
mod stage;
pub(crate) mod syntax;

use crate::zoom::zpx;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

pub use agent::Band;
use gitpoulpi_core::domain::{FileDiff, LineOrigin};
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, scroll::Scrollbar, spinner::Spinner, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, div, list, px, AnyElement, App, AppContext as _, Context, EventEmitter, FocusHandle,
    Focusable, FontWeight, InteractiveElement as _, IntoElement, KeyBinding, ListAlignment,
    ListOffset, ListState, ParentElement as _, Render, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
};
use paint::{char_width, Paint};
use rows::{Opts, Rows};
pub use select::{CopyWhat, TextSel};
pub use stage::{DiffSource, PartRequest};

use crate::daemon::staging::PartOp;
use crate::theme::Skin;
use gitpoulpi_i18n::msg::diff_actions as msg_actions;

actions!(
    gp_diff,
    [
        CloseDiff,
        NextDiffFile,
        PrevDiffFile,
        CursorUp,
        CursorDown,
        ExtendUp,
        ExtendDown
    ]
);

/// Key context of the pane. Only Escape (the palette's close key) and `[` / `]` (previous and next file,
/// which the terminal UI's diff has no command for) are bound here. The registry's diff keys (`n`, `p`,
/// `m`, `w`, `s`, `q`) are resolved by the shared keymap and run through `commands::run`.
const CONTEXT: &str = "GpDiffPane";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseDiff, Some(CONTEXT)),
        KeyBinding::new("]", NextDiffFile, Some(CONTEXT)),
        KeyBinding::new("[", PrevDiffFile, Some(CONTEXT)),
        // The cursor row (the hunk and lines a stage acts on); `j` / `k` are the terminal UI's spelling.
        KeyBinding::new("up", CursorUp, Some(CONTEXT)),
        KeyBinding::new("k", CursorUp, Some(CONTEXT)),
        KeyBinding::new("down", CursorDown, Some(CONTEXT)),
        KeyBinding::new("j", CursorDown, Some(CONTEXT)),
        KeyBinding::new("shift-up", ExtendUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", ExtendDown, Some(CONTEXT)),
    ]);
}

pub enum DiffPaneEvent {
    Close,
    /// Stage, unstage or discard a hunk or some lines: the window carries it out.
    Part(PartRequest),
    /// A line for the status line (why a request did nothing).
    Say(String),
    /// A read the pane needs (the file's whole text, or its two sides for another encoding): the window
    /// sends it to the link and hands the answer back to [`DiffPane::offer`].
    Read(gitpoulpi_link::FileInsightRequest),
}

/// Height of one text row.
const LINE_H: f32 = 18.0;
/// Text size of the diff.
const TEXT_PX: f32 = 12.0;
/// The row and text sizes at the window's zoom.
fn line_h() -> f32 {
    crate::zoom::scale(LINE_H)
}
fn text_px() -> f32 {
    crate::zoom::scale(TEXT_PX)
}

pub struct DiffPane {
    files: Arc<Vec<FileDiff>>,
    selected: usize,
    opts: Opts,
    wrap: bool,
    /// What the settings said last (`diff_layout`, `diff_show_whitespace`, `diff_word_wrap`).
    defaults: Opts,
    wrap_default: bool,
    rows: Arc<Rows>,
    list: ListState,
    hscroll: ScrollHandle,
    loading: bool,
    revision: u64,
    source: DiffSource,
    /// The row the keyboard is on, and where a line selection started (`v`).
    cursor: usize,
    anchor: Option<usize>,
    /// Set by a refresh after a stage: the cursor row to restore once the rows are rebuilt.
    keep_cursor: Option<usize>,
    /// The mouse text selection (`select.rs`) and whether the button is down.
    text_sel: Option<TextSel>,
    selecting: bool,
    /// Where the body was painted, the monospace cell width and the widest content, for mapping the
    /// pointer to a text column.
    body_bounds: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    cell_w: Rc<Cell<f32>>,
    content_w: Rc<Cell<f32>>,
    /// The commit (or the comparison's ends) the diff is about, for reads of the file's sides.
    commit: Option<gitpoulpi_core::domain::Oid>,
    compare: Option<gitpoulpi_core::domain::DiffTarget>,
    /// The encoding the file is read in (`None` is Auto-detect), and whether that read is still out.
    encoding: Option<gitpoulpi_core::textconv::Charset>,
    reading: bool,
    /// The whole-file layout's new side: what was asked, the text that came, the diff it was asked for.
    full_key: Option<gitpoulpi_link::FileInsightRequest>,
    full_lines: Option<Arc<Vec<String>>>,
    full_diff: Option<FileDiff>,
    /// Where the minimap was painted, and whether the button is down on it (`minimap.rs`).
    minimap_at: minimap::Placed,
    minimap_drag: bool,
    /// The band an agent tinted.
    agent_band: Option<Band>,
    focus: FocusHandle,
    /// Shown inside the File History: the History has the close control and the file buttons.
    embedded: bool,
    _task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<DiffPaneEvent> for DiffPane {}

impl DiffPane {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ui = crate::prefs::PrefsStore::get(cx).ui();
        Self {
            files: Arc::default(),
            selected: 0,
            opts: Opts::of(ui),
            wrap: ui.diff_word_wrap,
            defaults: Opts::of(ui),
            wrap_default: ui.diff_word_wrap,
            rows: Arc::default(),
            list: ListState::new(0, ListAlignment::Top, zpx(400.0)),
            hscroll: ScrollHandle::new(),
            loading: false,
            revision: 0,
            source: DiffSource::Commit,
            cursor: 0,
            anchor: None,
            keep_cursor: None,
            text_sel: None,
            selecting: false,
            body_bounds: Rc::default(),
            cell_w: Rc::new(Cell::new(7.0)),
            content_w: Rc::default(),
            commit: None,
            compare: None,
            encoding: None,
            reading: false,
            full_key: None,
            full_lines: None,
            full_diff: None,
            minimap_at: Rc::default(),
            minimap_drag: false,
            agent_band: None,
            focus: cx.focus_handle(),
            embedded: false,
            _task: None,
            _subs: Vec::new(),
        }
    }

    /// The pane is the right half of the File History (no close control and no file buttons of its own).
    pub fn set_embedded(&mut self, embedded: bool, cx: &mut Context<Self>) {
        if self.embedded != embedded {
            self.embedded = embedded;
            cx.notify();
        }
    }

    /// Shows file `ix` of `files`; the arrows and `[` / `]` move through the rest. Without a commit the
    /// file's other sides cannot be read: the whole-file layout and the encodings fall back to the hunks.
    pub fn show(
        &mut self,
        files: Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        cx: &mut Context<Self>,
    ) {
        self.commit = None;
        self.compare = None;
        self.open(files, ix, source, cx);
    }

    fn open(
        &mut self,
        files: Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        cx: &mut Context<Self>,
    ) {
        self.files = files;
        self.source = source;
        self.keep_cursor = None;
        self.select(ix, cx);
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected = ix.min(self.files.len().saturating_sub(1));
        self.anchor = None;
        self.agent_band = None;
        // A fresh file: its pointer as the card, and the encoding it was last read in this session.
        self.opts.lfs_raw = false;
        self.encoding = self
            .files
            .get(self.selected)
            .and_then(|f| gitpoulpi_link::diff_recode::remembered(&f.path));
        self.rebuild(cx);
    }

    /// Builds the rows of the selected file off the UI thread: a diff of tens of thousands of lines
    /// must not stall a frame.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        let rev = self.revision;
        let Some(orig) = self.files.get(self.selected).cloned() else {
            self.rows = Arc::default();
            self.list.reset(0);
            self.loading = false;
            cx.notify();
            return;
        };
        let opts = Opts {
            syntax: crate::prefs::PrefsStore::get(cx)
                .common()
                .editor
                .syntax_highlighting,
            ..self.opts
        };
        let (file, full) = self.resolve_source(orig, cx);
        self.text_sel = None;
        self.loading = true;
        self._task = Some(cx.spawn(async move |this, cx| {
            let built = cx
                .background_spawn(async move {
                    rows::build_with(&file, opts, full.as_deref().map(Vec::as_slice))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.revision != rev {
                    return;
                }
                this.loading = false;
                this.list.reset(built.lines.len());
                this.rows = Arc::new(built);
                this.cursor = match this.keep_cursor.take() {
                    Some(row) => row.min(this.rows.lines.len().saturating_sub(1)),
                    None => this.home_row(),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn step(&mut self, d: isize, cx: &mut Context<Self>) {
        if self.files.is_empty() {
            return;
        }
        let ix = self
            .selected
            .saturating_add_signed(d)
            .min(self.files.len() - 1);
        self.select(ix, cx);
    }

    /// The settings files changed: the layout, whitespace and wrap defaults are taken again when one of
    /// them moved (a toggle made in this window stays until then).
    pub fn apply_settings(
        &mut self,
        ui: &gitpoulpi_config::DesktopUiConfig,
        cx: &mut Context<Self>,
    ) {
        let (opts, wrap) = (Opts::of(ui), ui.diff_word_wrap);
        if opts != self.defaults || wrap != self.wrap_default {
            self.defaults = opts;
            self.wrap_default = wrap;
            self.opts = opts;
            self.wrap = wrap;
            self.rebuild(cx);
        }
    }

    /// `m`: Side by side or Inline.
    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        self.opts.split = !self.opts.split;
        self.rebuild(cx);
    }

    /// `s`: show or fold whitespace-only changes.
    pub fn toggle_whitespace(&mut self, cx: &mut Context<Self>) {
        self.opts.show_whitespace = !self.opts.show_whitespace;
        self.rebuild(cx);
    }

    /// `w`: word wrap, or one line per row with a horizontal scroll.
    pub fn toggle_wrap(&mut self, cx: &mut Context<Self>) {
        self.wrap = !self.wrap;
        cx.notify();
    }

    /// Left / Right: scrolls the unwrapped lines sideways by `dx` pixels (negative: left), within the
    /// content. With word wrap on there is nothing to scroll.
    pub fn scroll_x(&mut self, dx: f32, cx: &mut Context<Self>) {
        let mut at = self.hscroll.offset();
        let reach = self.hscroll.max_offset().x.as_f32();
        // The offset runs from 0 (the start of the lines) to minus the overflow.
        at.x = px((at.x.as_f32() - dx).clamp(-reach.max(0.0), 0.0));
        self.hscroll.set_offset(at);
        cx.notify();
    }

    /// The sideways scroll of the unwrapped lines, in pixels from the start.
    pub fn scrolled_x(&self) -> f32 {
        -self.hscroll.offset().x.as_f32()
    }

    /// `n` / `p`: the next or previous hunk header at the top of the pane.
    pub fn step_hunk(&mut self, forward: bool, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top().item_ix;
        let starts = &self.rows.hunk_starts;
        let target = if forward {
            starts.iter().copied().find(|s| *s > top)
        } else {
            starts.iter().copied().rev().find(|s| *s < top)
        };
        if let Some(ix) = target {
            self.list.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: zpx(0.0),
            });
            cx.notify();
        }
    }

    /// The pieces of half `half` of row `row` as painted with the current theme: `(text, colour, the
    /// background it sits on)`. Asking also advances the lazy syntax colours, so repeated asks converge.
    pub fn row_pieces(
        &self,
        row: usize,
        half: u8,
        cx: &App,
    ) -> Vec<(String, gpui_kit::Hsla, gpui_kit::Hsla)> {
        let skin = cx.global::<Skin>();
        let line = match self.rows.lines.get(row) {
            Some(rows::Line::Full(l)) => Some(l),
            Some(rows::Line::Split(l, r)) => if half == 0 { l } else { r }.as_ref(),
            None => None,
        };
        let Some(line) = line else { return Vec::new() };
        let (spans, _) = paint::painted_spans(&self.rows, row, half, line);
        let row_bg = paint::body_bg(line, &skin.diff);
        paint::pieces_of(&spans, &skin.diff, skin.bg)
            .into_iter()
            .map(|p| {
                let behind = p.bg.or(row_bg).unwrap_or(skin.bg);
                (p.text, p.fg, behind)
            })
            .collect()
    }

    pub fn is_split(&self) -> bool {
        self.opts.split
    }

    pub fn shows_whitespace(&self) -> bool {
        self.opts.show_whitespace
    }

    pub fn wraps(&self) -> bool {
        self.wrap
    }

    /// Rows of the file as built (header, notice and code rows), for tests and the status line.
    pub fn row_count(&self) -> usize {
        self.rows.lines.len()
    }

    pub fn focus_diff(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }
}

/// A text toggle of the bar: lit when `on`.
fn toggle_button(
    id: &'static str,
    label: impl Into<gpui_kit::SharedString>,
    on: bool,
    accent: gpui_kit::Hsla,
    muted: gpui_kit::Hsla,
    hover: gpui_kit::Hsla,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .debug_selector(move || format!("diff-bar-{id}"))
        .id(id)
        .px(zpx(8.0))
        .h(zpx(20.0))
        .flex()
        .items_center()
        .text_xs()
        .rounded(zpx(3.0))
        .cursor_pointer()
        .text_color(if on { accent } else { muted })
        .when(on, |d| d.bg(hover))
        .hover(move |d| d.bg(hover))
        .child(label.into())
}

impl Focusable for DiffPane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DiffPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let (border, text, muted, accent, success, danger, hover) = (
            skin.border,
            skin.text,
            skin.muted,
            skin.accent,
            skin.success,
            skin.danger,
            skin.hover,
        );
        let file = self.files.get(self.selected);
        let (path, adds, dels) = file
            .map(|f| {
                let count = |o: LineOrigin| {
                    f.hunks
                        .iter()
                        .flat_map(|h| &h.lines)
                        .filter(|l| l.origin == o)
                        .count()
                };
                (
                    f.path.to_string_lossy().into_owned(),
                    count(LineOrigin::Add),
                    count(LineOrigin::Delete),
                )
            })
            .unwrap_or_default();
        let n = self.files.len();
        let btn = |id: &'static str, icon: AssetIcon| {
            div()
                .debug_selector(move || format!("diff-bar-{id}"))
                .id(id)
                .p(zpx(4.0))
                .rounded(zpx(3.0))
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(Icon::new(icon).size(zpx(14.0)).text_color(text))
        };
        let toggle = |id: &'static str, label: &'static str, on: bool| {
            toggle_button(id, label, on, accent, muted, hover)
        };

        // Over the Diff proper the view carries its path and a close cross, as the terminal UI's border
        // title does; its controls are on the one bar over the commit column and the view
        // (`app/workspace/view_bar.rs`). Inside the File History the pane keeps its own.
        let slim = h_flex()
            .debug_selector(|| "diff-title".to_string())
            .flex_none()
            .min_h(zpx(26.0))
            .px(zpx(8.0))
            .gap(zpx(8.0))
            .items_center()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .min_w_0()
                    .child(path.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(success)
                    .child(format!("+{adds}")),
            )
            .child(div().text_xs().text_color(danger).child(format!("-{dels}")))
            .child(div().flex_1())
            .when(
                self.source.is_working() && self.selection().is_some(),
                |d| {
                    let staged = self.source == DiffSource::Staged;
                    d.child(
                        toggle(
                            "lines-stage",
                            if staged {
                                msg_actions::LINES_UNSTAGE.get()
                            } else {
                                msg_actions::LINES_STAGE.get()
                            },
                            true,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.request_toggle_lines(cx))),
                    )
                    .when(!staged, |d| {
                        d.child(
                            toggle("lines-discard", msg_actions::LINES_DISCARD.get(), false)
                                .text_color(danger)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.request_lines(PartOp::Discard, cx)
                                })),
                        )
                    })
                },
            )
            .child(
                btn("close", AssetIcon::Close)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffPaneEvent::Close))),
            );
        let cw = char_width(window);
        let paint = Paint {
            rows: self.rows.clone(),
            colors: skin.diff,
            wrap: self.wrap,
            text_w: (self.rows.max_chars as f32 + 2.0) * cw,
            cw,
            cursor: self.cursor,
            band: self.agent_band,
            selection: self.selection(),
            text_sel: self.text_sel,
            source: self.source,
            skin: skin.clone(),
            me: cx.entity().downgrade(),
        };
        // Inline: gutter (12) + text; Side by side: two halves of gutter (6) + text.
        let content_w = if self.wrap {
            0.0
        } else if self.opts.split {
            2.0 * (6.0 * cw + paint.text_w) + 1.0
        } else {
            12.0 * cw + paint.text_w
        };
        let body: AnyElement = if self.loading {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(Spinner::new())
                .into_any_element()
        } else {
            let items = list(self.list.clone(), move |ix, _w, cx| {
                let row = paint.row(ix);
                if paint.syntax_wants_repaint() {
                    paint.schedule_repaint(cx);
                }
                row
            })
            .size_full()
            .into_any_element();
            let scroller = if self.wrap {
                div().size_full().child(items).into_any_element()
            } else {
                div()
                    .id("diff-x")
                    .size_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.hscroll)
                    .child(div().h_full().w_full().min_w(px(content_w)).child(items))
                    .into_any_element()
            };
            let bounds = self.body_bounds.clone();
            self.cell_w.set(cw);
            self.content_w.set(content_w);
            let text = div()
                .relative()
                .h_full()
                .flex_1()
                .min_w_0()
                .child(
                    gpui_kit::canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                )
                .child(scroller)
                .child(Scrollbar::vertical(&self.list))
                .when(!self.wrap, |d| {
                    d.child(Scrollbar::horizontal(&self.hscroll))
                });
            h_flex()
                .size_full()
                .child(text)
                .when(Self::minimap_on(cx), |d| d.child(self.minimap(&skin, cx)))
                .into_any_element()
        };
        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &CloseDiff, _, cx| cx.emit(DiffPaneEvent::Close)))
            .on_action(cx.listener(|this, _: &NextDiffFile, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &PrevDiffFile, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.move_cursor(-1, false, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.move_cursor(1, false, cx)))
            .on_action(cx.listener(|this, _: &ExtendUp, _, cx| this.move_cursor(-1, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendDown, _, cx| this.move_cursor(1, true, cx)))
            .border_1()
            .border_color(border)
            .rounded(zpx(3.0))
            .when(self.embedded, |d| d.child(
                h_flex()
                    .flex_none()
                    .min_h(zpx(30.0))
                    .px(zpx(8.0))
                    .gap(zpx(8.0))
                    .items_center()
                    .flex_wrap()
                    .border_b_1()
                    .border_color(border)
                    .when(!self.embedded, |d| {
                        d.child(
                            btn("back", AssetIcon::ArrowLeft)
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffPaneEvent::Close))),
                        )
                    })
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .min_w_0()
                            .child(path),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(success)
                            .child(format!("+{adds}")),
                    )
                    .child(div().text_xs().text_color(danger).child(format!("-{dels}")))
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(muted).child(format!(
                        "{} / {}",
                        if n == 0 { 0 } else { self.selected + 1 },
                        n
                    )))
                    .child(
                        btn("prev", AssetIcon::ChevronLeft)
                            .on_click(cx.listener(|this, _, _, cx| this.step(-1, cx))),
                    )
                    .child(
                        btn("next", AssetIcon::ChevronRight)
                            .on_click(cx.listener(|this, _, _, cx| this.step(1, cx))),
                    )
                    .child(
                        btn("prev-hunk", AssetIcon::ArrowUp)
                            .on_click(cx.listener(|this, _, _, cx| this.step_hunk(false, cx))),
                    )
                    .child(
                        btn("next-hunk", AssetIcon::ArrowDown)
                            .on_click(cx.listener(|this, _, _, cx| this.step_hunk(true, cx))),
                    )
                    .child(
                        toggle("mode-inline", msg::diff_view::B_INLINE.get(), !self.opts.split)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.opts.split {
                                    this.toggle_layout(cx)
                                }
                            })),
                    )
                    .child(
                        toggle("mode-split", msg::diff_view::B_SPLIT.get(), self.opts.split)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.opts.split {
                                    this.toggle_layout(cx)
                                }
                            })),
                    )
                    .child(
                        toggle("hunks", msg::diff_view::B_HUNKS.get(), self.hunks_only())
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_hunks_only(cx))),
                    )
                    .when(!self.embedded, |d| {
                        // The file's other views: the File View, Blame and History (the same commands as
                        // the palette's, which act on the open diff's file).
                        let go = |id: &'static str, label: &'static str, command: &'static str| {
                            toggle(id, label, false).on_click(move |_, window, cx| {
                                crate::commands::run_id(command, window, cx);
                            })
                        };
                        d.child(go(
                            "file-view",
                            msg::file_view::TITLE_CONTENT.get(),
                            "palette.file_view",
                        ))
                        .child(go(
                            "blame",
                            msg::file_view::TITLE_BLAME.get(),
                            "palette.blame",
                        ))
                        .child(go(
                            "history",
                            msg::file_view::TITLE_HISTORY.get(),
                            "palette.history",
                        ))
                    })
                    .child(
                        toggle("ws", msg::diff_view::B_WS.get(), self.opts.show_whitespace)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_whitespace(cx))),
                    )
                    .child(
                        toggle("wrap", msg::diff_view::B_WRAP.get(), self.wrap)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_wrap(cx))),
                    )
                    .child(
                        toggle("map", msg::diff_view::B_MAP.get(), Self::minimap_on(cx))
                            .on_click(|_, window, cx| {
                                crate::commands::run(
                                    crate::commands::Command::Palette(
                                        gitpoulpi_app::palette::PaletteCommand::ToggleMinimap,
                                    ),
                                    window,
                                    cx,
                                );
                            }),
                    )
                    .child(
                        toggle_button(
                            "encoding",
                            format!(
                                "{} \u{25BE}",
                                self.encoding().map_or_else(
                                    || msg::diff_view::B_ENCODING_AUTO.get(),
                                    |c| c.name()
                                )
                            ),
                            self.encoding().is_some(),
                            accent,
                            muted,
                            hover,
                        )
                        .on_click(|_, window, cx| {
                            crate::commands::run(
                                crate::commands::Command::Palette(
                                    gitpoulpi_app::palette::PaletteCommand::DiffChooseEncoding,
                                ),
                                window,
                                cx,
                            );
                        }),
                    )
                    .when(!self.embedded && self.source.is_working(), |d| {
                        d.child(toggle("edit", msg::diff_view::B_EDIT.get(), false).on_click(
                            |_, window, cx| {
                                crate::commands::run(
                                    crate::commands::Command::Palette(
                                        gitpoulpi_app::palette::PaletteCommand::FileMenu(
                                            gitpoulpi_app::palette::vocab::status_pane::FileContextAction::EditFile,
                                        ),
                                    ),
                                    window,
                                    cx,
                                );
                            },
                        ))
                    })
                    .when(
                        self.source.is_working() && self.selection().is_some(),
                        |d| {
                            let staged = self.source == DiffSource::Staged;
                            d.child(
                                toggle(
                                    "lines-stage",
                                    if staged {
                                        msg_actions::LINES_UNSTAGE.get()
                                    } else {
                                        msg_actions::LINES_STAGE.get()
                                    },
                                    true,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.request_toggle_lines(cx)),
                                ),
                            )
                            .when(!staged, |d| {
                                d.child(
                                    toggle(
                                        "lines-discard",
                                        msg_actions::LINES_DISCARD.get(),
                                        false,
                                    )
                                    .text_color(danger)
                                    .on_click(cx.listener(
                                        |this, _, _, cx| this.request_lines(PartOp::Discard, cx),
                                    )),
                                )
                            })
                        },
                    ),
            ))
            .when(!self.embedded, |d| d.child(slim))
            .child(div().flex_1().min_h_0().p(zpx(4.0)).child(body))
    }
}
