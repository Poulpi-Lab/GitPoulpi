//! The Conflict prevention page (Settings > Repository; plan
//! `repo-settings.md`, slice 3) and the global "Conflict prevention" group of
//! Settings > Conflict prevention: the switches, and where the Base branches come from.
//!
//! A repository's Base branches are one of three things, chosen on its page:
//! the global **Default** (`conflict_prevention.default_list`, else `**`), a
//! named **List** shared by every repository that picks it, or its **Own
//! list**. The choice is in `repo-state.toml` (`RepoPreferences`:
//! `conflict_base_source`, `conflict_base_list`, `conflict_base_branches`),
//! the named lists in `config.toml` (`[conflict_prevention.lists.<name>]`);
//! `ConflictPreventionConfig::resolve` turns them into patterns, for the
//! daemon and for this page alike.
//!
//! Nothing here applies anything itself: the daemon reads the settings with
//! every check, and the window asks again when Settings closes
//! (`conflict_badge`), so an edited list or default reaches open repositories
//! without a restart. The global page edits the lists: create, rename, edit,
//! delete, make default, reset.

use gitpoulpi_app::settings::repo as shared;

use super::repo_pages::{RpButton, RpTarget};
use super::*;

#[cfg(test)]
pub(super) use shared::SourceChoice;

impl PreferencesState {
    /// What this repository follows now: its explicit choice, else what its
    /// older settings imply (own patterns when set).
    #[cfg(test)]
    pub(super) fn source_choice(&self) -> SourceChoice {
        shared::source_choice(&self.config, &self.repo_state.preferences)
    }

    /// The Own list's text: what was saved, else the patterns in force (a
    /// start to edit from).
    pub(super) fn base_branches_text(&self) -> String {
        shared::base_branches_text(&self.config, &self.repo_state.preferences)
    }

    /// Saves the edited Own list. An empty one is stored as "not set".
    pub(super) fn set_base_branches(&mut self, text: &str) {
        if shared::set_base_branches(&mut self.repo_state.preferences, text) {
            self.write_repo_state();
        }
    }

    /// The base branches of this repository's branching workflow as patterns.
    fn workflow_patterns(&self) -> Vec<String> {
        shared::workflow_patterns(self.wf_draft())
    }

    // -- the repository page ----------------------------------------------------

    pub(super) fn conflict_fields(&self) -> Vec<Field> {
        let workflow = self.workflow_patterns();
        self.repo_fields(&workflow, None, None, shared::conflict_rows)
    }

    // -- the global page (Settings > Conflict prevention) ---------------------------------

    /// The rows after the global switch: the default list and the lists.
    pub(super) fn conflict_global_fields(&self) -> Vec<Field> {
        shared::conflict_global_rows(&self.config)
            .into_iter()
            .map(Field::from)
            .collect()
    }

    /// The text of a list's patterns, for its editor.
    pub(super) fn conflict_list_text(&self, index: usize) -> String {
        shared::conflict_list_text(&self.config, index)
    }

    /// Stores the edited patterns of the list at `index`.
    pub(super) fn set_conflict_list_patterns(&mut self, index: usize, text: &str) {
        if let Some(done) = shared::set_conflict_list_patterns(&mut self.config, index, text) {
            self.write_conflict_lists(&done);
        }
    }

    /// Does what a shared conflict edit asks to be written.
    fn apply_conflict_write(&mut self, write: shared::ConflictWrite) {
        if let Some(done) = write.lists {
            self.write_conflict_lists(&done);
        }
        if write.repo_state {
            self.write_repo_state();
        }
    }

    /// Writes the lists to `config.toml`; `done` is the status line.
    fn write_conflict_lists(&mut self, done: &str) {
        let Some(path) = self.config_file() else {
            self.message = Some(
                gitpoulpi_i18n::msg::settings_screen::NO_CONFIG_DIR
                    .get()
                    .into(),
            );
            return;
        };
        match gitpoulpi_config::set_conflict_prevention_in_file(
            &path,
            &self.config.conflict_prevention,
        ) {
            Ok(()) => self.message = Some(done.to_string()),
            Err(err) => {
                let text = format!("conflict_prevention: {err}");
                crate::activity_log::report_problem(
                    crate::activity_log::ProblemSource::Save,
                    &text,
                );
                self.message = Some(text);
            }
        }
    }

    /// The typed text of the rows of these pages. `false`: refused, the
    /// message says why and the field stays open.
    pub(super) fn conflict_commit_text(&mut self, target: RpTarget, draft: &str) -> bool {
        match shared::conflict_commit_text(
            &mut self.config,
            &mut self.repo_state.preferences,
            target,
            draft,
        ) {
            Ok(write) => {
                self.apply_conflict_write(write);
                true
            }
            Err(why) => {
                self.message = Some(why);
                false
            }
        }
    }

    /// A pick of the two choices: the default list, or this repository's source.
    pub(super) fn conflict_commit_choice(&mut self, target: RpTarget, next: usize) {
        let write = shared::conflict_commit_choice(
            &mut self.config,
            &mut self.repo_state.preferences,
            target,
            next,
        );
        self.apply_conflict_write(write);
    }

    /// The buttons of these pages.
    pub(super) fn conflict_button(&mut self, button: RpButton) {
        let workflow = if button == RpButton::ConflictUseWorkflow {
            self.workflow_patterns()
        } else {
            Vec::new()
        };
        let write = shared::conflict_button(
            &mut self.config,
            &mut self.repo_state.preferences,
            button,
            &workflow,
        );
        self.apply_conflict_write(write);
    }

    /// The question before a destructive button of these pages (`None`: the
    /// generic one).
    pub(super) fn conflict_confirm_text(&self, action: PrefAction) -> Option<String> {
        let PrefAction::RepoPage(RpButton::ConflictListDelete(index)) = action else {
            return None;
        };
        shared::list_delete_confirm(&self.config, &self.repo_state.preferences, index)
    }
}
