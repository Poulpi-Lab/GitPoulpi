//! Text selection and copying in the diff: the mouse selects text (drag, shift+click to extend) in the
//! half it started in, and `y` / `Ctrl+C` (or the palette's Copy commands) copy the selection, else the
//! line (or the `v` line range) under the cursor, else the hunk. The terminal UI's rules: Inline copies
//! every line of the range, Side by side copies the after column (the file as the change leaves it) and
//! falls back to the before column only when the range has no after line.
//!
//! The selection is in text columns of the code (past the gutter and the marker), found from the pointer
//! with the monospace cell width. With word wrap on, a wrapped line is treated as one line, so a drag
//! across its continuation rows is clamped to the line's end.

use std::ops::Range;

use gitpoulpi_app::diff::hunk_at;
use gitpoulpi_i18n::msg::diff_view as msg;
use gpui_kit::{ClipboardItem, Context, Pixels, Point};

use super::rows::{Line, Rows};
use super::DiffPane;

/// Which text a copy takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyWhat {
    /// The mouse text selection.
    Selection,
    /// The line under the cursor, or the lines a `v` selection covers.
    Line,
    /// Every line of the hunk under the cursor.
    Hunk,
}

/// A mouse text selection: `(row, column)` of both ends (columns in chars of the code text) and the half
/// of a Side by side row it lives in (always 0 in Inline).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSel {
    pub anchor: (usize, usize),
    pub head: (usize, usize),
    pub half: u8,
}

impl TextSel {
    fn ordered(&self) -> ((usize, usize), (usize, usize)) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    /// Nothing is selected (a click that did not drag).
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// The bytes of `text` (row `row`'s code text) the selection covers, `None` when it covers none.
    pub fn byte_range_in_row(&self, row: usize, text: &str) -> Option<Range<usize>> {
        let (a, b) = self.ordered();
        if row < a.0 || row > b.0 {
            return None;
        }
        let total = text.chars().count();
        let from = if row == a.0 { a.1.min(total) } else { 0 };
        let to = if row == b.0 { b.1.min(total) } else { total };
        if from >= to {
            return None;
        }
        let byte = |col: usize| text.char_indices().nth(col).map_or(text.len(), |(i, _)| i);
        Some(byte(from)..byte(to))
    }
}

impl Rows {
    /// The code text of half `half` of row `ix` (without gutter and marker); `None` for a header, a
    /// notice or a blank half.
    pub fn code_text(&self, ix: usize, half: u8) -> Option<String> {
        let line = match self.lines.get(ix)? {
            Line::Full(l) => l,
            Line::Split(l, r) => if half == 0 { l } else { r }.as_ref()?,
        };
        let (gutter, rest) = line.spans.split_first()?;
        if gutter.role != gitpoulpi_app::diff::DiffRole::Gutter {
            return None;
        }
        let (marker, content) = rest.split_first()?;
        if !super::rows::is_marker_role(marker.role) || marker.text.chars().count() != 1 {
            return None;
        }
        Some(content.iter().map(|s| s.text.as_str()).collect())
    }

    fn is_split(&self, ix: usize) -> bool {
        matches!(self.lines.get(ix), Some(Line::Split(..)))
    }

    /// The lines rows `from..=to` show: Inline every line, Side by side the after column, or the before
    /// column when the range has no after line.
    pub fn range_text(&self, from: usize, to: usize) -> Option<String> {
        let to = to.min(self.lines.len().checked_sub(1)?);
        let side = |half: u8| -> Vec<String> {
            (from..=to)
                .filter_map(|ix| self.code_text(ix, half))
                .collect()
        };
        let lines = if (from..=to).any(|ix| self.is_split(ix)) {
            let after = side(1);
            if after.is_empty() {
                side(0)
            } else {
                after
            }
        } else {
            side(0)
        };
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The text a mouse selection covers.
    pub fn selected_text(&self, sel: &TextSel) -> Option<String> {
        let (a, b) = sel.ordered();
        let mut lines = Vec::new();
        for row in a.0..=b.0 {
            let Some(text) = self.code_text(row, sel.half) else {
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
}

/// A one-line echo of what was copied.
fn preview(text: &str) -> String {
    const MAX: usize = 40;
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() > MAX {
        format!("{}...", flat.chars().take(MAX).collect::<String>())
    } else {
        flat.to_string()
    }
}

impl DiffPane {
    /// The column and half under the pointer on row `row`.
    fn text_cell(&self, row: usize, pos: Point<Pixels>) -> (usize, u8) {
        let b = self.body_bounds.get();
        let cw = self.cell_w.get().max(1.0);
        let left = b.origin.x.as_f32() + 2.0;
        let total = (b.size.width.as_f32() - 2.0).max(self.content_w.get());
        let x = pos.x.as_f32();
        let scroll = if self.wrap {
            0.0
        } else {
            self.hscroll.offset().x.as_f32()
        };
        let split = self.rows.is_split(row);
        let (half, start, gutter) = if split {
            let half_w = (total - 1.0) / 2.0;
            let right_start = left + half_w + 1.0;
            if x >= right_start {
                (1u8, right_start, 6.0)
            } else {
                (0u8, left, 6.0)
            }
        } else {
            (0u8, left, 12.0)
        };
        let text_x = start + (gutter + 1.0) * cw + scroll;
        let col = ((x - text_x) / cw).floor().max(0.0) as usize;
        (col, half)
    }

    /// Where the pointer must be to point at column `col` of half `half` of row `row` (the inverse of
    /// the pointer mapping): what a test or a pointer-less driver sends as a mouse position.
    pub fn text_point(&self, row: usize, col: usize, half: u8) -> Option<Point<Pixels>> {
        let item = self.list.bounds_for_item(self.item_of_row(row))?;
        let b = self.body_bounds.get();
        let cw = self.cell_w.get().max(1.0);
        let left = b.origin.x.as_f32() + 2.0;
        let total = (b.size.width.as_f32() - 2.0).max(self.content_w.get());
        let (start, gutter) = if self.rows.is_split(row) {
            let half_w = (total - 1.0) / 2.0;
            (if half == 0 { left } else { left + half_w + 1.0 }, 6.0)
        } else {
            (left, 12.0)
        };
        let scroll = if self.wrap {
            0.0
        } else {
            self.hscroll.offset().x.as_f32()
        };
        let x = start + (gutter + 1.0) * cw + scroll + (col as f32 + 0.5) * cw;
        Some(Point::new(
            gpui_kit::px(x),
            item.origin.y + item.size.height / 2.0,
        ))
    }

    /// A press on row `row`, as the terminal UI takes it: a plain click lands the cursor and drops any open
    /// line selection (a drag sweeps a new one, so a mis-click cannot leave a one-line selection behind), the
    /// same press starts a text selection, and a double click selects the word under the pointer at once.
    pub(super) fn press_row(
        &mut self,
        row: usize,
        pos: Point<Pixels>,
        double: bool,
        cx: &mut Context<Self>,
    ) {
        self.cursor = row.min(self.rows.lines.len().saturating_sub(1));
        self.anchor = None;
        self.line_drag = Some(row);
        self.text_sel = None;
        self.selecting = false;
        let on_code = self.rows.meta.get(row).is_some_and(|m| !m.header);
        if on_code {
            let (col, half) = self.text_cell(row, pos);
            if double {
                if let Some((from, to)) = self.word_at(row, half, col) {
                    self.text_sel = Some(TextSel {
                        anchor: (row, from),
                        head: (row, to),
                        half,
                    });
                }
            } else {
                self.text_sel = Some(TextSel {
                    anchor: (row, col),
                    head: (row, col),
                    half,
                });
                self.selecting = true;
            }
        }
        cx.notify();
    }

    /// The word (or run of blanks, or of punctuation) under column `col` of the code text of a row's half:
    /// the double-click rule, with the three classes the text fields use. `None` past the end of the line.
    fn word_at(&self, row: usize, half: u8, col: usize) -> Option<(usize, usize)> {
        let text = self.rows.code_text(row, half)?;
        let chars: Vec<char> = text.chars().collect();
        let class = gitpoulpi_app::text::caret::char_class(*chars.get(col)?);
        let same = |c: &char| gitpoulpi_app::text::caret::char_class(*c) == class;
        let start = col - chars[..col].iter().rev().take_while(|c| same(c)).count();
        let end = col + chars[col..].iter().take_while(|c| same(c)).count();
        Some((start, end))
    }

    /// The pointer moved over row `row` with the button down: the line selection grows from the row the press
    /// was on, and the text selection follows the pointer.
    pub(super) fn drag_row(&mut self, row: usize, pos: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(from) = self.line_drag.filter(|from| *from != row) {
            self.anchor = Some(from);
            self.cursor = row;
            cx.notify();
        }
        if !self.selecting {
            return;
        }
        let (col, _) = self.text_cell(row, pos);
        if let Some(sel) = self.text_sel.as_mut() {
            sel.head = (row, col);
            cx.notify();
        }
    }

    pub(super) fn release_text(&mut self, cx: &mut Context<Self>) {
        self.line_drag = None;
        self.selecting = false;
        if self.text_sel.is_some_and(|s| s.is_empty()) {
            self.text_sel = None;
            cx.notify();
        }
    }

    /// Selects from `(row, col)` to `(row, col)` in the half `half` (what a drag would do; for tests and
    /// the keyboard).
    pub fn select_text(
        &mut self,
        anchor: (usize, usize),
        head: (usize, usize),
        half: u8,
        cx: &mut Context<Self>,
    ) {
        self.text_sel = Some(TextSel { anchor, head, half });
        cx.notify();
    }

    /// The mouse text selection, when one is open and not empty.
    pub fn text_selection(&self) -> Option<TextSel> {
        self.text_sel.filter(|s| !s.is_empty())
    }

    /// The text of the open mouse selection.
    pub fn selected_text(&self) -> Option<String> {
        self.text_selection()
            .and_then(|sel| self.rows.selected_text(&sel))
    }

    pub fn clear_text_selection(&mut self, cx: &mut Context<Self>) {
        if self.text_sel.take().is_some() {
            cx.notify();
        }
    }

    /// What a copy of `what` takes, with the words that name it, or why there is nothing.
    pub fn copy_text(&self, what: CopyWhat) -> Result<(&'static str, String), &'static str> {
        match what {
            CopyWhat::Selection => self
                .selected_text()
                .map(|t| (msg::WHAT_SELECTION.get(), t))
                .ok_or(msg::NO_TEXT_SELECTED.get()),
            CopyWhat::Line => {
                let (from, to) = self.selection().unwrap_or((self.cursor, self.cursor));
                let label = if from == to {
                    msg::WHAT_LINE.get()
                } else {
                    msg::WHAT_LINES.get()
                };
                self.rows
                    .range_text(from, to)
                    .map(|t| (label, t))
                    .ok_or(msg::NO_TEXT_ROW.get())
            }
            CopyWhat::Hunk => {
                let no_hunk = gitpoulpi_i18n::msg::diff_actions::NO_HUNK.get();
                let hunk = hunk_at(&self.rows.meta, self.cursor).ok_or(no_hunk)?;
                let from = self.rows.meta.iter().position(|m| m.hunk == Some(hunk));
                let to = self.rows.meta.iter().rposition(|m| m.hunk == Some(hunk));
                match (from, to) {
                    (Some(from), Some(to)) => self
                        .rows
                        .range_text(from, to)
                        .map(|t| (msg::WHAT_HUNK.get(), t))
                        .ok_or(msg::NO_TEXT_HUNK.get()),
                    _ => Err(no_hunk),
                }
            }
        }
    }

    /// `y` / `Ctrl+C`: the selection when there is one, else the line (or `v` range) under the cursor.
    pub fn yank_what(&self) -> CopyWhat {
        if self.text_selection().is_some() {
            CopyWhat::Selection
        } else {
            CopyWhat::Line
        }
    }

    /// Puts what `what` takes on the clipboard and says so in the status line.
    pub fn copy(&mut self, what: CopyWhat, cx: &mut Context<Self>) {
        let said = match self.copy_text(what) {
            Ok((label, text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                gitpoulpi_i18n::msg::input::copied(label, preview(&text))
            }
            Err(why) => why.to_string(),
        };
        cx.emit(super::DiffPaneEvent::Say(said));
    }
}
