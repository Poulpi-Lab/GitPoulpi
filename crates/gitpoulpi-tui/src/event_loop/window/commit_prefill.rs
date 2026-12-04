//! What the commit composer starts with (plan `repo-settings.md`, slice 1):
//! this repository's commit settings, the template of an empty panel, the
//! message a squash merge leaves behind and the one of a merge in progress.

use crate::commit_settings::{
    default_merge_message, merge_message, squash_message, CommitSettings,
};
use crate::event_loop::*;
use init::WindowState;

impl WindowState {
    /// Re-reads the commit settings when git's config was just reported (the
    /// template file is `commit.template`) or Settings was closed (the
    /// switches may have changed), then offers the composer its starting text.
    /// `refreshed`: a refresh landed this tick.
    pub(in crate::event_loop) fn apply_commit_settings(&mut self, refreshed: bool) {
        let prefs_open = self.preferences.is_some();
        let reload = self.commit_settings_version != self.repo_config_version
            || (self.prefs_open_seen && !prefs_open);
        self.prefs_open_seen = prefs_open;
        if reload && self.repo_config_version > 0 {
            self.commit_settings_version = self.repo_config_version;
            let next = CommitSettings::load(&self.repo.root, &self.repo_config);
            let first = !self.commit_settings_ready;
            if first || next.skip_hooks_default != self.commit_settings.skip_hooks_default {
                self.commit_skip_hooks = next.skip_hooks_default;
            }
            // A changed template (or the apply switch turned on) is offered
            // to an empty composer again.
            if next.template_apply != self.commit_settings.template_apply
                || next.template_path != self.commit_settings.template_path
            {
                self.commit_template_applied = false;
            }
            self.commit_settings = next;
            self.commit_settings_ready = true;
        }
        if !self.commit_settings_ready
            || self.commit_amend
            || self.composer_focus.is_some()
            || !self.commit_summary.is_empty()
            || !self.commit_description.is_empty()
        {
            return;
        }
        // A squash merge left git's message: the panel opens with it, once
        // per squash (the user may then empty it on purpose).
        if refreshed {
            if let Some((stamp, message)) = squash_message(&self.repo.root) {
                if self.commit_squash_seen != Some(stamp) {
                    self.commit_squash_seen = Some(stamp);
                    let (summary, description) = gitpoulpi_session::split_template(&message);
                    self.fill_composer(summary, description);
                    return;
                }
            }
        }
        if self.commit_settings.template_apply && !self.commit_template_applied {
            self.commit_template_applied = true;
            let (summary, description) = self.commit_settings.template_fields();
            self.fill_composer(summary, description);
        }
    }

    /// A merge in progress (stopped on conflicts, or `--no-commit`) offers
    /// its message (`MERGE_MSG`, else git's wording) to the composer once,
    /// and only to an empty composer or one still holding an earlier fill:
    /// typed text is never replaced. When the merge ends (concluded or
    /// aborted), a fill nobody touched is cleared. `refreshed`: a refresh
    /// landed this tick.
    pub(in crate::event_loop) fn apply_merge_message(&mut self, refreshed: bool) {
        if !refreshed {
            return;
        }
        let fields = (self.commit_summary.clone(), self.commit_description.clone());
        let untouched = |fill: &Option<MergeFill>| {
            (fields.0.is_empty() && fields.1.is_empty())
                || fill.as_ref().and_then(|f| f.filled.as_ref()) == Some(&fields)
        };
        let comment_char = self.commit_settings.comment_char;
        let Some(message) =
            merge_commit_message(&self.repo.root, &self.operation_state, comment_char)
        else {
            if let Some(fill) = self.commit_merge_fill.take() {
                if fill.filled.as_ref() == Some(&fields) {
                    self.fill_composer(String::new(), String::new());
                }
            }
            return;
        };
        if self.commit_amend
            || self
                .commit_merge_fill
                .as_ref()
                .is_some_and(|f| f.message == message)
        {
            return;
        }
        let filled = untouched(&self.commit_merge_fill).then(|| {
            let (summary, description) = gitpoulpi_session::split_template(&message);
            self.fill_composer(summary.clone(), description.clone());
            (summary, description)
        });
        self.commit_merge_fill = Some(MergeFill { message, filled });
    }

    fn fill_composer(&mut self, summary: String, description: String) {
        self.commit_summary = summary;
        self.commit_description = description;
        self.field_editor.caret_mut(MainField::Summary).set_cursor(
            &self.commit_summary,
            self.commit_summary.len(),
            false,
        );
        self.field_editor
            .caret_mut(MainField::Description)
            .set_cursor(
                &self.commit_description,
                self.commit_description.len(),
                false,
            );
    }
}

/// What the composer was offered for the merge in progress
/// (`WindowState::apply_merge_message`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::event_loop) struct MergeFill {
    /// The merge message offered (offered once per message).
    pub(in crate::event_loop) message: String,
    /// The `(summary, description)` it filled; `None` when the user had
    /// typed something, which is then left alone.
    pub(in crate::event_loop) filled: Option<(String, String)>,
}

/// The commit message of the merge in progress: git's `MERGE_MSG` without
/// its comment lines, else git's own wording from the stopped merge's names;
/// `None` when no merge is in progress. From git, so never translated.
pub(in crate::event_loop) fn merge_commit_message(
    root: &std::path::Path,
    state: &Option<gitpoulpi_core::domain::OperationState>,
    comment_char: char,
) -> Option<String> {
    let Some(gitpoulpi_core::domain::OperationState::Merge {
        head_name,
        their_label,
    }) = state
    else {
        return None;
    };
    Some(
        merge_message(root, comment_char)
            .unwrap_or_else(|| default_merge_message(their_label, head_name.as_deref())),
    )
}
