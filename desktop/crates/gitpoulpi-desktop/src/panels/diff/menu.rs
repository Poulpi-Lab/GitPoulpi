//! The diff's hunk menu: right-click on a row, or the menu key on the cursor row. The terminal UI's
//! `diff_hunk_context_entries` + `diff_copy_entries` row for row (same words, same order, same rules, same
//! conditions): the hunk's toggle (Stage or Unstage, worded for the open half) and Discard hunk, a rule and
//! the line rows when the row holds changed lines (or sits in the `v` selection), a rule, File History,
//! File Blame, Copy file path, a rule, then the Copy rows. On a commit's diff there is no index to act on,
//! so the staging and discarding rows are left off rather than shown inert.

use gitpoulpi_app::diff::{hunk_at, selected_lines};
use gitpoulpi_i18n::msg::diff_actions as msg;
use gpui_kit::{Context, Pixels, Point};

use super::{DiffPane, DiffPaneEvent, DiffSource};
use crate::commands::refs_ops::RefOp;
use crate::daemon::staging::PartOp;
use crate::ref_menu::Item;

/// What a row of the hunk menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOp {
    /// Stage or Unstage the hunk, whichever the open half implies.
    ToggleStage,
    DiscardHunk,
    /// Stage or Unstage the menu's lines.
    Lines,
    DiscardLines,
    FileHistory,
    FileBlame,
    CopyPath,
    CopySelection,
    CopyLine,
    CopyHunk,
}

/// The menu's rows for the open half: `staging` is `Some(true)` on the Unstaged half, `Some(false)` on the
/// Staged one and `None` on a commit's diff; `lines` is how many changed lines the rows cover.
pub fn items(staging: Option<bool>, lines: usize, has_text_selection: bool) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(staging) = staging {
        out.push(Item::act(
            if staging {
                msg::HUNK_STAGE.get()
            } else {
                msg::HUNK_UNSTAGE.get()
            }
            .to_string(),
            RefOp::DiffMenu(MenuOp::ToggleStage),
        ));
        if staging {
            out.push(Item::danger(
                msg::HUNK_DISCARD.get().to_string(),
                RefOp::DiffMenu(MenuOp::DiscardHunk),
            ));
        }
        if lines > 0 {
            out.push(Item::Separator);
            out.push(Item::act(
                match (staging, lines == 1) {
                    (true, true) => msg::MENU_STAGE_LINE.get().to_string(),
                    (true, false) => msg::menu_stage_lines(lines),
                    (false, true) => msg::MENU_UNSTAGE_LINE.get().to_string(),
                    (false, false) => msg::menu_unstage_lines(lines),
                },
                RefOp::DiffMenu(MenuOp::Lines),
            ));
            if staging {
                out.push(Item::danger(
                    if lines == 1 {
                        msg::MENU_DISCARD_LINE.get().to_string()
                    } else {
                        msg::menu_discard_lines(lines)
                    },
                    RefOp::DiffMenu(MenuOp::DiscardLines),
                ));
            }
        }
        out.push(Item::Separator);
    }
    let sp = gitpoulpi_i18n::msg::status_pane::FA_FILE_HISTORY.get();
    out.push(Item::act(
        sp.to_string(),
        RefOp::DiffMenu(MenuOp::FileHistory),
    ));
    out.push(Item::act(
        gitpoulpi_i18n::msg::status_pane::FA_FILE_BLAME
            .get()
            .to_string(),
        RefOp::DiffMenu(MenuOp::FileBlame),
    ));
    out.push(Item::act(
        gitpoulpi_i18n::msg::status_pane::FA_COPY_PATH
            .get()
            .to_string(),
        RefOp::DiffMenu(MenuOp::CopyPath),
    ));
    out.push(Item::Separator);
    if has_text_selection {
        out.push(Item::act(
            msg::COPY_SELECTION.get().to_string(),
            RefOp::DiffMenu(MenuOp::CopySelection),
        ));
    }
    out.push(Item::act(
        msg::COPY_LINE.get().to_string(),
        RefOp::DiffMenu(MenuOp::CopyLine),
    ));
    out.push(Item::act(
        msg::COPY_HUNK.get().to_string(),
        RefOp::DiffMenu(MenuOp::CopyHunk),
    ));
    out
}

impl DiffPane {
    /// The menu for row `row`: its caption and rows. The rows act on the open selection when the row is in
    /// it (as in any editor), else on the row alone; which rows is kept in the menu's target, so opening the
    /// menu moves nothing (not the cursor, not the selection), as in the terminal UI. `None` off every hunk.
    pub fn menu_for(&mut self, row: usize, _cx: &mut Context<Self>) -> Option<(String, Vec<Item>)> {
        let hunk = hunk_at(&self.rows.meta, row)?;
        let range = match self.selection() {
            Some((a, b)) if (a..=b).contains(&row) => (a, b),
            _ => (row, row),
        };
        self.menu_rows = Some(range);
        let lines = selected_lines(&self.rows.meta, range.0, range.1)
            .filter(|(h, _, _)| *h == hunk)
            .map_or(0, |(_, l, _)| l.len());
        let staging = match self.source {
            DiffSource::Commit => None,
            DiffSource::Unstaged => Some(true),
            DiffSource::Staged => Some(false),
        };
        Some((
            msg::menu_title(hunk.0),
            items(staging, lines, self.text_sel.is_some_and(|t| !t.is_empty())),
        ))
    }

    /// The rows the open hunk menu was made for: the hunk its first row is in, and the rows its line entries act
    /// on.
    pub fn menu_target(&self) -> Option<(usize, usize)> {
        self.menu_rows
    }

    /// The hunk menu's Stage / Unstage / Discard hunk row: the menu's own hunk, wherever the cursor is.
    pub fn menu_hunk(&mut self, op: PartOp, cx: &mut Context<Self>) {
        let row = self.menu_rows.map_or(self.cursor, |r| r.0);
        self.request_hunk_at(row, op, cx);
    }

    /// The hunk menu's line rows: the menu's own rows, wherever the cursor is.
    pub fn menu_lines(&mut self, op: PartOp, cx: &mut Context<Self>) {
        let range = self.menu_rows.unwrap_or((self.cursor, self.cursor));
        self.request_lines_in(range, op, cx);
    }

    /// The pointer asked for the menu of `row` at `at` (right click); the window shows it.
    pub fn ask_menu(&mut self, row: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        cx.emit(DiffPaneEvent::Menu { row, at });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .map(|i| match i {
                Item::Separator => "---".to_string(),
                other => other.label().to_string(),
            })
            .collect()
    }

    /// The terminal UI's own test, row for row (`diff_actions.rs`), with its Copy rows after.
    #[test]
    fn the_menu_has_the_terminal_uis_rows_in_its_order() {
        assert_eq!(
            labels(&items(Some(true), 1, false)),
            [
                "Stage hunk",
                "Discard hunk",
                "---",
                "Stage this line",
                "Discard this line",
                "---",
                "File History",
                "File Blame",
                "Copy file path",
                "---",
                "Copy line",
                "Copy hunk"
            ]
        );
        assert_eq!(
            labels(&items(Some(false), 3, true)),
            [
                "Unstage hunk",
                "---",
                "Unstage 3 lines",
                "---",
                "File History",
                "File Blame",
                "Copy file path",
                "---",
                "Copy selection",
                "Copy line",
                "Copy hunk"
            ]
        );
        assert_eq!(
            labels(&items(None, 2, false)),
            [
                "File History",
                "File Blame",
                "Copy file path",
                "---",
                "Copy line",
                "Copy hunk"
            ]
        );
    }
}
