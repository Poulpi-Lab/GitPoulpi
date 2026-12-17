//! Staging from the working-changes lists: stage, unstage, discard, the selection gestures and the
//! keyboard. Every method here is what a command, a button, a key or a drop ends in, so they all behave
//! alike; each one submits at most one action, which is one entry of the undo journal.
//!
//! Stage and unstage never ask. Discard always asks first (the terminal UI's rule: it cannot be taken
//! back by anything but the journal's Undo of the *next* action, and untracked files are gone for good),
//! saying how many files and how many are untracked.

use std::path::PathBuf;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_app::palette::vocab::tree_fold::TreeFold;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Focusable as _, KeyDownEvent, Modifiers, Window};

use super::status::{conflicts, section_paths, section_rows, ListView};
use super::{Mode, RightPanel};
use crate::daemon::staging;
use crate::dialogs;

/// What a drag from one list carries to the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedFiles {
    pub from: StatusSection,
    pub paths: Vec<String>,
}

impl RightPanel {
    /// The rows shown for `section` and every file it holds.
    pub(super) fn section_view(
        &self,
        section: StatusSection,
    ) -> (Vec<super::FileRow>, Vec<String>) {
        (
            section_rows(
                &self.status,
                section,
                self.status_tree,
                &self.collapsed,
                self.folders_first,
            ),
            section_paths(&self.status, section),
        )
    }

    /// The files `section` shows as rows (folders left out), in display order.
    pub fn row_paths(&self, section: StatusSection) -> Vec<String> {
        self.section_view(section)
            .0
            .into_iter()
            .filter(|r| !r.folder)
            .map(|r| r.path)
            .collect()
    }

    /// The paths of every row of `section` in order, the folder rows (Tree mode) included.
    pub fn all_row_paths(&self, section: StatusSection) -> Vec<String> {
        self.section_view(section)
            .0
            .into_iter()
            .map(|r| r.path)
            .collect()
    }

    /// How many files `section` lists.
    pub fn section_len(&self, section: StatusSection) -> usize {
        section_paths(&self.status, section).len()
    }

    /// How many files are conflicted.
    pub fn conflict_count(&self) -> usize {
        conflicts(&self.status)
    }

    /// The conflicted paths, in the list's order.
    pub fn conflicted_paths(&self) -> Vec<PathBuf> {
        self.status
            .files
            .iter()
            .filter(|e| gitpoulpi_app::status_rows::entry_is_conflicted(e))
            .map(|e| e.path.clone())
            .collect()
    }

    /// Whether `path` is conflicted.
    pub fn is_conflicted(&self, path: &str) -> bool {
        self.status.files.iter().any(|e| {
            e.path.to_string_lossy() == path && gitpoulpi_app::status_rows::entry_is_conflicted(e)
        })
    }

    /// The paths the selection (or the cursor) holds in `section`.
    pub fn selected_paths(&self, section: StatusSection) -> Vec<PathBuf> {
        if !self.shows_working_changes() {
            return Vec::new();
        }
        self.selection
            .paths(section, &section_paths(&self.status, section))
    }

    /// What the palette needs to know: is a file of each section selected.
    pub fn selected_in(&self, section: StatusSection) -> bool {
        !self.selected_paths(section).is_empty()
    }

    /// The row the keyboard is on: its list and path.
    pub fn cursor_target(&self) -> Option<(StatusSection, String)> {
        self.selection.cursor().cloned()
    }

    /// The list the keyboard is in (the selection's or the cursor's).
    pub fn cursor_section(&self) -> Option<StatusSection> {
        self.selection.section()
    }

    /// Several rows were gathered with Ctrl, Shift or Space.
    pub fn selection_gathered(&self) -> bool {
        self.selection.is_gathered()
    }

    /// The rows of the selection's section are walked by the keyboard.
    pub fn selection_len(&self) -> usize {
        self.selection.len()
    }

    // ---- selection ---------------------------------------------------------------------------------

    /// A click on row `ix` of `section`: Ctrl toggles, Shift (or Alt) takes the range, a plain click starts
    /// over. A plain click on a folder row folds or unfolds it; on a file it opens the diff, and a click on
    /// the diff already showing goes back to the Log (`toggle`). The second click of a double click does
    /// nothing: the first one acted already.
    pub fn click_row(
        &mut self,
        section: StatusSection,
        ix: usize,
        mods: Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.click_row_as(section, ix, mods, false, cx)
    }

    /// [`Self::click_row`] knowing whether the click is the second of a double click.
    pub fn click_row_as(
        &mut self,
        section: StatusSection,
        ix: usize,
        mods: Modifiers,
        double: bool,
        cx: &mut Context<Self>,
    ) {
        let (rows, files) = self.section_view(section);
        let list = ListView {
            section,
            rows: &rows,
            files: &files,
        };
        if mods.shift || mods.alt {
            self.selection.extend_to(&list, ix);
        } else if mods.control || mods.platform {
            self.selection.toggle(&list, ix);
        } else {
            self.selection.click(&list, ix);
            if !double {
                match rows.get(ix) {
                    Some(row) if row.folder => self.toggle_folder(section, &row.path.clone()),
                    // A conflicted row opens the merge editor, its diff has nothing to show.
                    Some(_) => {
                        self.status_held = true;
                        self.open_cursor_file(true, cx)
                    }
                    None => {}
                }
            }
        }
        cx.notify();
    }

    /// Folds or unfolds the folder `path` of `section`.
    pub(super) fn toggle_folder(&mut self, section: StatusSection, path: &str) {
        let key = super::status::fold_key(section, path);
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        self.persist_folds();
    }

    /// A click on a list's title: the list folds to its title or opens again.
    pub fn toggle_section(&mut self, section: StatusSection, cx: &mut Context<Self>) {
        if !self.collapsed_sections.remove(&section) {
            self.collapsed_sections.insert(section);
        }
        self.persist_folds();
        cx.notify();
    }

    /// Whether `section` is folded to its title.
    pub fn section_collapsed(&self, section: StatusSection) -> bool {
        self.collapsed_sections.contains(&section)
    }

    /// The list the keyboard is in, Unstaged when there is none.
    pub fn active_section(&self) -> StatusSection {
        self.selection.section().unwrap_or(StatusSection::Unstaged)
    }

    /// Up / Down (Shift extends) in the list the cursor is in (Unstaged when there is none). Stepping off
    /// the end of a list lands on the neighbouring one (the terminal UI's `move_status_selection`); a
    /// folded or empty list is skipped.
    pub fn move_cursor(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        let section = self.active_section();
        let (rows, files) = self.section_view(section);
        let list = ListView {
            section,
            rows: &rows,
            files: &files,
        };
        let at = self.selection.cursor_row(&list);
        let edge = match (at, delta.signum()) {
            (Some(0), -1) => true,
            (Some(i), 1) => i + 1 >= rows.len(),
            _ => false,
        };
        let usable = |s: StatusSection| {
            !self.collapsed_sections.contains(&s) && !self.section_view(s).0.is_empty()
        };
        let other = match section {
            StatusSection::Unstaged => StatusSection::Staged,
            StatusSection::Staged => StatusSection::Unstaged,
        };
        let neighbour = match (section, delta.signum()) {
            (StatusSection::Unstaged, 1) | (StatusSection::Staged, -1) => Some(other),
            _ => None,
        };
        if let (true, false, Some(n)) = (edge, extend, neighbour.filter(|n| usable(*n))) {
            let (rows, files) = self.section_view(n);
            let ix = if delta > 0 { 0 } else { rows.len() - 1 };
            self.selection.click(
                &ListView {
                    section: n,
                    rows: &rows,
                    files: &files,
                },
                ix,
            );
        } else if usable(section) || at.is_some() {
            self.selection.step(&list, delta, extend);
        } else if usable(other) {
            let (rows, files) = self.section_view(other);
            let ix = if delta > 0 { 0 } else { rows.len() - 1 };
            self.selection.click(
                &ListView {
                    section: other,
                    rows: &rows,
                    files: &files,
                },
                ix,
            );
        }
        cx.notify();
    }

    /// Left / Right (`h` / `l`): the keyboard moves to the Unstaged / Staged list.
    pub fn go_section(&mut self, section: StatusSection, cx: &mut Context<Self>) {
        let (rows, files) = self.section_view(section);
        self.selection.land(&ListView {
            section,
            rows: &rows,
            files: &files,
        });
        cx.notify();
    }

    /// Ctrl+A: every file of the list the cursor is in.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let section = self.selection.section().unwrap_or(StatusSection::Unstaged);
        let (rows, files) = self.section_view(section);
        self.selection.select_all(&ListView {
            section,
            rows: &rows,
            files: &files,
        });
        cx.notify();
    }

    /// A working-changes list has the keyboard (the terminal UI's `focused_list`): what the palette's
    /// selection commands act on.
    fn list_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.is_wip() && self.focus.contains_focused(window, cx) && !self.field_focused(window, cx)
    }

    /// The count, once more than one file is selected (the terminal UI's `say_selected`).
    fn say_selected(&mut self, cx: &mut Context<Self>) {
        let n = self.selection.len();
        if n > 1 {
            self.say(msg::pane_menu::selected(n as u64), cx);
        }
    }

    /// The palette's "Files: Select All": the list with the keyboard, else what to do first.
    pub fn palette_select_all(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.list_has_keyboard(window, cx) {
            return self.say(msg::pane_menu::SELECT_FILES_FIRST.get(), cx);
        }
        self.select_all(cx);
        self.say_selected(cx);
    }

    /// The palette's "Files: Clear Selection": cleared, and said, wherever the keyboard is.
    pub fn palette_clear_selection(&mut self, cx: &mut Context<Self>) {
        self.clear_selection(cx);
        self.say(msg::input::SELECTION_CLEARED.get(), cx);
    }

    /// The palette's "Files: Toggle Selection of the Current Row": the cursor row of the list with the
    /// keyboard, else what to do first.
    pub fn palette_toggle_selection(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.list_has_keyboard(window, cx) || self.selection.cursor().is_none() {
            return self.say(msg::pane_menu::SELECT_FILES_FIRST.get(), cx);
        }
        self.toggle_selection(cx);
        self.say_selected(cx);
    }

    /// Esc.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selection.clear();
        cx.notify();
    }

    /// Space: the cursor row joins the selection or leaves it.
    pub fn toggle_selection(&mut self, cx: &mut Context<Self>) {
        let Some((section, path)) = self.selection.cursor().cloned() else {
            return;
        };
        let (rows, files) = self.section_view(section);
        if let Some(ix) = rows.iter().position(|r| r.path == path) {
            let list = ListView {
                section,
                rows: &rows,
                files: &files,
            };
            self.selection.toggle(&list, ix);
        }
        cx.notify();
    }

    /// The palette's "Focus Status > Unstaged / Staged": the pane takes the keyboard, the cursor goes to
    /// the first file of that list.
    pub fn focus_section(
        &mut self,
        section: StatusSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        let (rows, files) = self.section_view(section);
        let list = ListView {
            section,
            rows: &rows,
            files: &files,
        };
        if let Some(ix) = rows.iter().position(|r| !r.folder) {
            self.selection.click(&list, ix);
        }
        cx.notify();
    }

    // ---- folders -----------------------------------------------------------------------------------

    /// The fold key of every folder of both lists in Tree mode, whatever is folded.
    fn all_folders(&self) -> Vec<String> {
        let none = std::collections::HashSet::new();
        [StatusSection::Unstaged, StatusSection::Staged]
            .into_iter()
            .flat_map(|section| {
                section_rows(&self.status, section, true, &none, self.folders_first)
                    .into_iter()
                    .filter(|r| r.folder)
                    .map(move |r| super::status::fold_key(section, &r.path))
            })
            .collect()
    }

    /// Folds or unfolds folders (`=`, `-`, `*`, `_`): all of them, or the cursor's folder and the ones
    /// below it. Only Tree mode has folders.
    pub fn fold(&mut self, fold: TreeFold, cx: &mut Context<Self>) {
        if !self.status_tree {
            return;
        }
        let all = self.all_folders();
        let below = self
            .selection
            .cursor()
            .map(|(s, p)| super::status::fold_key(*s, p))
            .filter(|k| all.contains(k));
        let under = |p: &str, root: &str| p == root || p.starts_with(&format!("{root}/"));
        match fold {
            TreeFold::ExpandAll => self.collapsed.clear(),
            TreeFold::CollapseAll => self.collapsed = all.into_iter().collect(),
            TreeFold::ExpandBelow => {
                if let Some(root) = below {
                    self.collapsed.retain(|p| !under(p, &root));
                }
            }
            TreeFold::CollapseBelow => {
                if let Some(root) = below {
                    self.collapsed
                        .extend(all.into_iter().filter(|p| under(p, &root)));
                }
            }
        }
        self.persist_folds();
        cx.notify();
    }

    /// `z`: fold every folder, or unfold them all when some are folded.
    pub fn toggle_fold_all(&mut self, cx: &mut Context<Self>) {
        let fold = if self.collapsed.is_empty() {
            TreeFold::CollapseAll
        } else {
            TreeFold::ExpandAll
        };
        self.fold(fold, cx);
    }

    /// Whether any folder is folded (for tests and the "Collapse all" control).
    pub fn folded_count(&self) -> usize {
        self.collapsed.len()
    }

    // ---- stage / unstage ---------------------------------------------------------------------------

    fn need_working(&mut self, cx: &mut Context<Self>) -> bool {
        if matches!(self.mode, Mode::Wip) {
            return true;
        }
        self.say(msg::input::SELECT_FILE_STATUS_OR_COMMIT.get(), cx);
        false
    }

    /// Stages (`stage`) or unstages `paths` as one action.
    pub fn stage_paths(&mut self, paths: Vec<PathBuf>, stage: bool, cx: &mut Context<Self>) {
        if let Some(action) = staging::stage_action(&paths, stage) {
            self.backend.submit(action);
            cx.notify();
        }
    }

    /// A folder row's hover button: stages or unstages the whole folder as one action.
    pub fn stage_folder(&mut self, folder: &str, stage: bool, cx: &mut Context<Self>) {
        let folder = PathBuf::from(folder);
        self.backend.submit(if stage {
            Action::StageFolder(folder)
        } else {
            Action::UnstageFolder(folder)
        });
        cx.notify();
    }

    /// "Stage Selected File" (the selection, or the cursor row).
    pub fn stage_selected(&mut self, cx: &mut Context<Self>) {
        if !self.need_working(cx) {
            return;
        }
        let paths = self.selected_paths(StatusSection::Unstaged);
        if paths.is_empty() {
            return self.say(msg::input::SELECT_UNSTAGED_FILE.get(), cx);
        }
        self.stage_paths(paths, true, cx);
    }

    /// "Unstage Selected File".
    pub fn unstage_selected(&mut self, cx: &mut Context<Self>) {
        if !self.need_working(cx) {
            return;
        }
        let paths = self.selected_paths(StatusSection::Staged);
        if paths.is_empty() {
            return self.say(msg::input::SELECT_STAGED_FILE.get(), cx);
        }
        self.stage_paths(paths, false, cx);
    }

    /// Ctrl+Space: stage or unstage what is selected, by the list it is in.
    pub fn toggle_stage_row(&mut self, cx: &mut Context<Self>) {
        match self.selection.section() {
            Some(StatusSection::Unstaged) => self.stage_selected(cx),
            Some(StatusSection::Staged) => self.unstage_selected(cx),
            None => {
                if self.need_working(cx) {
                    self.say(msg::input::SELECT_FILE_STATUS_OR_COMMIT.get(), cx);
                }
            }
        }
    }

    /// "Stage all changes": one action.
    /// Sent whatever the Log shows and whatever this pane last read, as the terminal UI's `Ctrl+G a` and
    /// palette row do: git stages what there is (a sequence's stage step counts as started).
    pub fn stage_all(&mut self, cx: &mut Context<Self>) {
        self.backend.submit(Action::StageAll);
        self.say(msg::input::STAGING_ALL.get(), cx);
    }

    /// "Unstage all changes": one action.
    pub fn unstage_all(&mut self, cx: &mut Context<Self>) {
        if self.need_working(cx) && self.section_len(StatusSection::Staged) > 0 {
            self.backend.submit(Action::UnstageAll);
        }
    }

    /// Drop of `paths` dragged from `from` onto the other list: they cross over.
    pub fn drop_files(
        &mut self,
        onto: StatusSection,
        dragged: &DraggedFiles,
        cx: &mut Context<Self>,
    ) {
        if dragged.from == onto {
            return;
        }
        let paths: Vec<PathBuf> = dragged.paths.iter().map(PathBuf::from).collect();
        self.stage_paths(paths, onto == StatusSection::Staged, cx);
    }

    // ---- discard -----------------------------------------------------------------------------------

    /// "Discard Selected File...": asks, then throws the selected files' changes away. One file is the
    /// terminal UI's file-menu Discard: the question names it and every uncommitted change to it goes,
    /// staged ones too (the file back to HEAD); several selected Unstaged files are one `DiscardPaths`.
    pub fn discard_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.need_working(cx) {
            return;
        }
        let paths = self.selected_paths(StatusSection::Unstaged);
        if paths.len() > 1 {
            return self.ask_discard(paths, window, cx);
        }
        let one = paths.into_iter().next().or_else(|| {
            self.selected_paths(StatusSection::Staged)
                .into_iter()
                .next()
        });
        let Some(path) = one else {
            return self.say(msg::input::SELECT_CHANGED_FILE.get(), cx);
        };
        let Some(source) = self.head else {
            return self.say(msg::status_list::CANT_DISCARD.get(), cx);
        };
        let me = cx.weak_entity();
        dialogs::confirm(
            window,
            cx,
            msg::status_list::discard_file_prompt(path.display()),
            gitpoulpi_app::confirm_word::ConfirmWord::Discard,
            true,
            move |cx| {
                let _ = me.update(cx, |this, cx| {
                    this.backend.submit(Action::DiscardFile { path, source });
                    this.selection.clear();
                    cx.notify();
                });
            },
        );
    }

    /// "Discard all changes": every Unstaged file, always asked.
    /// Whatever the Log shows (the working tree is read in every mode), as the terminal UI's `Ctrl+G x`.
    pub fn discard_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = section_paths(&self.status, StatusSection::Unstaged)
            .into_iter()
            .map(PathBuf::from)
            .collect();
        if paths.is_empty() {
            return self.say(msg::status_list::NOTHING_TO_DISCARD.get(), cx);
        }
        self.ask_discard(paths, window, cx);
    }

    /// The confirmation, then the one `DiscardPaths` action.
    pub fn ask_discard(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = gitpoulpi_app::status_rows::discard_confirmation_prompt(&self.status, &paths);
        let me = cx.weak_entity();
        // The terminal UI's `PendingDestructive::DiscardPaths` confirmation: the prompt names the files.
        dialogs::confirm(
            window,
            cx,
            prompt,
            gitpoulpi_app::confirm_word::ConfirmWord::Discard,
            true,
            move |cx| {
                let _ = me.update(cx, |this, cx| this.submit_discard(paths, cx));
            },
        );
    }

    fn submit_discard(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if let Some(action) = staging::discard_action(&paths) {
            self.backend.submit(action);
            self.selection.clear();
            cx.notify();
        }
    }

    // ---- opening a diff ----------------------------------------------------------------------------

    /// `d`: the cursor row's diff in the centre (a folder row has none).
    pub fn open_selected_diff(&mut self, cx: &mut Context<Self>) {
        // Showing a commit or a comparison: the file selected in its list (`Diff: Open Diff for Selected File`).
        if matches!(self.mode, Mode::Commit(..) | Mode::Compare(..)) {
            if !self.open_selected_commit_file(cx) {
                self.say(msg::input::SELECT_FILE_STATUS_OR_COMMIT.get(), cx);
            }
            return;
        }
        if self.cursor_folder().is_some() || self.selection.cursor().is_none() {
            return self.say(msg::input::SELECT_FILE_STATUS.get(), cx);
        }
        self.open_cursor_file(false, cx);
    }

    /// Opens the cursor file's diff; `toggle`: a click on the one already showing closes it.
    fn open_cursor_file(&mut self, toggle: bool, cx: &mut Context<Self>) {
        let Some((section, path)) = self.selection.cursor().cloned() else {
            return self.say(msg::input::SELECT_FILE_STATUS_OR_COMMIT.get(), cx);
        };
        self.open_working(path, section == StatusSection::Staged, toggle, cx);
    }

    /// Enter on a list: a conflicted row opens the merge editor, any other row folds or unfolds the list
    /// (the terminal UI's rule).
    pub fn enter_list(&mut self, cx: &mut Context<Self>) {
        let section = self.active_section();
        if section == StatusSection::Unstaged {
            if let Some((_, path)) = self.selection.cursor().cloned() {
                if self.is_conflicted(&path) {
                    return self.open_working(path, false, false, cx);
                }
            }
        }
        self.toggle_section(section, cx);
    }

    // ---- keyboard ----------------------------------------------------------------------------------

    /// The list keys of the pane, when no text field has the keyboard: Up / Down (Shift extends), Space
    /// toggles, Enter opens the diff, Ctrl+A selects all, Escape clears.
    pub(super) fn key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.mode, Mode::Commit(..) | Mode::Compare(..)) {
            if !self.filter.read(cx).focus_handle(cx).is_focused(window) {
                self.commit_key(ev, window, cx);
            }
            return;
        }
        if !matches!(self.mode, Mode::Wip) || self.field_focused(window, cx) {
            return;
        }
        if self.view_all {
            if self.all_key(ev, cx) {
                cx.stop_propagation();
            }
            return;
        }
        let ks = &ev.keystroke;
        let m = &ks.modifiers;
        let handled = match (ks.key.as_str(), m.control || m.platform, m.alt) {
            ("up", false, _) | ("k", false, false) => {
                self.move_cursor(-1, m.shift || m.alt, cx);
                true
            }
            ("down", false, _) | ("j", false, false) => {
                self.move_cursor(1, m.shift || m.alt, cx);
                true
            }
            ("space", false, false) => {
                self.toggle_selection(cx);
                true
            }
            ("enter", false, false) => {
                self.enter_list(cx);
                true
            }
            ("left", false, false) | ("h", false, false) if !m.shift => {
                self.go_section(StatusSection::Unstaged, cx);
                true
            }
            ("right", false, false) | ("l", false, false) if !m.shift => {
                self.go_section(StatusSection::Staged, cx);
                true
            }
            ("a", true, false) => {
                self.select_all(cx);
                true
            }
            ("escape", false, false) if !self.selection.is_empty() => {
                self.clear_selection(cx);
                true
            }
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }
}
