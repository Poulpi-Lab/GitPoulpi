//! Colours and small helpers the file views share.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use gitpoulpi_app::diff::SyntaxStyle;
use gitpoulpi_app::highlight::Run;
use gpui_kit::{
    px, FontStyle, FontWeight, HighlightStyle, Hsla, SharedString, StyledText, TextRun, Window,
};

use crate::fonts;
use crate::panels::diff::syntax::Syntax;

/// Size of the code text in the File View and Blame.
pub const TEXT_PX: f32 = 12.0;
/// Height of one text row.
pub const LINE_H: f32 = 18.0;
/// The text and row sizes at the window's zoom.
pub fn line_h() -> f32 {
    // The Code font's size scales the row with the text (`fonts::code_scale`).
    crate::zoom::scale((LINE_H * crate::fonts::code_scale()).round())
}
pub fn text_px() -> f32 {
    crate::zoom::scale(TEXT_PX * crate::fonts::code_scale())
}

/// The width of one monospace character at [`TEXT_PX`].
pub fn char_width(window: &Window) -> f32 {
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

/// An author's stable colour, from the address (the same author is the same colour in every view).
pub fn author_color(email: &str, name: &str) -> Hsla {
    let key = if email.is_empty() { name } else { email };
    let mut h: u32 = 2_166_136_261;
    for b in key.to_lowercase().bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    gpui_kit::hsla((h % 360) as f32 / 360.0, 0.55, 0.52, 1.0)
}

/// The age heatmap: cold blue (old) through yellow to a warm red-orange (recent).
pub fn heat_color(heat: f32) -> Hsla {
    const STOPS: [(f32, f32, f32); 3] = [
        (60.0, 110.0, 220.0),
        (230.0, 200.0, 70.0),
        (240.0, 95.0, 60.0),
    ];
    let h = heat.clamp(0.0, 1.0) * 2.0;
    let (a, b, t) = if h < 1.0 {
        (STOPS[0], STOPS[1], h)
    } else {
        (STOPS[1], STOPS[2], h - 1.0)
    };
    let mix = |x: f32, y: f32| (x + (y - x) * t).round() as u32;
    let (r, g, bl) = (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2));
    gpui_kit::rgb((r << 16) | (g << 8) | bl).into()
}

/// Seconds since the epoch, for the relative ages.
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The syntax highlighter of `lines` (`None` for a file with no grammar).
pub fn syntax_for(path: &Path, lines: &[String]) -> Option<Arc<Syntax>> {
    Syntax::new(path, Vec::new(), lines.to_vec()).map(Arc::new)
}

/// One code line as text with its syntax colours (`runs` over the line's bytes) on `bg`, and the bytes
/// `selected` covers on the text selection colour.
pub fn code_text(
    text: &str,
    runs: Option<&[Run]>,
    bg: Hsla,
    fg: Hsla,
    selected: Option<(Range<usize>, Hsla)>,
) -> StyledText {
    let shown = SharedString::from(if text.is_empty() { " " } else { text }.to_string());
    let mut highlights = Vec::new();
    if let Some(runs) = runs {
        let mut at = 0usize;
        for run in runs {
            let end = (at + run.len).min(shown.len());
            if let Some(style) = run.style.as_ref().filter(|_| end > at) {
                highlights.push((at..end, highlight(style, bg, fg)));
            }
            at = end;
        }
    }
    let highlights = match selected {
        Some((range, color)) => with_selection(highlights, range, color, shown.len()),
        None => highlights,
    };
    StyledText::new(shown).with_highlights(highlights)
}

/// `highlights` (in order, not overlapping) with `range` laid on `color` as well.
fn with_selection(
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    range: Range<usize>,
    color: Hsla,
    len: usize,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut out = Vec::new();
    let mut emit = |r: Range<usize>, style: Option<HighlightStyle>| {
        let cuts = [
            (r.start, r.end.min(range.start), false),
            (r.start.max(range.start), r.end.min(range.end), true),
            (r.start.max(range.end), r.end, false),
        ];
        for (a, b, lit) in cuts {
            if a >= b {
                continue;
            }
            if lit {
                let mut s = style.unwrap_or_default();
                s.background_color = Some(color);
                out.push((a..b, s));
            } else if let Some(s) = style {
                out.push((a..b, s));
            }
        }
    };
    let mut at = 0;
    for (r, style) in highlights {
        emit(at..r.start, None);
        at = r.end;
        emit(r, Some(style));
    }
    emit(at..len, None);
    out
}

fn highlight(style: &SyntaxStyle, bg: Hsla, fg: Hsla) -> HighlightStyle {
    HighlightStyle {
        color: Some(crate::theme::syntax::readable(style, bg, fg)),
        font_weight: style.bold.then_some(FontWeight::BOLD),
        font_style: style.italic.then_some(FontStyle::Italic),
        ..HighlightStyle::default()
    }
}
