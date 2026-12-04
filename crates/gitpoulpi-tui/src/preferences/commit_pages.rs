//! The Commit, Merge options and Message template pages (Settings >
//! Repository; plan `repo-settings.md`, slice 1).
//!
//! The switches are `RepoPreferences` fields in the repo data directory
//! (`repo-state.toml`); the template is a file there that git's
//! `commit.template` points at. If `commit.template` already names another
//! file, that file is shown and edited and the setting is left alone. What
//! the switches do lives elsewhere: `commit_settings` (the composer, the
//! commit's comment stripping), `daemon_link::run_action` (push after commit,
//! squash merge).

use std::path::PathBuf;

use gitpoulpi_app::settings::repo as shared;
use gitpoulpi_i18n::msg::settings_repo as t;

use super::repo_pages::RpTarget;
use super::*;

pub(super) use shared::TemplateDraft;

impl PreferencesState {
    // -- the template's file ----------------------------------------------------

    /// Where the template lives: what `commit.template` names, else GitPoulpi's
    /// own file beside `repo-state.toml`.
    pub(super) fn template_path(&self) -> PathBuf {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        shared::template_path(
            &self.repo_config,
            &self.repo_root,
            &self.repo_state_path,
            home.as_deref(),
        )
    }

    /// Reads the template file into the draft, unless unsaved edits (`force`
    /// drops them) or the same file is already loaded.
    pub(super) fn template_reload(&mut self, force: bool) {
        let path = self.template_path();
        let draft = &self.repo_pages.template;
        if !force && (draft.dirty || (draft.path == path && !draft.path.as_os_str().is_empty())) {
            return;
        }
        let (summary, description) =
            gitpoulpi_session::split_template(&gitpoulpi_session::read_template(&path));
        self.repo_pages.template = TemplateDraft {
            path,
            summary,
            description,
            dirty: false,
        };
    }

    /// A changed `commit.template` (the event loop pushes git's values in)
    /// moves the page to that file.
    pub(super) fn template_follow_config(&mut self) {
        self.template_reload(false);
    }

    // -- the pages --------------------------------------------------------------

    pub(super) fn commit_fields(&self) -> Vec<Field> {
        self.repo_fields(&[], None, None, shared::commit_rows)
    }

    pub(super) fn merge_fields(&self) -> Vec<Field> {
        self.repo_fields(&[], None, None, shared::merge_rows)
    }

    pub(super) fn template_fields(&self) -> Vec<Field> {
        // The counter follows what is being typed, not only what was committed.
        let summary_at = if self.template_is_external() { 3 } else { 2 };
        let typing = match &self.edit {
            Some((i, text, _)) if *i == summary_at => Some(text.as_str()),
            _ => None,
        };
        self.repo_fields(&[], typing, None, shared::template_rows)
    }

    /// Whether `commit.template` names a file other than GitPoulpi's own.
    fn template_is_external(&self) -> bool {
        shared::template_is_external(
            &self.repo_config,
            &self.template_path(),
            &self.repo_state_path,
        )
    }

    // -- committing -------------------------------------------------------------

    /// A toggle of these pages: saved into `repo-state.toml` at once.
    pub(super) fn commit_repo_toggle(&mut self, field: RepoField, value: bool) {
        // `core.fsmonitor` / `core.untrackedCache`: git's own repository
        // config, sent to the daemon (journaled); shown at once, confirmed by
        // the next refresh.
        if let Some((key, write)) = shared::git_toggle_write(field, value) {
            self.repo_config.insert(key.clone(), write.clone());
            self.repo_config_requests.push((key, write));
            return;
        }
        if shared::apply_repo_toggle(
            &mut self.repo_state.preferences,
            &self.remote_names,
            field,
            value,
        ) {
            self.write_repo_state();
        }
    }

    /// The summary row's typed text.
    pub(super) fn rp_commit_text(&mut self, target: RpTarget, draft: &str) -> bool {
        if matches!(
            target,
            RpTarget::SaveAsList | RpTarget::ConflictListNew | RpTarget::ConflictListName(_)
        ) {
            return self.conflict_commit_text(target, draft);
        }
        if target == RpTarget::TemplateSummary {
            shared::set_template_summary(&mut self.repo_pages.template, draft);
        }
        true
    }

    /// Writes the template file and points `commit.template` at it (unless it
    /// already names a file, which is then the one edited).
    pub(super) fn template_save(&mut self) {
        let path = self.repo_pages.template.path.clone();
        match shared::save_template(&mut self.repo_pages.template, &self.repo_config) {
            Err(err) => {
                let text = gitpoulpi_i18n::msg::settings_screen::repo_settings_error(err);
                crate::activity_log::report_problem(
                    crate::activity_log::ProblemSource::Save,
                    &text,
                );
                self.message = Some(text);
            }
            Ok(saved) => {
                if let Some(value) = saved.set_commit_template {
                    let key = gitpoulpi_core::repo_config::COMMIT_TEMPLATE.to_string();
                    self.repo_config.insert(key.clone(), Some(value.clone()));
                    self.repo_config_requests.push((key, Some(value)));
                }
                self.message = Some(t::template_saved(path.display()));
            }
        }
    }
}
