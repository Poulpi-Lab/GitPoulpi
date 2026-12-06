//! Text selection in the File View and Blame (and so in the File History, which shows them): the terminal
//! UI's file-content rules (`text_select`), on the diff's model ([`TextSel`]).
//!
//! - a drag over the code selects it, painted in the theme's `ui.text_selection_bg`; only the code is ever
//!   selected (no line number, no blame annotation), a drag from the gutter takes whole lines;
//! - the press still picks the row (a plain click keeps its action), and a drag is never a click;
//! - a double click selects the word under the pointer;
//! - `Ctrl+C` / `y` copy the selection, the rows joined with line breaks, with the terminal UI's words
//!   ("copied the selection (...)"), else the cursor line;
//! - `Esc` drops the selection first, the view stays.
//!
//! The selection is kept in the text (row, char column), so it survives a scroll. A column is found from
//! the pointer with the painted text's own layout, so a tab or a wide char is one column.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{ClipboardItem, Context, Pixels, Point, TextLayout};

use super::insight::InsightPanel;
use super::ViewEvent;
use crate::panels::diff::TextSel;
use crate::util::select_text::preview;

/// The layouts of the code of the rows painted last, by row (where a test points the mouse).
pub(super) type Painted = Rc<RefCell<HashMap<usize, TextLayout>>>;

/// Where the pointer at `x` is in the code `text` laid out as `layout`: the char boundary nearest to it
/// (a press left of the text is column 0, right of it the line's end), and the char under it (`None` off
/// the glyphs).
pub(super) fn cols_at(layout: &TextLayout, text: &str, x: Pixels) -> (usize, Option<usize>) {
    let mut nearest = (0usize, f32::MAX);
    let mut under = None;
    let bounds: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .collect();
    let at = |byte: usize| layout.position_for_index(byte).map(|p| p.x);
    for (col, &byte) in bounds.iter().enumerate() {
        let Some(bx) = at(byte) else { continue };
        let d = (bx - x).as_f32().abs();
        if d < nearest.1 {
            nearest = (col, d);
        }
        if let Some(next) = bounds.get(col + 1).and_then(|&b| at(b)) {
            if x >= bx && x < next {
                under = Some(col);
            }
        }
    }
    (nearest.0, under)
}

impl InsightPanel {
    /// A left press on row `row`, at column `col` (`under`: the char under the pointer). It starts a text
    /// selection; a double click selects the word under the pointer at once.
    pub(super) fn press_text(
        &mut self,
        row: usize,
        col: usize,
        under: Option<usize>,
        double: bool,
        cx: &mut Context<Self>,
    ) {
        self.text_sel = None;
        self.selecting = false;
        if self.line_text(row).is_none() {
            return cx.notify();
        }
        if double {
            if let Some((from, to)) = under.and_then(|c| self.word_at(row, c)) {
                self.text_sel = Some(TextSel {
                    anchor: (row, from),
                    head: (row, to),
                    half: 0,
                });
            }
        } else {
            // The char under the press is the selection's first (the terminal's cells are inclusive).
            let at = (row, under.unwrap_or(col));
            self.press_at = at;
            self.text_sel = Some(TextSel {
                anchor: at,
                head: at,
                half: 0,
            });
            self.selecting = true;
        }
        cx.notify();
    }

    /// The pointer moved over row `row` with the button down: column `col` is the nearest char boundary,
    /// `under` the char under the pointer. As in the terminal UI both the char pressed and the char under
    /// the pointer are selected, whichever way the drag goes.
    pub(super) fn drag_text(
        &mut self,
        row: usize,
        col: usize,
        under: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if !self.selecting {
            return;
        }
        let press = self.press_at;
        let (anchor, head) = match under {
            Some(u) if (row, u) >= press => (press, (row, u + 1)),
            Some(u) => ((press.0, press.1 + 1), (row, u)),
            None if (row, col) >= press => (press, (row, col)),
            None => ((press.0, press.1 + 1), (row, col)),
        };
        if let Some(sel) = self.text_sel.as_mut() {
            if (sel.anchor, sel.head) != (anchor, head) {
                sel.anchor = anchor;
                sel.head = head;
                cx.notify();
            }
        }
    }

    /// The button is up: a press that did not drag leaves no selection.
    pub(super) fn release_text(&mut self, cx: &mut Context<Self>) {
        if !self.selecting {
            return;
        }
        self.selecting = false;
        if self.text_sel.is_some_and(|s| s.is_empty()) {
            self.text_sel = None;
            cx.notify();
        }
    }

    /// The word (or run of blanks, or of punctuation) of row `row` at column `col`: the classes the text
    /// fields use, as the diff's double click.
    fn word_at(&self, row: usize, col: usize) -> Option<(usize, usize)> {
        let text = self.line_text(row)?;
        let chars: Vec<char> = text.chars().collect();
        let class = gitpoulpi_app::text::caret::char_class(*chars.get(col)?);
        let same = |c: &char| gitpoulpi_app::text::caret::char_class(*c) == class;
        let start = col - chars[..col].iter().rev().take_while(|c| same(c)).count();
        let end = col + chars[col..].iter().take_while(|c| same(c)).count();
        Some((start, end))
    }

    /// The open text selection, when it covers something.
    pub fn text_selection(&self) -> Option<TextSel> {
        self.text_sel.filter(|s| !s.is_empty())
    }

    /// Selects from `anchor` to `head` (`(row, column)`), what a drag would (tests).
    pub fn select_text(
        &mut self,
        anchor: (usize, usize),
        head: (usize, usize),
        cx: &mut Context<Self>,
    ) {
        self.text_sel = Some(TextSel {
            anchor,
            head,
            half: 0,
        });
        cx.notify();
    }

    /// Drops the text selection; `true` when there was one (`Esc` takes it first).
    pub fn clear_text_selection(&mut self, cx: &mut Context<Self>) -> bool {
        self.selecting = false;
        let had = self.text_sel.take().is_some_and(|s| !s.is_empty());
        cx.notify();
        had
    }

    /// The text the selection covers: the rows' code joined with line breaks (the lines the drag crossed
    /// whole, the end rows cut where it began and ended).
    pub fn selected_text(&self) -> Option<String> {
        let sel = self.text_selection()?;
        let (a, b) = if sel.anchor <= sel.head {
            (sel.anchor, sel.head)
        } else {
            (sel.head, sel.anchor)
        };
        let mut lines = Vec::new();
        for row in a.0..=b.0 {
            let Some(text) = self.line_text(row) else {
                continue;
            };
            match sel.byte_range_in_row(row, &text) {
                Some(r) => lines.push(text[r].to_string()),
                None if row != a.0 && row != b.0 => lines.push(String::new()),
                None => {}
            }
        }
        let joined = lines.join("\n");
        (!joined.is_empty()).then_some(joined)
    }

    /// Where the pointer must be to point at column `col` of row `row`'s code: the middle of that char (the
    /// line's end for `col` past it). `None` when the row is not painted.
    pub fn text_point(&self, row: usize, col: usize) -> Option<Point<Pixels>> {
        let text = self.line_text(row)?;
        let layouts = self.painted.borrow();
        let layout = layouts.get(&row)?;
        let byte = |c: usize| text.char_indices().nth(c).map_or(text.len(), |(i, _)| i);
        let start = layout.position_for_index(byte(col))?;
        let end = layout
            .position_for_index(byte(col + 1))
            .filter(|_| col < text.chars().count())
            .unwrap_or(start);
        Some(Point::new(
            (start.x + end.x) / 2.0,
            start.y + layout.line_height() / 2.0,
        ))
    }

    /// `y` / `Ctrl+C`: the text selection when there is one, else the cursor line, and the status line says
    /// what went to the clipboard (the terminal UI's `FileInsight::yank`).
    pub fn copy_row(&mut self, cx: &mut Context<Self>) {
        self.copy_what(true, cx);
    }

    /// The palette's `Copy Line`: the cursor line, whatever is selected (the terminal UI's
    /// `FileInsight::copy_line`).
    pub fn copy_line(&mut self, cx: &mut Context<Self>) {
        self.copy_what(false, cx);
    }

    fn copy_what(&mut self, selection_first: bool, cx: &mut Context<Self>) {
        let what = match self.selected_text().filter(|_| selection_first) {
            Some(text) => Some((gitpoulpi_i18n::msg::diff_view::WHAT_SELECTION.get(), text)),
            None => self
                .line_text(self.cursor)
                .map(|t| (gitpoulpi_i18n::msg::diff_view::WHAT_LINE.get(), t)),
        };
        match what {
            Some((label, text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                cx.emit(ViewEvent::Say(gitpoulpi_i18n::msg::input::copied(
                    label,
                    preview(&text),
                )));
            }
            None => cx.emit(ViewEvent::Say(
                gitpoulpi_i18n::msg::file_view::NO_TEXT_HERE
                    .get()
                    .to_string(),
            )),
        }
    }
}
