//! Multi-select in the commit's changed files (the terminal UI's `file_sel` on `FileList::Commit`): Ctrl+click
//! or Space toggles a row, Shift+click or Shift+Up/Down takes the range from the anchor, a plain click starts
//! over, Escape clears, Ctrl+A selects every file. A right click inside a selection of two or more opens the
//! selection's menu (`pane_menu`, `PaneKind::Selection`). The selection is the shared
//! `gitpoulpi_app::file_selection::FileSelection`, kept next to the list's own cursor.

use std::path::{Path, PathBuf};

use gitpoulpi_app::file_selection::{FileList, ListRows, SelRow};
use gpui_kit::{Context, Modifiers, Pixels, Point};

use super::{RightEvent, RightPanel};

impl RightPanel {
    /// The rows of the files list as the selection reads them.
    fn commit_list_rows(&self) -> ListRows {
        ListRows {
            rows: self
                .rows
                .iter()
                .map(|r| SelRow {
                    path: PathBuf::from(&r.path),
                    folder: r.folder,
                })
                .collect(),
            files: self
                .rows
                .iter()
                .filter(|r| !r.folder)
                .map(|r| PathBuf::from(&r.path))
                .collect(),
        }
    }

    /// The row index of the single cursor (the file whose diff is open or was last clicked).
    pub(super) fn commit_cursor_row(&self) -> Option<usize> {
        let ix = self.selected?;
        self.rows.iter().position(|r| r.ix == ix && !r.folder)
    }

    /// Whether the row `path` is highlighted as part of the selection.
    pub fn commit_row_picked(&self, path: &str, folder: bool) -> bool {
        self.commit_sel
            .contains(FileList::Commit, Path::new(path), folder)
    }

    /// The selected files, in the list's order.
    pub fn commit_selected_paths(&self) -> Vec<String> {
        self.commit_sel
            .files_in_order(&self.commit_list_rows())
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    /// Whether two or more files are selected in the commit's list.
    pub fn commit_selection_gathered(&self) -> bool {
        self.commit_sel.list() == Some(FileList::Commit) && self.commit_selected_paths().len() >= 2
    }

    /// A click on row `i` of the commit's files with `m` held: Shift takes the range, Ctrl toggles, a plain
    /// click starts over and opens the file's diff (a folder row does nothing then).
    pub(super) fn click_commit_row(&mut self, i: usize, m: Modifiers, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(i).cloned() else {
            return;
        };
        let list = self.commit_list_rows();
        let cursor = self.commit_cursor_row();
        if m.shift {
            self.commit_sel
                .extend_to(FileList::Commit, &list, i, cursor);
            return cx.notify();
        }
        if m.control || m.platform {
            self.commit_sel.toggle(FileList::Commit, &list, i, cursor);
            return cx.notify();
        }
        if row.folder {
            return;
        }
        self.commit_sel
            .reset_to(FileList::Commit, Some(PathBuf::from(&row.path)));
        self.click_commit_file(row.ix, cx);
    }

    /// A right click on a row of the commit's files: a row inside a selection acts on all of it, any other
    /// row starts the selection over.
    pub(super) fn commit_row_right_click(
        &mut self,
        path: &str,
        folder: bool,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.commit_selection_gathered() && self.commit_row_picked(path, folder) {
            cx.emit(RightEvent::SelectionMenu {
                list: crate::pane_menu::PaneList::Commit,
                at,
            });
            return true;
        }
        self.commit_sel.clear();
        false
    }

    /// A right click under the rows: the selection's menu when there is one, else the empty area's.
    pub(super) fn commit_empty_right_click(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.commit_selection_gathered() {
            cx.emit(RightEvent::SelectionMenu {
                list: crate::pane_menu::PaneList::Commit,
                at,
            });
        } else {
            cx.emit(RightEvent::FilesEmptyMenu { at });
        }
    }

    /// Space: flips the cursor row.
    pub(super) fn toggle_cursor_row(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.commit_cursor_row() else {
            return false;
        };
        let list = self.commit_list_rows();
        self.commit_sel
            .toggle(FileList::Commit, &list, at, Some(at));
        cx.notify();
        true
    }

    /// Shift+Up / Shift+Down: the range from the anchor to the neighbour of the cursor.
    pub(super) fn extend_cursor_row(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let files: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.folder)
            .map(|(i, _)| i)
            .collect();
        if files.is_empty() {
            return false;
        }
        let cursor = self.commit_cursor_row();
        let at = cursor
            .and_then(|c| files.iter().position(|f| *f == c))
            .map_or(0, |p| {
                (p as isize + delta).clamp(0, files.len() as isize - 1) as usize
            });
        let target = files[at];
        let list = self.commit_list_rows();
        self.commit_sel
            .extend_to(FileList::Commit, &list, target, cursor);
        self.selected = self.rows.get(target).map(|r| r.ix);
        cx.notify();
        true
    }

    /// Ctrl+A: every file of the list.
    pub(super) fn select_all_commit_files(&mut self, cx: &mut Context<Self>) -> bool {
        let list = self.commit_list_rows();
        if list.files.is_empty() {
            return false;
        }
        self.commit_sel.select_all(FileList::Commit, &list);
        cx.notify();
        true
    }

    /// Escape: forgets the selection; `false` when there was none.
    pub(super) fn clear_commit_selection(&mut self, cx: &mut Context<Self>) -> bool {
        if self.commit_sel.is_empty() {
            return false;
        }
        self.commit_sel.clear();
        cx.notify();
        true
    }
}
