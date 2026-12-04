//! Painting the diff's rows: one monospace row (a half, or a whole Inline line) with its cursor and
//! selection look, its click, and the buttons on a hunk header of a working-tree diff.

use crate::zoom::zpx;
use std::ops::Range;
use std::sync::Arc;

use gitpoulpi_i18n::msg::diff_actions as msg_actions;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledText, TextRun, Window,
};

use super::rows::{body_look, Line, Look, Rows};
use super::syntax::apply_runs;
use super::{line_h, text_px, DiffPane, DiffSource};
use crate::daemon::staging::PartOp;
use crate::fonts;
use crate::theme::{DiffColors, Skin};

/// The width of one monospace character at the diff's size.
pub(super) fn char_width(window: &Window) -> f32 {
    let mut font = window.text_style().font();
    font.family = fonts::MONO_FAMILY.into();
    let sample = "0000000000";
    let run = TextRun {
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

/// One piece of text with its look, before it becomes a highlight of a [`StyledText`].
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Piece {
    pub(super) text: String,
    pub(super) fg: Hsla,
    pub(super) bg: Option<Hsla>,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
}

/// The pieces of a run of spans: each span's role look (the diff colours), with a syntax colour on top
/// where the span has one. A syntax colour is moved until it is readable on the span's own background
/// (the row tint or the changed-word tint), so light and dark themes both stay legible.
pub(super) fn pieces_of(
    spans: &[gitpoulpi_app::diff::StyledSpan],
    c: &DiffColors,
    pane_bg: Hsla,
) -> Vec<Piece> {
    spans
        .iter()
        .filter(|s| !s.text.is_empty())
        .map(|s| {
            let look = Look::of(s);
            let style = look.style(c);
            let bg = style.bg;
            let behind = bg.or_else(|| look.row_bg(c)).unwrap_or(pane_bg);
            match &s.syntax {
                Some(syn) => Piece {
                    text: s.text.clone(),
                    fg: crate::theme::syntax::readable(syn, behind, c.text),
                    bg,
                    bold: style.bold || syn.bold,
                    italic: style.italic || syn.italic,
                    underline: syn.underline,
                },
                None => Piece {
                    text: s.text.clone(),
                    fg: style.fg,
                    bg,
                    bold: style.bold,
                    italic: style.italic,
                    underline: false,
                },
            }
        })
        .collect()
}

/// `pieces` as one text, with the stretch `selected` (a byte range of the joined text) shown selected.
pub(super) fn styled_text(
    pieces: &[Piece],
    selected: Option<Range<usize>>,
    selection_bg: Hsla,
) -> StyledText {
    let mut text = String::new();
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for p in pieces {
        let start = text.len();
        text.push_str(&p.text);
        let end = text.len();
        let style = |bg: Option<Hsla>| HighlightStyle {
            color: Some(p.fg),
            background_color: bg,
            font_weight: p.bold.then_some(FontWeight::BOLD),
            font_style: p.italic.then_some(FontStyle::Italic),
            underline: p.underline.then(|| gpui_kit::UnderlineStyle {
                thickness: zpx(1.0),
                color: Some(p.fg),
                wavy: false,
            }),
            ..HighlightStyle::default()
        };
        match selected.as_ref().filter(|r| r.start < end && r.end > start) {
            Some(r) => {
                let (a, b) = (r.start.max(start), r.end.min(end));
                if start < a {
                    runs.push((start..a, style(p.bg)));
                }
                runs.push((a..b, style(Some(selection_bg))));
                if b < end {
                    runs.push((b..end, style(p.bg)));
                }
            }
            None => runs.push((start..end, style(p.bg))),
        }
    }
    StyledText::new(SharedString::from(text)).with_highlights(runs)
}

/// A run of spans as one text with the looks laid over it.
pub(super) fn text_of(
    spans: &[gitpoulpi_app::diff::StyledSpan],
    c: &DiffColors,
    pane_bg: Hsla,
) -> StyledText {
    styled_text(&pieces_of(spans, c, pane_bg), None, c.text)
}

/// The spans of one half as painted (without its gutter): the marker, then the code with its syntax
/// colours cut into the changed-word spans. `true` when the half is a code line (not a header or notice).
pub(super) fn painted_spans(
    rows: &Rows,
    ix: usize,
    half: u8,
    line: &gitpoulpi_app::diff::StyledLine,
) -> (Vec<gitpoulpi_app::diff::StyledSpan>, bool) {
    let (gutter, rest) = match line.spans.split_first() {
        Some((g, rest)) if g.role == gitpoulpi_app::diff::DiffRole::Gutter => (Some(g), rest),
        _ => (None, line.spans.as_slice()),
    };
    let code = gutter.is_some()
        && rest
            .first()
            .is_some_and(|m| m.text.chars().count() == 1 && super::rows::is_marker_role(m.role));
    if !code {
        return (rest.to_vec(), false);
    }
    let src = rows.src.get(ix).and_then(|s| s[usize::from(half)]);
    let runs = src
        .zip(rows.syntax.as_ref())
        .and_then(|((side, idx), syn)| syn.runs(side, idx));
    let mut spans = vec![rest[0].clone()];
    match runs {
        Some(runs) => spans.extend(apply_runs(&rest[1..], &runs)),
        None => spans.extend(rest[1..].iter().cloned()),
    }
    (spans, true)
}

/// The background a whole row of this line carries (an added or removed line is tinted across the pane).
pub(super) fn body_bg(line: &gitpoulpi_app::diff::StyledLine, c: &DiffColors) -> Option<Hsla> {
    body_look(line).and_then(|l| l.row_bg(c))
}

/// What the row closure of the list needs; owned so the closure outlives `render`.
pub(super) struct Paint {
    pub(super) rows: Arc<Rows>,
    pub(super) colors: DiffColors,
    pub(super) wrap: bool,
    /// Width of one text column in pixels when not wrapping.
    pub(super) text_w: f32,
    pub(super) cw: f32,
    pub(super) cursor: usize,
    pub(super) band: Option<super::Band>,
    pub(super) selection: Option<(usize, usize)>,
    /// The mouse text selection, if one is open.
    pub(super) text_sel: Option<super::select::TextSel>,
    /// What the diff can do with a hunk: its header carries the buttons.
    pub(super) source: DiffSource,
    /// The row the pointer is on, and the header row whose hunk shows its buttons (`buttons_header`).
    pub(super) hovered: Option<usize>,
    pub(super) buttons_header: Option<usize>,
    /// How far the buttons sit from the row's right edge, so they stay at the right edge of what is in view
    /// when the lines are scrolled sideways.
    pub(super) right_pad: f32,
    pub(super) skin: Skin,
    pub(super) me: gpui_kit::WeakEntity<DiffPane>,
}

impl Paint {
    /// One half (or a whole Inline line): its gutter in a column of its own, then the text, which
    /// wraps under itself rather than under the line number. `ix` is the row, `half` which half of it,
    /// for the syntax streams and the text selection.
    fn half(&self, line: &gitpoulpi_app::diff::StyledLine, ix: usize, half: u8) -> gpui_kit::Div {
        let gutter = line
            .spans
            .first()
            .filter(|g| g.role == gitpoulpi_app::diff::DiffRole::Gutter);
        let bg = body_look(line).and_then(|l| l.row_bg(&self.colors));
        let gutter_w = gutter.map(|g| g.text.chars().count() as f32 * self.cw);
        let (spans, code) = painted_spans(&self.rows, ix, half, line);
        let selected = self.text_sel.and_then(|sel| {
            if code && sel.half == half {
                let text = self.rows.code_text(ix, half).unwrap_or_default();
                sel.byte_range_in_row(ix, &text)
                    .map(|r| r.start + 1..r.end + 1)
            } else {
                None
            }
        });
        let selection_bg = self.skin.text_selection;
        if selected.is_some() {
            crate::util::select_text::note_lit("diff", selection_bg);
        }
        let text = styled_text(
            &pieces_of(&spans, &self.colors, self.skin.bg),
            selected,
            selection_bg,
        );
        h_flex()
            .items_start()
            .min_h(px(line_h()))
            .when_some(gutter.zip(gutter_w), |d, (g, w)| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(w))
                        .whitespace_nowrap()
                        .child(text_of(std::slice::from_ref(g), &self.colors, self.skin.bg)),
                )
            })
            // The added or removed line's tint sits behind its marker and text only, as the terminal UI's does:
            // not behind the gutter and not out to the edge of the pane.
            .child(if self.wrap {
                div()
                    .flex_initial()
                    .min_w_0()
                    .cursor_text()
                    .debug_selector(move || format!("dtext-{ix}-{half}"))
                    .when_some(bg, |d, bg| d.bg(bg))
                    .child(text)
            } else if code {
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .cursor_text()
                    .debug_selector(move || format!("dtext-{ix}-{half}"))
                    .when_some(bg, |d, bg| d.bg(bg))
                    .child(text)
            } else {
                // A header or a notice is as wide as its text, so the hunk's buttons sit right after
                // it, in view, whatever the longest line of the file is.
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .cursor_text()
                    .child(text)
            })
    }

    /// One row with its cursor and selection look, its click, and (on a hunk header of a working-tree
    /// diff) the hunk's buttons.
    pub(super) fn row(&self, ix: usize) -> AnyElement {
        let inner = self.row_content(ix);
        let header = self.rows.meta.get(ix).is_some_and(|m| m.header);
        let selected = self.selection.is_some_and(|(a, b)| ix >= a && ix <= b);
        let banded = self.band.is_some_and(|b| {
            self.rows
                .meta
                .get(ix)
                .is_some_and(|m| m.numbers[b.side].is_some_and(|n| (b.from..=b.to).contains(&n)))
        });
        let skin = &self.skin;
        let (down, drag, up, hover, menu) = (
            self.me.clone(),
            self.me.clone(),
            self.me.clone(),
            self.me.clone(),
            self.me.clone(),
        );
        let mut row = h_flex()
            .debug_selector(move || format!("drow-{ix}"))
            .id(("drow", ix))
            .w_full()
            .items_start()
            .border_l_2()
            .border_color(if ix == self.cursor {
                skin.accent
            } else {
                gpui_kit::transparent_black()
            })
            .when(banded, |d| d.bg(skin.warning.opacity(0.18)))
            .when(selected, |d| d.bg(skin.selection))
            .child(if header {
                div().flex_none().child(inner)
            } else {
                div().flex_1().min_w_0().child(inner)
            })
            .on_mouse_down(gpui_kit::MouseButton::Left, move |ev, _, cx| {
                let (pos, double) = (ev.position, ev.click_count >= 2);
                let _ = down.update(cx, |d, cx| d.press_row(ix, pos, double, cx));
            })
            .on_mouse_move(move |ev, _, cx| {
                if ev.dragging() {
                    let pos = ev.position;
                    let _ = drag.update(cx, |d, cx| d.drag_row(ix, pos, cx));
                }
                let _ = hover.update(cx, |d, cx| d.hover_row(Some(ix), cx));
            })
            .on_mouse_up(gpui_kit::MouseButton::Left, move |_, _, cx| {
                let _ = up.update(cx, |d, cx| d.release_text(cx));
            })
            .on_mouse_down(gpui_kit::MouseButton::Right, move |ev, _, cx| {
                let at = ev.position;
                let _ = menu.update(cx, |d, cx| d.ask_menu(ix, at, cx));
            });
        let changed = self
            .rows
            .meta
            .get(ix)
            .is_some_and(|m| !m.header && m.lines.iter().any(Option::is_some));
        let hovering = self.hovered == Some(ix);
        let staged = self.source == DiffSource::Staged;
        // The terminal UI's two kinds of button, in its order (Discard first, the everyday Stage at the right
        // edge): the hunk header's own, on the hunk the pointer or the cursor is in, and a changed row's, on
        // the row under the pointer.
        let on_header = header && self.buttons_header == Some(ix);
        let on_row = changed && hovering && self.buttons_header.is_some();
        if on_header || on_row {
            let button = |id: &'static str, label: String, color: Hsla, op: PartOp| {
                let me = self.me.clone();
                let hover_bg = color;
                let on = skin.on_accent;
                div()
                    .debug_selector(move || format!("{id}-{ix}"))
                    .id((id, ix))
                    .flex_none()
                    .px_2()
                    .text_xs()
                    .text_color(color)
                    .bg(skin.hover)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover_bg).text_color(on).font_weight(FontWeight::BOLD))
                    .child(label)
                    .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation()
                    })
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let _ = me.update(cx, |d, cx| {
                            if on_header {
                                d.request_hunk_at(ix, op, cx);
                            } else {
                                d.request_lines_in((ix, ix), op, cx);
                            }
                        });
                    })
            };
            let discard_id = if on_header {
                "hunk-discard"
            } else {
                "line-discard"
            };
            let stage_id = match (on_header, staged) {
                (true, true) => "hunk-unstage",
                (true, false) => "hunk-stage",
                (false, true) => "line-unstage",
                (false, false) => "line-stage",
            };
            let (discard_label, stage_label) = if on_header {
                (
                    msg_actions::HUNK_DISCARD.get().to_string(),
                    if staged {
                        msg_actions::HUNK_UNSTAGE.get()
                    } else {
                        msg_actions::HUNK_STAGE.get()
                    }
                    .to_string(),
                )
            } else {
                (
                    format!(
                        "\u{2717} {}",
                        gitpoulpi_i18n::msg::diff_view::LINE_DISCARD.get()
                    ),
                    if staged {
                        format!(
                            "\u{2212} {}",
                            gitpoulpi_i18n::msg::status_pane::FA_UNSTAGE.get()
                        )
                    } else {
                        format!("+ {}", gitpoulpi_i18n::msg::status_pane::FA_STAGE.get())
                    },
                )
            };
            row = row.relative().child(
                h_flex()
                    .absolute()
                    .top_0()
                    .right(px(self.right_pad))
                    .gap_1()
                    .when(!staged, |d| {
                        d.child(button(
                            discard_id,
                            discard_label,
                            skin.danger,
                            PartOp::Discard,
                        ))
                    })
                    .child(button(
                        stage_id,
                        stage_label,
                        skin.accent,
                        if staged {
                            PartOp::Unstage
                        } else {
                            PartOp::Stage
                        },
                    )),
            );
        }
        row.into_any_element()
    }

    fn row_content(&self, ix: usize) -> AnyElement {
        let base = div()
            .w_full()
            .font_family(fonts::MONO_FAMILY)
            .text_size(px(text_px()))
            .line_height(px(line_h()));
        match &self.rows.lines[ix] {
            Line::Full(line) => base.child(self.half(line, ix, 0)).into_any_element(),
            Line::Split(left, right) => {
                let blank = || div().flex_1().min_w_0().min_h(px(line_h()));
                let side = |l: &Option<gitpoulpi_app::diff::StyledLine>, half: u8| match l {
                    Some(l) => self.half(l, ix, half).flex_1().min_w_0(),
                    None => blank(),
                };
                base.child(
                    h_flex()
                        .w_full()
                        .items_stretch()
                        .child(side(left, 0))
                        .child(
                            div()
                                .w(zpx(1.0))
                                .flex_none()
                                .bg(self.colors.gutter_fg)
                                .opacity(0.4),
                        )
                        .child(side(right, 1)),
                )
                .into_any_element()
            }
        }
    }

    /// Whether some visible row went without its syntax colours (it repaints until none does).
    pub(super) fn syntax_wants_repaint(&self) -> bool {
        self.rows
            .syntax
            .as_ref()
            .is_some_and(|s| s.request_repaint())
    }

    /// Asks the pane to paint again once the frame is done.
    pub(super) fn schedule_repaint(&self, cx: &mut gpui_kit::App) {
        let me = self.me.clone();
        let rows = self.rows.clone();
        cx.defer(move |cx| {
            if let Some(syn) = rows.syntax.as_ref() {
                syn.repaint_done();
            }
            let _ = me.update(cx, |_, cx| cx.notify());
        });
    }
}
