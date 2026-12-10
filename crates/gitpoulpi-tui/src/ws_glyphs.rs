//! WS (`ui.diff_whitespace_glyphs`): a space drawn as `·`, a tab as `→` (its
//! other blanks up to the tab stop stay blank) and the end of a line as `¬`,
//! in the muted colour, on the diff and File View lines.
//!
//! Only the drawing changes. Each glyph takes exactly the one cell the blank
//! it stands for took, so every column, wrap point, hit rect and text
//! selection is the one the plain text has; a copy reads the real lines
//! (`DiffText`, `FileInsight::raw`), never the drawn cells. None of the three
//! has an emoji presentation.

use crate::th;
use ratatui::prelude::*;

/// A space.
pub(crate) const SPACE: char = '\u{00B7}';
/// The first cell of a tab.
pub(crate) const TAB: char = '\u{2192}';
/// The end of a line.
pub(crate) const EOL: char = '\u{00AC}';

/// `raw` with each tab expanded to the next `tab` stop like the plain
/// expansion (`diff_view::layout::expand_tabs`), a space as [`SPACE`] and a
/// tab's first cell as [`TAB`]: the same chars, cell for cell, as the plain
/// expansion, so the two can be indexed alike.
pub(crate) fn expand(raw: &str, tab: usize) -> String {
    let tab = tab.max(1);
    let mut out = String::with_capacity(raw.len());
    let mut col = 0usize;
    for ch in raw.chars() {
        match ch {
            '\t' => {
                let pad = tab - (col % tab);
                out.push(TAB);
                out.extend(std::iter::repeat_n(' ', pad - 1));
                col += pad;
            }
            ' ' => {
                out.push(SPACE);
                col += 1;
            }
            c => {
                out.push(c);
                col += crate::cell_text::char_cells(c);
            }
        }
    }
    out
}

/// A glyph char, as [`mute`] repaints it.
fn is_glyph(c: char) -> bool {
    matches!(c, SPACE | TAB | EOL)
}

/// `spans` with every glyph char split out into the muted colour, the
/// background (a changed line's tint, the selection) kept. A real `·`, `→`
/// or `¬` in the text is muted too while WS is on: harmless, and cheaper
/// than carrying a mask through the changed-word painting.
pub(crate) fn mute(spans: Vec<Span<'static>>) -> Vec<Span<'static>> {
    if !spans.iter().any(|s| s.content.chars().any(is_glyph)) {
        return spans;
    }
    let muted = th().ui.muted;
    let mut out = Vec::with_capacity(spans.len() * 2);
    for span in spans {
        if !span.content.chars().any(is_glyph) {
            out.push(span);
            continue;
        }
        let mut run = String::new();
        let mut run_glyph = false;
        for c in span.content.chars() {
            let g = is_glyph(c);
            if g != run_glyph && !run.is_empty() {
                let style = if run_glyph {
                    span.style.fg(muted)
                } else {
                    span.style
                };
                out.push(Span::styled(std::mem::take(&mut run), style));
            }
            run_glyph = g;
            run.push(c);
        }
        if !run.is_empty() {
            let style = if run_glyph {
                span.style.fg(muted)
            } else {
                span.style
            };
            out.push(Span::styled(run, style));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_keeps_the_cells_of_the_plain_expansion() {
        assert_eq!(expand("a b", 4), "a\u{b7}b");
        assert_eq!(expand("\tx", 4), "\u{2192}   x");
        assert_eq!(expand("ab\tx", 4), "ab\u{2192} x");
        for raw in ["\t a\t\tb ", "\u{4e2d}\tz", ""] {
            let glyphs = expand(raw, 4);
            let plain = crate::diff_view::expand_tabs_for_tests(raw);
            assert_eq!(glyphs.chars().count(), plain.chars().count(), "{raw:?}");
            assert_eq!(
                crate::cell_text::cells(&glyphs),
                crate::cell_text::cells(&plain),
                "{raw:?}"
            );
        }
    }

    #[test]
    fn mute_splits_only_the_glyphs_and_keeps_the_background() {
        let bg = Color::Rgb(1, 2, 3);
        let spans = mute(vec![Span::styled(
            format!("a{SPACE}{SPACE}b{EOL}"),
            Style::default().bg(bg),
        )]);
        let parts: Vec<(&str, Option<Color>)> =
            spans.iter().map(|s| (&*s.content, s.style.fg)).collect();
        let muted = Some(th().ui.muted);
        assert_eq!(
            parts,
            vec![
                ("a", None),
                ("\u{b7}\u{b7}", muted),
                ("b", None),
                ("\u{ac}", muted)
            ]
        );
        assert!(spans.iter().all(|s| s.style.bg == Some(bg)));
    }
}
