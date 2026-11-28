//! The Open in page: the list behind the tab bar's "Open in" dropdown
//! (`[[ui.open_in]]`, `ui.open_in_default`).
//!
//! The list on screen is `config.ui.open_in` when the file has one, else the
//! computed list the tab bar shows while the key is absent (legacy terminal
//! entry, the OS explorer, what is detected). The first edit turns that into
//! a real `[[ui.open_in]]` array; every edit rewrites the whole array, the way
//! the Profiles page rewrites `[[profiles]]`.

use super::list_editor::{ListOp, ListSpec};
use super::*;
use gitpoulpi_app::settings::lists::editors::{self as shared_editors, EditorEdit, EditorsPage};
use gitpoulpi_config::open_in::{Detected, OpenInEntry, Os};
use gitpoulpi_i18n::msg::{settings_open_in as t, settings_screen as screen};
use model::{OpenInButton, OpenInTarget};

impl PreferencesState {
    /// What this machine runs: the process-wide lookup `tab_dir` runs once in
    /// the background (environment variables and `PATH`; nothing is spawned).
    /// Never waits: until it is done nothing is detected yet, and
    /// `open_in_detecting` says so.
    fn open_in_detected(&self) -> &Detected {
        static NONE: Detected = Detected {
            multiplexers: Vec::new(),
            terminals: Vec::new(),
            desktop: Vec::new(),
            editors: Vec::new(),
            installed: Vec::new(),
        };
        match (
            self.open_in_detected.get(),
            crate::tab_dir::detected_ready(),
        ) {
            (Some(own), _) => own,
            (None, Some(shared)) => shared,
            (None, None) => &NONE,
        }
    }

    /// The background lookup has not answered yet.
    pub(super) fn open_in_detecting(&self) -> bool {
        self.open_in_detected.get().is_none() && crate::tab_dir::detected_ready().is_none()
    }

    /// The list the page edits: the saved one, else the computed one.
    pub(super) fn open_in_list(&self) -> Vec<OpenInEntry> {
        if let Some(list) = &self.config.ui.open_in {
            return list.clone();
        }
        crate::tab_dir::effective_entries_ready(&self.config.ui)
    }

    /// The entry the rows edit (clamped; `None` for an empty list).
    fn open_in_selected(&self, list: &[OpenInEntry]) -> Option<usize> {
        shared_editors::selected(list, self.open_in_index)
    }

    /// The Add preset options: a placeholder, then Detected, then the
    /// presets of this OS by group. Entries already in the list are left out.
    pub(super) fn open_in_preset_options(&self) -> Vec<(String, Option<OpenInEntry>)> {
        shared_editors::open_in_presets(
            self.open_in_list(),
            self.open_in_detected(),
            self.open_in_detecting(),
            Os::current(),
        )
    }

    /// Open in > General: the rows that are not an entry's own.
    pub(super) fn open_in_general_fields(&self) -> Vec<Field> {
        let list = self.open_in_list();
        let mut fields = self.picked(pages::OPEN_IN);
        fields.extend(
            shared_editors::general_rows(
                EditorsPage::OpenIn,
                &list,
                &self.config.ui.open_in_default,
            )
            .into_iter()
            .map(Field::from),
        );
        fields
    }

    /// Open in > the list tab: the rows of the selected entry.
    pub(super) fn open_in_item_fields(&self) -> Vec<Field> {
        shared_editors::item_rows(
            EditorsPage::OpenIn,
            &self.open_in_list(),
            self.open_in_index,
        )
        .into_iter()
        .map(Field::from)
        .collect()
    }

    /// The master list: one row per entry, the default one starred.
    pub(super) fn open_in_list_spec(&self) -> ListSpec {
        shared_editors::list_spec(
            EditorsPage::OpenIn,
            &self.open_in_list(),
            &self.config.ui.open_in_default,
            &self.open_in_preset_options(),
        )
    }

    /// Applies one list gesture to the entries.
    pub(super) fn open_in_op(&mut self, op: ListOp) {
        let presets = self.open_in_preset_options();
        let edit = shared_editors::apply_op(
            self.open_in_list(),
            &self.config.ui.open_in_default,
            &presets,
            &op,
        );
        if let Some(edit) = edit {
            self.open_in_commit_edit(edit);
        }
    }

    // -- persisting -----------------------------------------------------

    /// Writes `config.ui.open_in` (the whole array, or the key's absence)
    /// and republishes the live list.
    fn write_open_in(&mut self) {
        let Some(path) = self.config_file() else {
            self.message = Some(screen::NO_CONFIG_DIR.get().into());
            return;
        };
        match EditorsPage::OpenIn.write_array(&path, self.config.ui.open_in.as_deref()) {
            Ok(()) => self.message = Some(t::SAVED.get().into()),
            Err(err) => self.message = Some(format!("ui.open_in: {err}")),
        }
        crate::tab_dir::install(&self.config.ui);
    }

    /// Writes what an edit changed: the whole array, then the default.
    fn open_in_commit_edit(&mut self, edit: EditorEdit) {
        if let Some(selected) = edit.selected {
            self.open_in_index = selected;
        }
        self.config.ui.open_in = Some(edit.list);
        self.write_open_in();
        if let Some(default) = edit.default {
            self.write_global("ui.open_in_default", &default);
        }
        if edit.reset_field {
            self.field = self.first_selectable();
        }
        if edit.focus_command {
            self.focus_detail_target(|t| matches!(t, Target::OpenIn(OpenInTarget::Command)));
        }
    }

    /// Commits a typed Label or Command. `false`: refused (the message says
    /// why, the field keeps its text).
    pub(super) fn open_in_commit_text(&mut self, target: OpenInTarget, draft: &str) -> bool {
        match shared_editors::commit_text(
            EditorsPage::OpenIn,
            self.open_in_list(),
            self.open_in_index,
            &self.config.ui.open_in_default,
            target,
            draft,
        ) {
            Ok(edit) => {
                if let Some(edit) = edit {
                    self.open_in_commit_edit(edit);
                }
                true
            }
            Err(message) => {
                self.message = Some(message);
                false
            }
        }
    }

    /// The "Can open a worktree" box of the selected entry.
    pub(super) fn open_in_set_worktree(&mut self, value: bool) {
        if let Some(edit) =
            shared_editors::set_worktree(self.open_in_list(), self.open_in_index, value)
        {
            self.open_in_commit_edit(edit);
        }
    }

    /// A variable chip: appended to the selected entry's command.
    pub(super) fn open_in_insert_variable(&mut self, chip: usize) {
        let edit = shared_editors::insert_variable(
            EditorsPage::OpenIn,
            self.open_in_list(),
            self.open_in_index,
            chip,
        );
        if let Some(edit) = edit {
            self.open_in_commit_edit(edit);
        }
    }

    pub(super) fn open_in_button(&mut self, button: OpenInButton) {
        let list = self.open_in_list();
        let sel = self.open_in_selected(&list);
        match (button, sel) {
            (OpenInButton::Restore, _) => {
                self.config.ui.open_in = None;
                self.open_in_index = 0;
                self.write_open_in();
                if !self.config.ui.open_in_default.is_empty() {
                    self.write_global("ui.open_in_default", "");
                }
            }
            (OpenInButton::Test, Some(i)) => {
                let label = list[i].label.clone();
                crate::tab_dir::install(&self.config.ui);
                self.message = Some(match crate::tab_dir::run_open_in(i, &self.repo_root) {
                    Ok(_) => t::tested(&label),
                    Err(err) => crate::activity_log::report_problem_clear(
                        crate::activity_log::ProblemSource::Tool,
                        &t::test_failed(&label, err),
                    ),
                });
            }
            _ => {}
        }
    }
}
