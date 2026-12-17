//! The platform's text input protocol for a text surface: UTF-16 positions, typed text, committed and
//! composing (marked) text of an input method, the selection an input method sets, and where the
//! composition sits on screen. [`impl_text_input!`] implements `EntityInputHandler` for a host by
//! delegation to these functions.

use std::ops::Range;

use gitpoulpi_app::text::doc::{visual_col_in, DocKey, Group};
use gitpoulpi_app::text::Op;
use gpui_kit::{px, Bounds, Context, Pixels, Point, UTF16Selection};

use super::surface::{line_h, TextHost};

// -- UTF-16 positions: the input protocol counts in UTF-16 code units ----------------------------------

fn utf16_of(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())]
        .chars()
        .map(char::len_utf16)
        .sum()
}

fn byte_of(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        if units >= utf16 {
            return i;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn utf16_range(text: &str, r: &Range<usize>) -> Range<usize> {
    utf16_of(text, r.start)..utf16_of(text, r.end)
}

fn byte_range(text: &str, r: &Range<usize>) -> Range<usize> {
    byte_of(text, r.start)..byte_of(text, r.end)
}

// -- text input -----------------------------------------------------------------------------------------

/// Inserts `text` at the caret, replacing the selection, as one change where it can.
///
/// The document finds *where* a change happened by diffing, and an insertion whose first character
/// equals the character after the caret (typing `fn six() {}` in front of `fn seven() {}`) is ambiguous to
/// that diff: it reports the change shifted past the start, which would leave it outside the merge region
/// it belongs to. A single character is never ambiguous. So whenever the text's first character equals
/// the one after the caret, that one character goes in alone first, and the rest follows as one change
/// (usually the whole of it: the next character no longer matches). Each piece is its own undo step.
pub fn insert_str<H: TextHost>(h: &mut H, text: &str) {
    let clean = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut rest: &str = &clean;
    let mut selection_replaced = false;
    while let Some(first) = rest.chars().next() {
        let doc = h.doc();
        let from = if selection_replaced {
            doc.cursor()
        } else {
            doc.selection().map_or(doc.cursor(), |(a, _)| a)
        };
        if doc.text()[from..].starts_with(first) {
            let c = first;
            h.edit(|doc| {
                if c == '\n' {
                    doc.insert_text("\n");
                } else {
                    doc.apply_key(
                        DocKey::Caret {
                            op: Some(Op::Insert(c)),
                            group: Group::Typing,
                        },
                        false,
                    );
                }
            });
            rest = &rest[first.len_utf8()..];
            selection_replaced = true;
        } else {
            let piece = rest;
            h.edit(|doc| doc.insert_text(piece));
            break;
        }
    }
}

/// Types `text` at the caret (replacing the selection), as keys.
pub fn type_text<H: TextHost>(h: &mut H, text: &str) {
    if text.chars().count() == 1 {
        let c = text.chars().next().unwrap_or(' ');
        h.edit(|doc| {
            if c == '\n' || c == '\r' {
                doc.apply_key(DocKey::Enter, false)
            } else {
                doc.apply_key(
                    DocKey::Caret {
                        op: Some(Op::Insert(c)),
                        group: Group::Typing,
                    },
                    false,
                )
            }
        });
    } else {
        insert_str(h, text);
    }
}

/// `replace_text_in_range`: the input method commits `text` over `range` (UTF-16, or the marked text, or
/// the selection).
pub fn ime_replace<H: TextHost>(
    h: &mut H,
    range: Option<Range<usize>>,
    text: &str,
    cx: &mut Context<H>,
) {
    if !h.editable() {
        return;
    }
    let target = range
        .map(|r| byte_range(h.doc().text(), &r))
        .or_else(|| h.surface().marked.clone());
    if let Some(r) = target {
        h.caret_doc().select_range(r.start, r.end);
    }
    let composing = h.surface_mut().marked.take().is_some();
    if composing || text.chars().count() != 1 {
        insert_str(h, text);
    } else {
        type_text(h, text);
    }
    h.surface_mut().follow = true;
    h.edited(cx);
    cx.notify();
}

/// `replace_and_mark_text_in_range`: the input method shows `new_text` as composition text.
pub fn ime_mark<H: TextHost>(
    h: &mut H,
    range: Option<Range<usize>>,
    new_text: &str,
    new_selected: Option<Range<usize>>,
    cx: &mut Context<H>,
) {
    if !h.editable() {
        return;
    }
    let target = range
        .map(|r| byte_range(h.doc().text(), &r))
        .or_else(|| h.surface().marked.clone());
    if let Some(r) = target {
        h.caret_doc().select_range(r.start, r.end);
    }
    let start = h.doc().selection().map_or(h.doc().cursor(), |(a, _)| a);
    insert_str(h, new_text);
    let end = start + new_text.len();
    h.surface_mut().marked = (!new_text.is_empty()).then_some(start..end);
    if let Some(sel) = new_selected {
        let (a, b) = (
            start + byte_of(new_text, sel.start),
            start + byte_of(new_text, sel.end),
        );
        h.caret_doc().select_range(a, b);
    }
    h.surface_mut().follow = true;
    h.edited(cx);
    cx.notify();
}

pub fn ime_text<H: TextHost>(
    h: &mut H,
    range: Range<usize>,
    adjusted: &mut Option<Range<usize>>,
) -> Option<String> {
    let text = h.doc().text();
    let r = byte_range(text, &range);
    *adjusted = Some(utf16_range(text, &r));
    Some(text[r].to_string())
}

pub fn ime_selection<H: TextHost>(h: &mut H) -> Option<UTF16Selection> {
    let doc = h.doc();
    let text = doc.text();
    let cursor = doc.cursor();
    let (a, b) = doc.selection().unwrap_or((cursor, cursor));
    Some(UTF16Selection {
        range: utf16_of(text, a)..utf16_of(text, b),
        reversed: doc.selection().is_some() && cursor == a,
    })
}

/// `set_selected_text_range`: the input method moves the selection.
pub fn ime_select<H: TextHost>(h: &mut H, range: Range<usize>) {
    let r = byte_range(h.doc().text(), &range);
    h.caret_doc().select_range(r.start, r.end);
}

pub fn ime_marked<H: TextHost>(h: &H) -> Option<Range<usize>> {
    let marked = h.surface().marked.clone()?;
    Some(utf16_range(h.doc().text(), &marked))
}

/// Where the composition text is, for the input method's candidate window.
pub fn ime_bounds<H: TextHost>(
    h: &mut H,
    range: Range<usize>,
    element_bounds: Bounds<Pixels>,
) -> Option<Bounds<Pixels>> {
    let cw = h.surface().cw.get();
    let gutter = h.surface().gutter.get() as f32 * cw;
    let (top, left) = (h.surface().top, h.surface().left);
    let doc = h.doc();
    let at = byte_of(doc.text(), range.start).min(doc.text().len());
    let line = doc.line_of(at);
    let col = visual_col_in(doc.line(line), at - doc.line_start(line), doc.tab_cols());
    let row = line.saturating_sub(top) as f32;
    let x = gutter + col.saturating_sub(left) as f32 * cw;
    let width = (range.end.saturating_sub(range.start)).max(1) as f32 * cw;
    Some(Bounds::new(
        Point::new(
            element_bounds.origin.x + px(x),
            element_bounds.origin.y + px(row * line_h()),
        ),
        gpui_kit::size(px(width), px(line_h())),
    ))
}

/// Implements the platform's text input protocol for a [`TextHost`] by delegation to this module.
#[macro_export]
macro_rules! impl_text_input {
    ($ty:ty) => {
        impl gpui_kit::EntityInputHandler for $ty {
            fn text_for_range(
                &mut self,
                range: std::ops::Range<usize>,
                adjusted_range: &mut Option<std::ops::Range<usize>>,
                _window: &mut gpui_kit::Window,
                _cx: &mut gpui_kit::Context<Self>,
            ) -> Option<String> {
                $crate::panels::editor::ime::ime_text(self, range, adjusted_range)
            }
            fn selected_text_range(
                &mut self,
                _ignore_disabled_input: bool,
                _window: &mut gpui_kit::Window,
                _cx: &mut gpui_kit::Context<Self>,
            ) -> Option<gpui_kit::UTF16Selection> {
                $crate::panels::editor::ime::ime_selection(self)
            }
            fn marked_text_range(
                &self,
                _window: &mut gpui_kit::Window,
                _cx: &mut gpui_kit::Context<Self>,
            ) -> Option<std::ops::Range<usize>> {
                $crate::panels::editor::ime::ime_marked(self)
            }
            fn unmark_text(
                &mut self,
                _window: &mut gpui_kit::Window,
                cx: &mut gpui_kit::Context<Self>,
            ) {
                $crate::panels::editor::surface::TextHost::surface_mut(self).marked = None;
                cx.notify();
            }
            fn replace_text_in_range(
                &mut self,
                range: Option<std::ops::Range<usize>>,
                text: &str,
                _window: &mut gpui_kit::Window,
                cx: &mut gpui_kit::Context<Self>,
            ) {
                $crate::panels::editor::ime::ime_replace(self, range, text, cx)
            }
            fn replace_and_mark_text_in_range(
                &mut self,
                range: Option<std::ops::Range<usize>>,
                new_text: &str,
                new_selected_range: Option<std::ops::Range<usize>>,
                _window: &mut gpui_kit::Window,
                cx: &mut gpui_kit::Context<Self>,
            ) {
                $crate::panels::editor::ime::ime_mark(self, range, new_text, new_selected_range, cx)
            }
            fn bounds_for_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                element_bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
                _window: &mut gpui_kit::Window,
                _cx: &mut gpui_kit::Context<Self>,
            ) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
                $crate::panels::editor::ime::ime_bounds(self, range_utf16, element_bounds)
            }
            fn set_selected_text_range(
                &mut self,
                range_utf16: std::ops::Range<usize>,
                _window: &mut gpui_kit::Window,
                cx: &mut gpui_kit::Context<Self>,
            ) {
                $crate::panels::editor::ime::ime_select(self, range_utf16);
                cx.notify();
            }
            fn character_index_for_point(
                &mut self,
                _point: gpui_kit::Point<gpui_kit::Pixels>,
                _window: &mut gpui_kit::Window,
                _cx: &mut gpui_kit::Context<Self>,
            ) -> Option<usize> {
                None
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_positions_count_code_units_not_bytes() {
        let text = "a\u{00e9}\u{1F600}b";
        // 'a' 1 byte, e-acute 2 bytes, emoji 4 bytes (2 UTF-16 units).
        assert_eq!(utf16_of(text, 0), 0);
        assert_eq!(utf16_of(text, 1), 1);
        assert_eq!(utf16_of(text, 3), 2);
        assert_eq!(utf16_of(text, 7), 4);
        assert_eq!(byte_of(text, 2), 3);
        assert_eq!(byte_of(text, 4), 7);
        assert_eq!(byte_of(text, 99), text.len());
    }
}
