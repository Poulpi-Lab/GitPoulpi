//! A text surface over the shared document model (`gitpoulpi_app::text::doc::Doc`): the monospace text
//! with a line-number gutter, syntax colours, the selection and the caret, mouse selection (click, drag,
//! double click for a word, shift+click), the wheel, the editing keys decoded for `Doc::apply_key`, and
//! the platform's text input protocol (`EntityInputHandler`) so typed characters, dead keys and IME
//! composition arrive as the system delivers them.
//!
//! Both the built-in editor and the merge view's Output pane are built on it: they differ in where the
//! document lives (a field of the panel, or inside `MergeModel`, which must see every edit so its
//! anchors follow), which [`TextHost`] hides.
//!
//! Only the lines in view are built, and only the columns in view of each: a 40k-line file or a minified
//! line paints in bounded time.

use crate::zoom::zpx;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use gitpoulpi_app::diff::SyntaxStyle;
use gitpoulpi_app::highlight::Run;
use gitpoulpi_app::text::doc::{char_cells_in, visual_col_in, Doc};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, point, px, size, AnyElement, Bounds, Context, ElementInputHandler,
    EntityInputHandler, FocusHandle, FontStyle, FontWeight, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Point,
    SharedString, Size, Styled as _, StyledText, Window,
};

use super::input::{mouse_down, mouse_move, mouse_up, wheel};
use crate::fonts;
use crate::theme::Skin;

/// Text size and row height of the surface.
pub const TEXT_PX: f32 = 13.0;
pub const LINE_H: f32 = 20.0;
/// The text and row sizes at the window's zoom.
pub fn line_h() -> f32 {
    // The Code font's size scales the row with the text (`fonts::code_scale`).
    crate::zoom::scale((LINE_H * crate::fonts::code_scale()).round())
}
pub fn text_px() -> f32 {
    crate::zoom::scale(TEXT_PX * crate::fonts::code_scale())
}

/// The width of one monospace cell at the surface's text size.
pub fn cell_width(window: &Window) -> f32 {
    let mut font = window.text_style().font();
    font.family = fonts::code_family();
    font.weight = fonts::code_weight();
    let sample = "0000000000";
    let run = gpui_kit::TextRun {
        len: sample.len(),
        font,
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(sample.into(), px(text_px()), &[run], None)
        .width
        .as_f32()
        / sample.len() as f32
}

/// What the screen knows about one text surface.
pub struct Surface {
    pub focus: FocusHandle,
    /// First line shown and first display column shown.
    pub top: usize,
    pub left: usize,
    /// The text being composed by an input method (a byte range of the document).
    pub marked: Option<Range<usize>>,
    /// Where the text area was last painted, the cell width and how many rows fit.
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
    pub cw: Rc<Cell<f32>>,
    pub rows: Rc<Cell<usize>>,
    /// Scroll so the caret is visible on the next frame (after a key, not after the wheel).
    pub follow: bool,
    /// The mouse button is down in the text.
    pub dragging: bool,
    pub(super) last_click: Option<(Instant, usize)>,
    /// Width of the gutter in cells (0: no line numbers).
    pub gutter: Cell<usize>,
    /// What each painted row showed, top to bottom (the mouse maps a row through it).
    pub painted: Rc<std::cell::RefCell<Vec<PaintedRow>>>,
    /// The vertical scrollbar's view of [`Self::top`].
    pub bar: TopScroll,
}

/// The scrollbar's handle on a surface: the content is the document's lines, the offset the first line
/// shown. A drag asks for a line through `asked`; the next render takes it (the scrollbar notifies the
/// view it was drawn in).
#[derive(Clone, Default)]
pub struct TopScroll {
    /// `(top, line count)` as last rendered.
    shown: Rc<Cell<(usize, usize)>>,
    asked: Rc<Cell<Option<usize>>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl TopScroll {
    fn content_h(&self) -> f32 {
        let h = self.bounds.get().size.height.as_f32();
        (self.shown.get().1 as f32 * line_h()).max(h)
    }
}

impl ScrollbarHandle for TopScroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.bounds.get()
    }

    fn offset(&self) -> Point<Pixels> {
        point(px(0.0), px(-(self.shown.get().0 as f32 * line_h())))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let max = self.content_h() - self.bounds.get().size.height.as_f32();
        let y = (-offset.y.as_f32()).clamp(0.0, max.max(0.0));
        self.asked.set(Some((y / line_h()).round() as usize));
    }

    fn content_size(&self) -> Size<Pixels> {
        size(self.bounds.get().size.width, px(self.content_h()))
    }
}

/// What one painted row of a surface showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintedRow {
    /// A document line.
    Line(usize),
    /// A virtual row of the host (its id), standing before document line `before`.
    Virtual { id: usize, before: usize },
}

/// A row the host weaves into the text without it being part of the document: the merge view's
/// `‹ Conflict n · nothing picked yet ›` in the Output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualRow {
    /// Drawn before this document line (the line count: after the last line).
    pub before: usize,
    /// What the host gets back on a click.
    pub id: usize,
    pub text: String,
}

/// The rows shown from document line `top` on, at most `count`: the lines with the virtual rows
/// (sorted by `before`) woven in before theirs.
pub fn rows_from(
    virt: &[VirtualRow],
    top: usize,
    line_count: usize,
    count: usize,
) -> Vec<PaintedRow> {
    let mut out = Vec::with_capacity(count);
    let mut v = virt.partition_point(|r| r.before < top);
    let mut line = top;
    while out.len() < count {
        if let Some(r) = virt.get(v).filter(|r| r.before <= line) {
            out.push(PaintedRow::Virtual {
                id: r.id,
                before: r.before.min(line_count.saturating_sub(1)),
            });
            v += 1;
        } else if line < line_count {
            out.push(PaintedRow::Line(line));
            line += 1;
        } else {
            break;
        }
    }
    out
}

/// The row of document line `line` when the view starts at line `top`.
fn row_of(virt: &[VirtualRow], top: usize, line: usize) -> usize {
    let woven =
        virt.partition_point(|r| r.before <= line) - virt.partition_point(|r| r.before < top);
    line.saturating_sub(top) + woven
}

impl Surface {
    pub fn new(focus: FocusHandle) -> Self {
        Self {
            focus,
            top: 0,
            left: 0,
            marked: None,
            bounds: Rc::default(),
            cw: Rc::new(Cell::new(8.0)),
            rows: Rc::new(Cell::new(30)),
            follow: true,
            dragging: false,
            last_click: None,
            gutter: Cell::new(0),
            painted: Rc::default(),
            bar: TopScroll::default(),
        }
    }
}

/// Where a surface's document lives and what it asks of its owner.
pub trait TextHost: EntityInputHandler {
    fn doc(&self) -> &Doc;
    /// Runs `f` over the document so that the owner sees every change (the merge model's anchors).
    fn edit<R>(&mut self, f: impl FnOnce(&mut Doc) -> R) -> R;
    /// The document for moving the caret and selection only.
    fn caret_doc(&mut self) -> &mut Doc;
    fn surface(&self) -> &Surface;
    fn surface_mut(&mut self) -> &mut Surface;
    /// Text may be typed (false: read only).
    fn editable(&self) -> bool {
        true
    }
    /// Called after the document changed: invalidate caches, tell the owner.
    fn edited(&mut self, cx: &mut Context<Self>);
    /// Undo and redo, which the owner may run on more than the text (the merge picks).
    fn undo(&mut self, cx: &mut Context<Self>);
    fn redo(&mut self, cx: &mut Context<Self>);
    /// The syntax runs of `line` once highlighted; the owner advances its highlighter for the lines
    /// `from..to` first.
    fn prepare_runs(&mut self, _from: usize, _to: usize) {}
    fn line_runs(&self, _line: usize) -> Option<Vec<Run>> {
        None
    }
    /// A background tint for a line (the merge view's regions).
    fn line_tint(&self, _line: usize, _skin: &Skin) -> Option<Hsla> {
        None
    }
    /// Byte ranges to mark as search matches, and which one is current.
    fn matches(&self) -> (&[Range<usize>], Option<usize>) {
        (&[], None)
    }
    /// Byte ranges of `line` that repeat the selected text (the terminal UI's occurrence tint).
    fn occurrences(&self, _line: usize) -> Vec<Range<usize>> {
        Vec::new()
    }
    /// Whether the gutter has a mark column after the numbers (the merge Output's origin letters).
    fn line_marks(&self) -> bool {
        false
    }
    /// The mark of `line` in that column and its colour (the side a merge Output line came from).
    fn line_mark(&self, _line: usize, _skin: &Skin) -> Option<(&'static str, Hsla)> {
        None
    }
    /// Show line numbers.
    fn line_numbers(&self) -> bool {
        true
    }
    /// Draw spaces, tabs and line ends as `·`, `→` and `¬` (the editor's WS button).
    fn show_whitespace(&self) -> bool {
        false
    }
    /// Rows drawn between the lines that are not text, sorted by line.
    fn virtual_rows(&self) -> Vec<VirtualRow> {
        Vec::new()
    }
    /// A virtual row was clicked.
    fn virtual_clicked(&mut self, _id: usize, _window: &mut Window, _cx: &mut Context<Self>) {}
}

// -- painting --------------------------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
struct Look {
    fg: Hsla,
    bold: bool,
    italic: bool,
    underline: bool,
    bg: Option<Hsla>,
}

fn run_style_at(runs: &[Run], byte: usize) -> Option<SyntaxStyle> {
    let mut at = 0;
    for r in runs {
        if byte < at + r.len {
            return r.style;
        }
        at += r.len;
    }
    None
}

/// The pieces of one line's visible columns `left..left + cols`: each char with its syntax colour, and
/// the background of a search match, the selection or the composition text on top.
#[allow(clippy::too_many_arguments)]
fn line_pieces(
    doc: &Doc,
    line: usize,
    left: usize,
    cols: usize,
    runs: Option<&[Run]>,
    sel: Option<Range<usize>>,
    marked: Option<&Range<usize>>,
    finds: &[Range<usize>],
    current: Option<usize>,
    occ: &[Range<usize>],
    skin: &Skin,
    base_bg: Hsla,
    ws: bool,
) -> Vec<(String, Look)> {
    use crate::panels::diff::{WS_EOL, WS_SPACE, WS_TAB};
    let text = doc.line(line);
    let start = doc.line_start(line);
    let tab = doc.tab_cols();
    let mut pieces: Vec<(String, Look)> = Vec::new();
    let mut col = 0usize;
    for (i, c) in text.char_indices() {
        let cells = char_cells_in(c, col, tab);
        let this = col;
        col += cells;
        if this + cells <= left {
            continue;
        }
        if this >= left + cols {
            break;
        }
        let abs = start + i;
        let syntax = runs.and_then(|r| run_style_at(r, i));
        let mut look = match syntax {
            Some(s) => Look {
                fg: crate::theme::syntax::readable(&s, base_bg, skin.text),
                bold: s.bold,
                italic: s.italic,
                underline: s.underline,
                bg: None,
            },
            None => Look {
                fg: skin.text,
                bold: false,
                italic: false,
                underline: false,
                bg: None,
            },
        };
        if occ.iter().any(|r| r.start <= abs && abs < r.end) {
            look.bg = Some(skin.warning.opacity(0.22));
        }
        if let Some(ix) = finds.iter().position(|r| r.start <= abs && abs < r.end) {
            look.bg = Some(if current == Some(ix) {
                skin.accent.opacity(0.55)
            } else {
                skin.warning.opacity(0.35)
            });
        }
        if marked.is_some_and(|r| r.start <= abs && abs < r.end) {
            look.underline = true;
        }
        if sel.as_ref().is_some_and(|r| r.start <= abs && abs < r.end) {
            look.bg = Some(skin.selection);
        }
        // Visible whitespace (the bar's WS): a space as `·`, a tab as `→` and blanks to its stop, in the
        // muted colour; one glyph per cell, so the caret and the mouse keep their columns.
        let shown = match (c, ws) {
            ('\t', true) => {
                look.fg = skin.muted;
                format!("{WS_TAB}{}", " ".repeat(cells.saturating_sub(1)))
            }
            ('\t', false) => " ".repeat(cells),
            (' ', true) => {
                look.fg = skin.muted;
                WS_SPACE.to_string()
            }
            _ => c.to_string(),
        };
        match pieces.last_mut() {
            Some((s, l)) if *l == look => s.push_str(&shown),
            _ => pieces.push((shown, look)),
        }
    }
    // The line's end, when it is in view.
    if ws && col >= left && col < left + cols {
        let look = Look {
            fg: skin.muted,
            bold: false,
            italic: false,
            underline: false,
            bg: None,
        };
        pieces.push((WS_EOL.to_string(), look));
    }
    pieces
}

/// `pieces` as the line's text, each with its look.
fn styled(pieces: &[(String, Look)]) -> StyledText {
    let mut out = String::new();
    let mut runs_out: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for (s, l) in pieces {
        let from = out.len();
        out.push_str(s);
        runs_out.push((
            from..out.len(),
            HighlightStyle {
                color: Some(l.fg),
                background_color: l.bg,
                font_weight: l.bold.then_some(FontWeight::BOLD),
                font_style: l.italic.then_some(FontStyle::Italic),
                underline: l.underline.then(|| gpui_kit::UnderlineStyle {
                    thickness: zpx(1.0),
                    color: Some(l.fg),
                    wavy: false,
                }),
                ..HighlightStyle::default()
            },
        ));
    }
    if out.is_empty() {
        out.push(' ');
    }
    StyledText::new(SharedString::from(out)).with_highlights(runs_out)
}

/// The text line `line` is drawn with, its first `cols` columns (tests: what the whitespace toggle shows).
pub fn shown_line<H: TextHost>(h: &H, line: usize, cols: usize, skin: &Skin) -> String {
    line_pieces(
        h.doc(),
        line,
        0,
        cols,
        None,
        None,
        None,
        &[],
        None,
        &[],
        skin,
        skin.input_bg,
        h.show_whitespace(),
    )
    .into_iter()
    .map(|(s, _)| s)
    .collect()
}

/// The surface as an element: the lines in view, the gutter, the caret, with mouse and wheel handlers
/// and the input-method registration.
pub fn render<H: TextHost>(h: &mut H, window: &mut Window, cx: &mut Context<H>) -> AnyElement {
    let skin = cx.global::<Skin>().clone();
    let cw = cell_width(window);
    // The mark column (a letter and a space, the terminal UI's Output gutter) follows the numbers.
    let mark_cols = if h.line_numbers() && h.line_marks() {
        2
    } else {
        0
    };
    let digits = if h.line_numbers() {
        h.doc().line_count().max(1).to_string().len() + 2 + mark_cols
    } else {
        0
    };
    {
        let s = h.surface();
        s.cw.set(cw);
        s.gutter.set(digits);
    }
    let bounds = h.surface().bounds.get();
    let rows = ((bounds.size.height.as_f32() / line_h()).floor() as usize).max(3);
    let text_cols =
        (((bounds.size.width.as_f32() / cw).floor() as usize).saturating_sub(digits)).max(10);
    h.surface().rows.set(rows);

    // A drag on the scrollbar moved the view: the caret stays where it is.
    if let Some(top) = h.surface().bar.asked.take() {
        let s = h.surface_mut();
        s.top = top;
        s.follow = false;
    }
    // Scroll to keep the caret in view after a key.
    let (cursor_line, cursor_col) = {
        let doc = h.doc();
        let at = doc.cursor();
        let line = doc.line_of(at);
        (
            line,
            visual_col_in(doc.line(line), at - doc.line_start(line), doc.tab_cols()),
        )
    };
    let virt = h.virtual_rows();
    if h.surface().follow {
        let s = h.surface_mut();
        if cursor_line < s.top {
            s.top = cursor_line;
        } else if cursor_line >= s.top + rows {
            s.top = cursor_line + 1 - rows;
        }
        // The virtual rows above the caret push it down: scroll on until it is in view.
        while s.top < cursor_line && row_of(&virt, s.top, cursor_line) >= rows {
            s.top += 1;
        }
        if cursor_col < s.left {
            s.left = cursor_col;
        } else if cursor_col >= s.left + text_cols {
            s.left = cursor_col + 1 - text_cols;
        }
    }
    let line_count = h.doc().line_count();
    let top = h.surface().top.min(line_count.saturating_sub(1));
    h.surface_mut().top = top;
    h.surface().bar.shown.set((top, line_count));
    h.surface().bar.bounds.set(bounds);
    let left = h.surface().left;
    let last = (top + rows + 1).min(line_count);
    h.prepare_runs(top, last);

    let doc_selection = h.doc().selection();
    let marked = h.surface().marked.clone();
    let focused = h.surface().focus.is_focused(window);
    let (finds, current) = h.matches();
    let ws = h.show_whitespace();
    let finds: Vec<Range<usize>> = finds.to_vec();
    let painted = rows_from(&virt, top, line_count, rows + 1);
    *h.surface().painted.borrow_mut() = painted.clone();
    let mut lines = Vec::with_capacity(painted.len());
    for row in painted {
        let line = match row {
            PaintedRow::Line(line) => line,
            PaintedRow::Virtual { id, .. } => {
                let text = virt
                    .iter()
                    .find(|r| r.id == id)
                    .map(|r| r.text.clone())
                    .unwrap_or_default();
                lines.push(
                    div()
                        .debug_selector(move || format!("edvirtual-{id}"))
                        .flex()
                        .flex_none()
                        .w_full()
                        .h(px(line_h()))
                        .child(div().flex_none().w(px(digits as f32 * cw)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .italic()
                                .text_color(skin.muted)
                                .hover(|d| d.bg(skin.hover))
                                .child(text),
                        ),
                );
                continue;
            }
        };
        let start = h.doc().line_start(line);
        let end = h.doc().line_end(line);
        let sel = doc_selection.and_then(|(a, b)| {
            // A selection that covers the line break shows it as one more cell.
            let (a, b) = (a.max(start), b.min(end + 1));
            (a < b).then_some(a..b)
        });
        let tint = h.line_tint(line, &skin);
        let runs = h.line_runs(line);
        let occ = h.occurrences(line);
        let text = styled(&line_pieces(
            h.doc(),
            line,
            left,
            text_cols + 2,
            runs.as_deref(),
            sel,
            marked.as_ref(),
            &finds,
            current,
            &occ,
            &skin,
            tint.unwrap_or(skin.input_bg),
            ws,
        ));
        let is_cursor_line = line == cursor_line;
        let mark = (mark_cols > 0).then(|| h.line_mark(line, &skin));
        lines.push(
            div()
                .debug_selector(move || format!("edline-{line}"))
                .flex()
                .flex_none()
                .w_full()
                .h(px(line_h()))
                .when_some(tint, |d, t| d.bg(t))
                .when(digits > 0, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .w(px((digits - mark_cols) as f32 * cw))
                            .pr(px(cw))
                            .flex()
                            .justify_end()
                            .text_color(if is_cursor_line {
                                skin.text
                            } else {
                                skin.muted
                            })
                            .child((line + 1).to_string()),
                    )
                })
                .when_some(mark, |d, mark| {
                    let (letter, color) = mark.unwrap_or((" ", skin.muted));
                    d.child(
                        div()
                            .debug_selector(move || format!("edmark-{line}"))
                            .flex_none()
                            .w(px(mark_cols as f32 * cw))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(color)
                            .child(letter),
                    )
                })
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .child(div().whitespace_nowrap().child(text))
                        .when(is_cursor_line && focused, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(px(cursor_col.saturating_sub(left) as f32 * cw))
                                    .w(zpx(2.0))
                                    .h(px(line_h()))
                                    .bg(skin.text),
                            )
                        }),
                ),
        );
    }

    let entity = cx.entity();
    let focus = h.surface().focus.clone();
    let bounds_cell = h.surface().bounds.clone();
    let bar = h.surface().bar.clone();
    let (track, track_edge) = (skin.minimap.track, skin.border);
    let (down, mv, up, scroll) = (cx.entity(), cx.entity(), cx.entity(), cx.entity());
    div()
        .debug_selector(|| "text-surface".to_string())
        .relative()
        .size_full()
        .overflow_hidden()
        .bg(skin.input_bg)
        .cursor_text()
        .font_family(crate::fonts::code_family())
        .font_weight(crate::fonts::code_weight())
        .text_size(px(text_px()))
        .line_height(px(line_h()))
        .child(
            canvas(
                {
                    let bounds_cell = bounds_cell.clone();
                    let me = cx.entity().downgrade();
                    // The rows and columns drawn are counted from the size painted last: a new size (the
                    // first paint among them) draws again, or the text stays cut to the old size.
                    move |b, _, cx| {
                        if bounds_cell.replace(b).size != b.size {
                            let me = me.clone();
                            cx.defer(move |cx| {
                                let _ = me.update(cx, |_, cx| cx.notify());
                            });
                        }
                    }
                },
                move |b, _, window, cx| {
                    window.handle_input(&focus, ElementInputHandler::new(b, entity), cx);
                },
            )
            .absolute()
            .size_full(),
        )
        .child(gpui_kit::component::v_flex().size_full().children(lines))
        .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
            let (pos, shift) = (ev.position, ev.modifiers.shift);
            down.update(cx, |h, cx| mouse_down(h, pos, shift, window, cx));
        })
        .on_mouse_move(move |ev, _, cx| {
            let pos = ev.position;
            mv.update(cx, |h, cx| mouse_move(h, pos, cx));
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            up.update(cx, |h, cx| mouse_up(h, cx));
        })
        .on_mouse_up_out(MouseButton::Left, {
            let up = cx.entity();
            move |_, _, cx| {
                up.update(cx, |h, cx| mouse_up(h, cx));
            }
        })
        .on_scroll(move |ev, _, cx| {
            scroll.update(cx, |h, cx| wheel(h, ev, cx));
        })
        // Always on screen, as the terminal UI's: the whole file's length and where the view is, the thumb
        // over a drawn track (the theme's `scrollbar.track`, as the terminal UI draws it) so the bar reads
        // as one at rest, not only a faint thumb. The toolkit draws no edge to its track (its border is 0 px
        // wide), and a light theme's track is close to the text's ground: a 1 px line in the border colour
        // marks the lane's inner edge, the whole height.
        .child(
            Scrollbar::vertical(&bar)
                .mode(ScrollbarMode::Always)
                .styles(move |s| s.track(move |t| t.bg(track))),
        )
        .child(
            div()
                .debug_selector(|| "text-scrollbar-edge".to_string())
                .absolute()
                .top_0()
                .bottom_0()
                .right(Scrollbar::width())
                .w(px(1.0))
                .bg(track_edge),
        )
        .into_any_element()
}

/// Moves the view and the caret to the start of line `line` (1-based), as go to line does.
pub fn go_to_line<H: TextHost>(h: &mut H, line: usize, cx: &mut Context<H>) {
    let count = h.doc().line_count().max(1);
    let line = line.clamp(1, count) - 1;
    let at = h.doc().offset_at(line, 0);
    h.caret_doc().set_cursor(at, false);
    let rows = h.surface().rows.get();
    let s = h.surface_mut();
    s.top = line.saturating_sub(rows / 2);
    s.follow = true;
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(before: usize, id: usize) -> VirtualRow {
        VirtualRow {
            before,
            id,
            text: String::new(),
        }
    }

    #[test]
    fn virtual_rows_weave_in_before_their_lines_and_push_the_caret_row_down() {
        let virt = [v(1, 0), v(3, 1), v(5, 2)];
        use PaintedRow::{Line as L, Virtual as V};
        assert_eq!(
            rows_from(&virt, 0, 5, 9),
            [
                L(0),
                V { id: 0, before: 1 },
                L(1),
                L(2),
                V { id: 1, before: 3 },
                L(3),
                L(4),
                // After the last line: drawn last, mapped to it.
                V { id: 2, before: 4 },
            ]
        );
        // From line 3 on, the row before it comes first; at most `count` rows.
        assert_eq!(rows_from(&virt, 3, 5, 2), [V { id: 1, before: 3 }, L(3)]);
        assert_eq!(row_of(&virt, 0, 0), 0);
        assert_eq!(row_of(&virt, 0, 3), 5);
        assert_eq!(row_of(&virt, 2, 3), 2);
    }
}
