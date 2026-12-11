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
    font.family = fonts::code_family();
    font.weight = fonts::code_weight();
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

/// The code's pieces (tabs already expanded) with their whitespace made visible, as the whitespace toggle
/// draws it: a space as `·`, a tab's first column (`tabs`, from `expand_tabs_at`) as `→` with the rest of
/// the tab blank, and `¬` at the line's end; the glyphs in `glyph`, on the piece's own background. Also
/// the byte offset in the new text of every byte offset of the joined old text (one more for its end),
/// so a range measured on the plain text (the selection) lands on the same characters.
pub(super) fn visible_pieces(
    pieces: &[Piece],
    tabs: &[Range<usize>],
    glyph: Hsla,
) -> (Vec<Piece>, Vec<usize>) {
    use super::rows::{WS_EOL, WS_SPACE, WS_TAB};
    let total: usize = pieces.iter().map(|p| p.text.len()).sum();
    let mut at = vec![0usize; total + 1];
    let mut out: Vec<Piece> = Vec::new();
    let mut new_len = 0usize;
    let (mut old_at, mut col) = (0usize, 0usize);
    let push = |out: &mut Vec<Piece>, p: &Piece, text: char, fg: Hsla| match out.last_mut() {
        Some(last) if last.fg == fg && last.bg == p.bg && last.bold == p.bold => {
            last.text.push(text)
        }
        _ => out.push(Piece {
            text: text.to_string(),
            fg,
            ..p.clone()
        }),
    };
    for p in pieces {
        for c in p.text.chars() {
            for b in 0..c.len_utf8() {
                at[old_at + b] = new_len;
            }
            old_at += c.len_utf8();
            let tab = tabs.iter().find(|t| t.contains(&col));
            let (shown, fg) = match (c, tab) {
                (' ', Some(t)) if t.start == col => (WS_TAB, glyph),
                (' ', Some(_)) => (' ', p.fg),
                (' ', None) => (WS_SPACE, glyph),
                _ => (c, p.fg),
            };
            new_len += shown.len_utf8();
            push(&mut out, p, shown, fg);
            col += 1;
        }
    }
    at[total] = new_len;
    let end = Piece {
        text: WS_EOL.to_string(),
        fg: glyph,
        bg: None,
        bold: false,
        italic: false,
        underline: false,
    };
    out.push(end);
    (out, at)
}

/// The code of row `ix`'s half as drawn: its `pieces`, with the whitespace made visible when the toggle is on
/// (`glyph`: the glyphs' colour), and the selection moved onto that text.
pub(super) fn shown_code(
    rows: &Rows,
    ix: usize,
    half: u8,
    pieces: Vec<Piece>,
    selected: Option<Range<usize>>,
    glyph: Option<Hsla>,
) -> (Vec<Piece>, Option<Range<usize>>) {
    let Some(glyph) = glyph else {
        return (pieces, selected);
    };
    let tabs = rows
        .src
        .get(ix)
        .and_then(|s| s[usize::from(half)])
        .and_then(|key| rows.tabs.get(&key))
        .map_or(&[][..], Vec::as_slice);
    let (shown, at) = visible_pieces(&pieces, tabs, glyph);
    let last = at.len() - 1;
    let selected = selected.map(|r| at[r.start.min(last)]..at[r.end.min(last)]);
    (shown, selected)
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
    /// The whitespace toggle (WS): the code's spaces, tabs and line ends drawn as `·`, `→` and `¬`.
    pub(super) whitespace: bool,
    /// One line per row: the width of the pane in view and how far the lines are scrolled sideways. The
    /// gutters, markers and headers stay in that frame; only the text slides (the terminal UI's layout,
    /// where Side by side is two halves of the pane, not two halves of the longest line).
    pub(super) frame: Option<(f32, f32)>,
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
    fn half(
        &self,
        line: &gitpoulpi_app::diff::StyledLine,
        ix: usize,
        half: u8,
        split: bool,
    ) -> gpui_kit::Div {
        let gutter = line
            .spans
            .first()
            .filter(|g| g.role == gitpoulpi_app::diff::DiffRole::Gutter);
        // The cursor's band (and a line selection's) is painted over the whole row, over the tints, as the
        // terminal UI's `apply_cursor` does.
        let banded = self.banded(ix);
        let bg = body_look(line)
            .and_then(|l| l.row_bg(&self.colors))
            .filter(|_| !banded);
        let gutter_w = gutter.map(|g| g.text.chars().count() as f32 * self.cw);
        let (spans, code) = painted_spans(&self.rows, ix, half, line);
        let selected = self.text_sel.and_then(|sel| {
            if code && sel.half == half {
                let text = self.rows.code_text(ix, half).unwrap_or_default();
                sel.byte_range_in_row(ix, &text)
            } else {
                None
            }
        });
        let selection_bg = self.skin.text_selection;
        if selected.is_some() {
            crate::util::select_text::note_lit("diff", selection_bg);
        }
        let pieces = |spans: &[gitpoulpi_app::diff::StyledSpan]| {
            let mut p = pieces_of(spans, &self.colors, self.skin.bg);
            if banded {
                p.iter_mut().for_each(|p| p.bg = None);
            }
            p
        };
        let gutter_el = gutter.zip(gutter_w).map(|(g, w)| {
            div()
                .flex_none()
                .w(px(w))
                .whitespace_nowrap()
                .child(text_of(std::slice::from_ref(g), &self.colors, self.skin.bg))
        });
        if !code {
            // A header or a notice is as wide as its text, so the hunk's buttons sit right after it, in
            // view, whatever the longest line of the file is.
            let text = styled_text(&pieces(&spans), None, selection_bg);
            return h_flex()
                .items_start()
                .min_h(px(line_h()))
                .children(gutter_el)
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .cursor_text()
                        .child(text),
                );
        }
        // The marker keeps its own column: a wrapped line continues under its text, and a line scrolled
        // sideways keeps its `+` / `-` in place (the terminal UI's layout).
        let marker = styled_text(&pieces(&spans[..1]), None, selection_bg);
        let (shown, selected) = shown_code(
            &self.rows,
            ix,
            half,
            pieces(&spans[1..]),
            selected,
            self.whitespace.then_some(self.colors.muted),
        );
        let text = styled_text(&shown, selected, selection_bg);
        let marker = div()
            .flex_none()
            .w(px(self.cw))
            .whitespace_nowrap()
            .child(marker);
        let text = div()
            .cursor_text()
            .debug_selector(move || format!("dtext-{ix}-{half}"))
            .child(text);
        // Side by side, the added or removed line's tint fills its half from the marker to the separator, as
        // high as the taller half; Inline, it sits behind the marker and the text only. Never behind the gutter.
        let code_area = if self.wrap {
            h_flex()
                .items_start()
                .min_w_0()
                .when(split, |d| d.flex_1())
                .when(!split, |d| d.flex_initial())
                .when_some(bg, |d, bg| d.bg(bg))
                .child(marker)
                .child(text.flex_1().min_w_0())
        } else {
            // One line per row: the text slides under a fixed frame by the sideways scroll, the gutter and the
            // marker stay.
            let (view_w, sx) = self.frame.unwrap_or((0.0, 0.0));
            let shifted = h_flex()
                .flex_none()
                .ml(px(-sx))
                .child(text.flex_none().whitespace_nowrap());
            // A line that goes on past the edge ends in `…` there, as the terminal UI's does.
            let half_w = if split { (view_w - 1.0) / 2.0 } else { view_w };
            let column = half_w - gutter_w.unwrap_or(0.0) - self.cw;
            let chars = self
                .rows
                .code_text(ix, half)
                .map_or(0, |t| t.chars().count());
            let cut = view_w > 0.0 && chars as f32 * self.cw > column + sx + 0.5;
            let behind = if banded {
                self.skin.selection
            } else {
                bg.unwrap_or(self.skin.bg)
            };
            // A line scrolled sideways starts with `«` in its first text cell: the gutter and the marker
            // never scroll, so it is the row's only sign it is not showing column 0 (the terminal UI's
            // `scroll_content`), kept even on a line too short to reach the view.
            let scrolled = (sx > 0.5).then(|| {
                let fg = pieces(&spans[1..])
                    .first()
                    .map_or(self.colors.text, |p| p.fg);
                div()
                    .debug_selector(move || format!("dscrolled-{ix}-{half}"))
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(self.cw))
                    .bg(behind)
                    .text_color(fg)
                    .child("\u{ab}")
            });
            let ellipsis = cut.then(|| {
                let fg = pieces(&spans[1..])
                    .last()
                    .map_or(self.colors.text, |p| p.fg);
                div()
                    .debug_selector(move || format!("dcut-{ix}-{half}"))
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(self.cw))
                    .bg(behind)
                    .text_color(fg)
                    .child("\u{2026}")
            });
            h_flex()
                .items_start()
                .min_w_0()
                .when(split, |d| d.flex_1().when_some(bg, |d, bg| d.bg(bg)))
                .when(!split, |d| d.flex_1())
                .child(marker.when(!split, |d| d.when_some(bg, |d, bg| d.bg(bg))))
                .child(
                    h_flex()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(shifted.when(!split, |d| d.when_some(bg, |d, bg| d.bg(bg))))
                        .children(scrolled)
                        .children(ellipsis),
                )
        };
        h_flex()
            .items_stretch()
            .min_h(px(line_h()))
            .children(gutter_el)
            .child(code_area)
    }

    /// Whether row `ix` carries the cursor's band or a line selection's.
    fn banded(&self, ix: usize) -> bool {
        ix == self.cursor || self.selection.is_some_and(|(a, b)| ix >= a && ix <= b)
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
            // The left edge keeps its room (the pointer's column maths counts it); the cursor is a band
            // across the row, a line selection a lighter one, as in the terminal UI.
            .border_l_2()
            .border_color(gpui_kit::transparent_black())
            .when(banded, |d| d.bg(skin.warning.opacity(0.18)))
            .when(selected, |d| d.bg(self.colors.range_bg))
            .when(ix == self.cursor, |d| d.bg(skin.selection))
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
            .font_family(crate::fonts::code_family())
            .font_weight(crate::fonts::code_weight())
            .text_size(px(text_px()))
            .line_height(px(line_h()));
        // One line per row: the row is laid out in the pane's frame, which stays in view while the content
        // scrolls sideways under it.
        let base = match self.frame {
            Some((view_w, sx)) => base.ml(px(sx)).w(px(view_w)).overflow_hidden(),
            None => base,
        };
        match &self.rows.lines[ix] {
            Line::Full(line) => base.child(self.half(line, ix, 0, false)).into_any_element(),
            Line::Split(left, right) => {
                let blank = || div().flex_1().min_w_0().min_h(px(line_h()));
                let side = |l: &Option<gitpoulpi_app::diff::StyledLine>, half: u8| match l {
                    Some(l) => self
                        .half(l, ix, half, true)
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden(),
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

#[cfg(test)]
mod tests {
    use super::super::rows::expand_tabs_at;
    use super::{visible_pieces, Piece};
    use gpui_kit::Hsla;

    fn piece(text: &str, fg: Hsla) -> Piece {
        Piece {
            text: text.to_string(),
            fg,
            bg: None,
            bold: false,
            italic: false,
            underline: false,
        }
    }

    #[test]
    fn a_tab_expands_to_the_next_stop_and_says_where() {
        let (text, tabs) = expand_tabs_at("a\tb\t\tc");
        assert_eq!(text, "a   b       c");
        assert_eq!(tabs, vec![1..4, 5..8, 8..12]);
        assert_eq!(expand_tabs_at("plain"), ("plain".to_string(), Vec::new()));
    }

    #[test]
    fn visible_whitespace_marks_spaces_tab_starts_and_the_end() {
        let (fg, glyph) = (gpui_kit::black(), gpui_kit::red());
        let (text, tabs) = expand_tabs_at("\tif a  b");
        let (shown, at) = visible_pieces(&[piece(&text, fg)], &tabs, glyph);
        let joined: String = shown.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(joined, "\u{2192}   if\u{00B7}a\u{00B7}\u{00B7}b\u{00AC}");
        // The glyphs take the glyph colour, the tab's other columns and the code keep theirs.
        let colour_of = |s: &str| shown.iter().find(|p| p.text.contains(s)).map(|p| p.fg);
        assert_eq!(colour_of("\u{2192}"), Some(glyph));
        assert_eq!(colour_of("if"), Some(fg));
        assert_eq!(
            shown.last().map(|p| (p.text.as_str(), p.fg)),
            Some(("\u{00AC}", glyph))
        );
        // A byte of the plain text maps onto the shown text: `i` (byte 4) after the 3-byte arrow and 3 spaces.
        assert_eq!(at[4], 6);
        assert_eq!(at[text.len()], joined.len() - '\u{00AC}'.len_utf8());
    }
}
