//! Editing the repository pages: where each row writes and the buttons of the pages. A toggle or a
//! choice of the repository goes to `repo-state.toml` (read again, changed and saved, so what the daemon
//! keeps in the same file is not overwritten), `core.autocrlf` / `core.eol` go to git's repository config
//! through the daemon (one journal entry, Undo restores them), the conflict lists go to `config.toml`.

use gitpoulpi_app::settings::repo::{self as shared, RepoField, RpButton, RpTarget, SparseRequest};
use gitpoulpi_app::settings::{Action, Target};
use gitpoulpi_config::set_conflict_prevention_in_file;
use gitpoulpi_core::domain::MergeFastForward;
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_i18n::msg::{settings_repo as t, settings_screen as screen};
use gitpoulpi_session::{RepoPreferences, RepoState};
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::model::Item;
use super::repo_pages::RepoSnapshot;
use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::prefs::PrefsStore;

/// The daemon of the active tab.
fn backend(cx: &gpui_kit::App) -> Option<crate::daemon::Shared> {
    let ws = crate::app::workspace_of(cx)?;
    Some(ws.read(cx).backend().clone())
}

impl SettingsView {
    /// The repository the pages show, if the active tab has one.
    pub fn repo(&self) -> Option<&RepoSnapshot> {
        self.extras.repo.as_ref()
    }

    /// Asks the daemon for the repository's git settings, remotes, sparse state and LFS state.
    pub fn ask_daemon(&mut self, cx: &mut Context<Self>) {
        let Some(backend) = backend(cx) else { return };
        let config = backend.repo_config();
        let remotes = backend.call::<Vec<gitpoulpi_core::domain::Remote>>(
            OperationKind::Remotes,
            serde_json::json!({}),
        );
        let sparse = backend.call::<gitpoulpi_core::domain::SparseState>(
            OperationKind::SparseStatus,
            serde_json::json!({}),
        );
        let lfs = backend.call::<gitpoulpi_core::domain::LfsRepoStatus>(
            OperationKind::LfsStatus,
            serde_json::json!({}),
        );
        // The tuning facts (built-in file system monitor, index size) for the Git page's rows.
        let tuning = backend.call::<gitpoulpi_core::domain::RepoTuning>(
            OperationKind::RepoTuning,
            serde_json::json!({}),
        );
        cx.spawn(async move |this, cx| {
            let config = config.await.ok();
            let remotes = remotes
                .await
                .ok()
                .map(|r| r.into_iter().map(|r| r.name).collect::<Vec<_>>());
            let sparse = sparse.await.ok();
            let lfs = lfs.await.ok();
            let tuning = tuning.await.ok();
            let _ = this.update(cx, |this, cx| {
                if let Some(snap) = this.extras.repo.as_mut() {
                    snap.set_remote(config, remotes, sparse, lfs);
                    if tuning.is_some() {
                        snap.tuning = tuning;
                    }
                }
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// Saves a change of the repository's own preferences into its file.
    pub(super) fn save_prefs(
        &mut self,
        change: impl FnOnce(&mut RepoPreferences) -> bool,
    ) -> Result<(), String> {
        let Some(snap) = self.extras.repo.as_mut() else {
            return Err(screen::NONE.get().to_string());
        };
        let mut state = RepoState::load(&snap.state_path).map_err(screen::repo_settings_error)?;
        if change(&mut state.preferences) {
            state
                .save(&snap.state_path)
                .map_err(screen::repo_settings_error)?;
        }
        snap.prefs = state.preferences;
        Ok(())
    }

    /// An edit of a row of the repository pages. `None`: not one of these rows.
    pub(super) fn edit_repo(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let snap = self.extras.repo.clone()?;
        let result = match (item.row.target, edit) {
            // `core.fsmonitor` / `core.untrackedCache`: git's own repository config, sent to the daemon
            // (journaled); shown at once, confirmed by the next read.
            (Target::Repo(field), Edit::Toggle(on)) if field.git_toggle_key().is_some() => {
                if let Some((key, write)) = shared::git_toggle_write(field, *on) {
                    if let Some(b) = backend(cx) {
                        b.submit(gitpoulpi_link::Action::SetRepoConfig {
                            key: key.clone(),
                            value: write.clone(),
                        });
                    }
                    if let Some(s) = self.extras.repo.as_mut() {
                        s.repo_config.insert(key, write);
                    }
                }
                Ok(())
            }
            (Target::Repo(field), Edit::Toggle(on)) => {
                let remotes = snap.remotes.clone();
                self.save_prefs(|p| match field {
                    RepoField::Lfs => {
                        p.lfs_enabled = Some(*on);
                        true
                    }
                    _ => shared::apply_repo_toggle(p, &remotes, field, *on),
                })
            }
            (Target::Repo(field), Edit::Index(next)) => self.repo_choice(field, *next, &snap, cx),
            (Target::RepoPage(target), Edit::Text(text)) => {
                self.repo_page_text(target, text, &snap, cx)
            }
            (Target::RepoPage(target), Edit::Index(next)) => {
                self.conflict_choice(target, *next, cx)
            }
            _ => return None,
        };
        self.after_repo_write(cx);
        Some(result)
    }

    pub(super) fn after_repo_write(&mut self, cx: &mut Context<Self>) {
        if let Some(snap) = self.extras.repo.as_mut() {
            snap.reread_prefs();
        }
        self.rebuild(cx);
    }

    fn repo_choice(
        &mut self,
        field: RepoField,
        next: usize,
        snap: &RepoSnapshot,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        // Index 0 is "(inherited)": clear the override.
        if let Some(key) = field.git_config_key() {
            let value = next
                .checked_sub(1)
                .and_then(|i| shared::git_config_values(key).get(i))
                .map(|v| (*v).to_string());
            if let Some(b) = backend(cx) {
                b.submit(gitpoulpi_link::Action::SetRepoConfig {
                    key: key.to_string(),
                    value: value.clone(),
                });
            }
            if let Some(s) = self.extras.repo.as_mut() {
                s.repo_config.insert(key.to_string(), value);
            }
            return Ok(());
        }
        match field {
            RepoField::Encoding => {
                let current = snap.prefs.encoding.clone().unwrap_or_default();
                let value = next
                    .checked_sub(1)
                    .and_then(|i| shared::encoding_options(&current).get(i).cloned());
                self.save_prefs(|p| {
                    p.encoding = value;
                    true
                })
            }
            // This repository's own main Git backend (index 0 is "(inherited)"); the daemon reads it with
            // the next request.
            RepoField::GitBackend => self.save_prefs(|p| {
                gitpoulpi_app::settings::git_backend::set_repo_choice(p, next);
                true
            }),
            RepoField::MergeFastForward => {
                let value = next
                    .checked_sub(1)
                    .and_then(|i| MergeFastForward::ALL.get(i))
                    .map(|m| m.as_str().to_string());
                self.save_prefs(|p| {
                    p.merge_fast_forward = value;
                    true
                })
            }
            _ => Err(screen::NONE.get().to_string()),
        }
    }

    fn repo_page_text(
        &mut self,
        target: RpTarget,
        text: &str,
        snap: &RepoSnapshot,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        match target {
            RpTarget::SparsePaths => {
                if let Some(s) = self.extras.repo.as_mut() {
                    s.sparse_draft = Some(text.to_string());
                }
                Ok(())
            }
            RpTarget::TemplateSummary => {
                if let Some(s) = self.extras.repo.as_mut() {
                    shared::set_template_summary(&mut s.template, text);
                }
                Ok(())
            }
            RpTarget::TemplateDescription => {
                if let Some(s) = self.extras.repo.as_mut() {
                    let typed = text.trim_end().to_string();
                    if typed != s.template.description {
                        s.template.description = typed;
                        s.template.dirty = true;
                    }
                }
                Ok(())
            }
            RpTarget::BaseBranches => self.save_prefs(|p| shared::set_base_branches(p, text)),
            RpTarget::ConflictListPatterns(i) => {
                let mut config = PrefsStore::get(cx).common().clone();
                match shared::set_conflict_list_patterns(&mut config, i, text) {
                    Some(done) => self.write_lists(&config, done, cx),
                    None => Ok(()),
                }
            }
            RpTarget::SaveAsList | RpTarget::ConflictListNew | RpTarget::ConflictListName(_) => {
                let mut config = PrefsStore::get(cx).common().clone();
                let mut prefs = snap.prefs.clone();
                let write = shared::conflict_commit_text(&mut config, &mut prefs, target, text)?;
                self.apply_conflict_write(write, config, prefs, cx)
            }
            _ => Err(screen::NONE.get().to_string()),
        }
    }

    fn conflict_choice(
        &mut self,
        target: RpTarget,
        next: usize,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut config = PrefsStore::get(cx).common().clone();
        let mut prefs = self
            .extras
            .repo
            .as_ref()
            .map(|s| s.prefs.clone())
            .unwrap_or_default();
        let write = shared::conflict_commit_choice(&mut config, &mut prefs, target, next);
        self.apply_conflict_write(write, config, prefs, cx)
    }

    fn write_lists(
        &mut self,
        config: &gitpoulpi_config::Config,
        done: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let section = config.conflict_prevention.clone();
        PrefsStore::write_config_file(cx, |path| set_conflict_prevention_in_file(path, &section))?;
        self.message = Some(Notice::info(done));
        Ok(())
    }

    fn apply_conflict_write(
        &mut self,
        write: shared::ConflictWrite,
        config: gitpoulpi_config::Config,
        prefs: RepoPreferences,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if let Some(done) = write.lists {
            self.write_lists(&config, done, cx)?;
        }
        if write.repo_state {
            self.save_prefs(|p| {
                *p = prefs;
                true
            })?;
        }
        Ok(())
    }

    /// A button of the repository pages. `true` when it was one of them.
    pub(super) fn press_repo(
        &mut self,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(snap) = self.extras.repo.clone() else {
            return false;
        };
        match action {
            Action::InitializeLfs => {
                if let Some(b) = backend(cx) {
                    let ticket = b.submit_tracked(gitpoulpi_link::Action::LfsInstall);
                    self.ask_daemon_after(ticket, cx);
                    self.say(
                        Notice::info(
                            gitpoulpi_i18n::msg::settings_git::INITIALIZE_LFS_FOR_THIS_REPOSITORY
                                .get(),
                        ),
                        cx,
                    );
                }
            }
            Action::RepoPage(button) => self.press_page(button, &snap, window, cx),
            _ => return false,
        }
        true
    }

    /// Reads the daemon's state again once the action of `ticket` has ended.
    fn ask_daemon_after(&mut self, ticket: gitpoulpi_link::Ticket, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            // The outcome is taken from the link; a long action (a big checkout) is waited for.
            let mut failure = None;
            for _ in 0..400 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let outcomes = gitpoulpi_link::take_for(ticket);
                failure = outcomes.iter().find_map(|o| match o {
                    gitpoulpi_link::StepOutcome::Failed { text } => Some(text.clone()),
                    _ => None,
                });
                if outcomes.iter().any(|o| o.is_final()) {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                if let Some(text) = failure {
                    this.say(Notice::error(text), cx);
                }
                this.ask_daemon(cx);
            });
        })
        .detach();
    }

    fn press_page(
        &mut self,
        button: RpButton,
        snap: &RepoSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            RpButton::Apply | RpButton::Disable | RpButton::Reapply => {
                match shared::sparse_request(button, &snap.sparse, &snap.sparse_text()) {
                    Ok(Some(request)) => {
                        let text = shared::sparse_request_message(&request).to_string();
                        if let Some(b) = backend(cx) {
                            let ticket = b.submit_tracked(match request {
                                SparseRequest::Set(dirs) => {
                                    gitpoulpi_link::Action::SparseSet { dirs }
                                }
                                SparseRequest::Disable => gitpoulpi_link::Action::SparseDisable,
                            });
                            self.ask_daemon_after(ticket, cx);
                        }
                        self.say(Notice::info(text), cx);
                    }
                    Ok(None) => {}
                    Err(why) => self.say(Notice::error(why), cx),
                }
            }
            RpButton::SaveTemplate => self.save_template(cx),
            RpButton::ConflictListDelete(index) => {
                let config = PrefsStore::get(cx).common().clone();
                let Some(question) = shared::list_delete_confirm(&config, &snap.prefs, index)
                else {
                    return;
                };
                self.ask_delete_list(question, button, window, cx);
            }
            RpButton::ConflictResetGlobal
            | RpButton::ConflictListDefault(_)
            | RpButton::ConflictResetRepo
            | RpButton::ConflictUseWorkflow => self.run_conflict_button(button, cx),
        }
    }

    fn run_conflict_button(&mut self, button: RpButton, cx: &mut Context<Self>) {
        let mut config = PrefsStore::get(cx).common().clone();
        let mut prefs = self
            .extras
            .repo
            .as_ref()
            .map(|s| s.prefs.clone())
            .unwrap_or_default();
        let write = shared::conflict_button(&mut config, &mut prefs, button, &[]);
        let result = self.apply_conflict_write(write, config, prefs, cx);
        self.after_repo_write(cx);
        if let Err(why) = result {
            self.say(Notice::error(why), cx);
        }
    }

    fn ask_delete_list(
        &mut self,
        question: String,
        button: RpButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = Spec {
            title: gitpoulpi_i18n::msg::list_editor::REMOVE_TITLE
                .get()
                .to_string(),
            lines: vec![question],
            choices: vec![
                Choice::new(gitpoulpi_i18n::msg::list_editor::CANCEL.get()),
                Choice::destructive(gitpoulpi_i18n::msg::list_editor::REMOVE.get()),
            ],
            hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
                .get()
                .to_string(),
            highlight_first: false,
            yes_no_keys: false,
        };
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            spec,
            move |answer, cx| {
                if answer == 1 {
                    let _ = me.update(cx, |v, cx| v.run_conflict_button(button, cx));
                }
            },
            || {},
        );
    }

    /// Writes the template file; `commit.template` follows when it named no file.
    fn save_template(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.extras.repo.as_mut() else {
            return;
        };
        let path = snap.template.path.clone();
        match shared::save_template(&mut snap.template, &snap.repo_config) {
            Err(err) => {
                let text = screen::repo_settings_error(err);
                self.say(Notice::error(text), cx);
            }
            Ok(saved) => {
                if let Some(value) = saved.set_commit_template {
                    let key = gitpoulpi_core::repo_config::COMMIT_TEMPLATE.to_string();
                    snap.repo_config.insert(key.clone(), Some(value.clone()));
                    if let Some(b) = backend(cx) {
                        b.submit(gitpoulpi_link::Action::SetRepoConfig {
                            key,
                            value: Some(value),
                        });
                    }
                }
                self.say(Notice::info(t::template_saved(path.display())), cx);
            }
        }
    }
}
