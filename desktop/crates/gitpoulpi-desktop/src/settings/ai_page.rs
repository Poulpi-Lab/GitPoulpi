//! The connection profiles of the AI page (Settings > AI): the list of `ai.profiles`, the rows of the
//! selected profile (a local agent's type, command, run mode, arguments and their options, model,
//! working folder, timeout and environment, or an HTTP provider's preset, model, base URL and key) and
//! the connection test. The rows and the list rules are `gitpoulpi_app::settings::{ai, lists::ai_profiles}`,
//! the agent catalog `gitpoulpi_config::ai_presets`. An API key goes into the credential helper only and is
//! never shown: the row says whether one is stored.

use std::collections::HashMap;

use gitpoulpi_app::settings::ai::{profile_rows, AiRowButton, AiRowTarget, ProfileCtx, TestView};
use gitpoulpi_app::settings::lists::ai_profiles::{
    self as shared, set_kind, set_text, SlotRefusal, TextSlot,
};
use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_config::ai_presets as presets;
use gitpoulpi_config::{set_list_in_file, AgentRunMode, AgentWorkdir, AiProfile, AiProviderKind};
use gitpoulpi_i18n::msg::ai_page as t;
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::lists::{Built, ListKind, ListPane};
use super::model::{Extras, Item};
use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::form_dialog::{self, Field, FormSpec};
use crate::prefs::PrefsStore;

/// What the page keeps between rebuilds.
#[derive(Debug, Clone, Default)]
pub struct AiState {
    /// The selected profile.
    pub selected: usize,
    /// The last connection test of each profile (by id).
    pub tests: HashMap<String, TestView>,
    /// Whether the key of a profile is stored, by key name: `None` while it is being looked at.
    pub key_present: HashMap<String, Option<bool>>,
}

/// The list and the rows of the selected profile.
pub fn build(extras: &Extras, config: &gitpoulpi_config::Config) -> Built {
    let ai = &config.ai;
    let state = &extras.ai;
    let at = shared::selected(ai, state.selected).unwrap_or(0);
    let profile = ai.profiles.get(at);
    let key_present = profile
        .filter(|p| !p.token_ref.is_empty())
        .map(|p| state.key_present.get(&p.token_ref).copied().unwrap_or(None));
    let test = profile.and_then(|p| state.tests.get(&p.id));
    let detail = profile_rows(&ProfileCtx {
        ai,
        selected: at,
        key_present,
        test,
        env_typing: None,
        enter_key_name: "Enter",
    });
    Built {
        general: Vec::new(),
        pane: ListPane {
            kind: ListKind::Ai,
            spec: shared::list_spec(ai),
            selected: at,
            presets: Vec::new(),
        },
        detail,
    }
}

/// A new agent type: each mode starts from the type's own defaults; a type with no terminal mode goes
/// back to headless.
fn reset_args_for(profile: &mut AiProfile, h: &'static presets::Harness) {
    profile.args = h.default_args();
    profile.terminal_args = h.default_args_for(AgentRunMode::Terminal);
    if h.terminal().is_none() {
        profile.run_mode = AgentRunMode::Headless;
    }
}

impl SettingsView {
    fn ai_selected(&self, cx: &Context<Self>) -> Option<usize> {
        shared::selected(&PrefsStore::get(cx).common().ai, self.extras.ai.selected)
    }

    /// Selects profile `index` of the list.
    pub(super) fn ai_select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.extras.ai.selected = index;
        self.rebuild(cx);
    }

    fn write_ai_profiles(
        &mut self,
        profiles: &[AiProfile],
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        PrefsStore::write_config_file(cx, |path| set_list_in_file(path, "ai.profiles", profiles))
            .map_err(|why| t::write_failed("ai.profiles", why))
    }

    /// Reads which keys are stored, off the window's thread.
    pub(super) fn probe_ai_keys(&mut self, cx: &mut Context<Self>) {
        let tokens = super::integrations::check::env(cx).tokens;
        // AI off: Settings does not spend a credential-helper call on every open.
        if !PrefsStore::get(cx).common().ai.enabled {
            return;
        }
        let refs: Vec<String> = PrefsStore::get(cx)
            .common()
            .ai
            .profiles
            .iter()
            .filter(|p| !p.token_ref.is_empty())
            .map(|p| p.token_ref.clone())
            .collect();
        if refs.is_empty() {
            return;
        }
        for r in &refs {
            self.extras.ai.key_present.entry(r.clone()).or_insert(None);
        }
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    refs.into_iter()
                        .map(|r| {
                            let has = tokens.has(&r);
                            (r, Some(has))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.extras.ai.key_present.extend(found);
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// A list gesture on `ai.profiles`.
    pub(super) fn ai_op(
        &mut self,
        op: &ListOp,
        cx: &mut Context<Self>,
    ) -> Result<Option<&'static str>, String> {
        let mut config = PrefsStore::get(cx).common().ai.clone();
        let Some(edit) = shared::apply_op(&mut config, op) else {
            return Ok(None);
        };
        self.write_ai_profiles(&config.profiles, cx)?;
        self.extras.ai.selected = edit.selected;
        if edit.clear_default {
            PrefsStore::set_setting(cx, "ai.default_profile", "")?;
        }
        for action in &edit.clear_actions {
            PrefsStore::set_setting(cx, &format!("ai.actions.{}.profile", action.key()), "")?;
        }
        if let Some(token_ref) = edit.delete_token {
            let tokens = super::integrations::check::env(cx).tokens;
            std::thread::spawn(move || {
                let _ = tokens.delete(&token_ref);
            });
        }
        if edit.probe_keys {
            self.probe_ai_keys(cx);
        }
        self.rebuild(cx);
        Ok(None)
    }

    /// An edit of a row of the selected profile.
    pub(super) fn edit_ai(
        &mut self,
        target: AiRowTarget,
        _item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if let Some(done) = self.edit_repo_ai(target, edit, cx) {
            return done;
        }
        let Some(i) = self.ai_selected(cx) else {
            return Ok(());
        };
        let mut profiles = PrefsStore::get(cx).common().ai.profiles.clone();
        let profile = &mut profiles[i];
        match (target, edit) {
            (AiRowTarget::ProfileKind, Edit::Index(next)) => {
                let Some(kind) = AiProviderKind::ALL.get(*next).copied() else {
                    return Ok(());
                };
                set_kind(profile, kind);
            }
            (AiRowTarget::ProfileHarness, Edit::Text(value)) => {
                let old = presets::harness_of(profile).map(|h| h.command);
                if value == presets::OTHER_HARNESS {
                    profile.harness = presets::OTHER_HARNESS.into();
                } else if let Some(h) = presets::harness_named(value) {
                    profile.harness = h.command.into();
                    // Picking a type writes its command; it is edited afterwards for an alias.
                    profile.command = h.command.into();
                    if old != Some(h.command) {
                        reset_args_for(profile, h);
                    }
                } else {
                    return Ok(());
                }
            }
            (AiRowTarget::ProfileRunMode, Edit::Text(value)) => {
                let mode = match value.as_str() {
                    "terminal" => AgentRunMode::Terminal,
                    "headless" => AgentRunMode::Headless,
                    _ => return Ok(()),
                };
                let harness = presets::harness_of(profile);
                if mode == AgentRunMode::Terminal && harness.and_then(|h| h.terminal()).is_none() {
                    return Ok(());
                }
                profile.run_mode = mode;
                if mode == AgentRunMode::Terminal && profile.terminal_args.is_empty() {
                    if let Some(h) = harness {
                        profile.terminal_args = h.default_args_for(mode);
                    }
                }
            }
            (AiRowTarget::ProfileWorkdir, Edit::Text(value)) => {
                profile.workdir = match value.as_str() {
                    "dedicated" => AgentWorkdir::Dedicated,
                    "repository" => AgentWorkdir::Repository,
                    "default" => AgentWorkdir::Default,
                    _ => return Ok(()),
                };
            }
            (AiRowTarget::ProfileEnvAdd, Edit::Text(value)) => {
                let typed = value.trim();
                let (name, given) = match typed.split_once('=') {
                    Some((n, v)) => (n.trim(), Some(v.trim())),
                    None => (typed, None),
                };
                if name.is_empty()
                    || name.contains(char::is_whitespace)
                    || profile.env.contains_key(name)
                {
                    return Ok(());
                }
                let suggested = presets::harness_of(profile)
                    .and_then(|h| h.env.iter().find(|e| e.name == name))
                    .map_or("", |e| e.value);
                profile
                    .env
                    .insert(name.to_string(), given.unwrap_or(suggested).to_string());
            }
            (AiRowTarget::ProfileAgentModel, Edit::Text(value)) => {
                let Some(h) = presets::harness_of(profile) else {
                    return Ok(());
                };
                let model = Some(value.trim()).filter(|m| !m.is_empty());
                let next = h.with_model(profile.active_args(), model);
                *profile.active_args_mut() = next;
            }
            (AiRowTarget::ProfileOptions, Edit::Text(value)) => {
                let option = presets::harness_of(profile)
                    .zip(value.parse::<usize>().ok())
                    .and_then(|(h, n)| h.options_for(profile.run_mode).get(n));
                let Some(option) = option else {
                    return Ok(());
                };
                let next = presets::Harness::toggle_option(option, profile.active_args());
                *profile.active_args_mut() = next;
            }
            (AiRowTarget::ProfilePreset, Edit::Text(value)) => {
                let Some(preset) = presets::provider_named(value) else {
                    return Ok(());
                };
                preset.apply(profile);
            }
            (
                AiRowTarget::ProfileName
                | AiRowTarget::ProfileModel
                | AiRowTarget::ProfileBaseUrl
                | AiRowTarget::ProfileArgs
                | AiRowTarget::ProfileTimeout,
                Edit::Text(draft),
            ) => {
                let slot = match target {
                    AiRowTarget::ProfileName => TextSlot::Name,
                    AiRowTarget::ProfileModel => TextSlot::Model,
                    AiRowTarget::ProfileBaseUrl => TextSlot::BaseUrl,
                    AiRowTarget::ProfileArgs => TextSlot::Arguments,
                    _ => TextSlot::Timeout,
                };
                if let Err(SlotRefusal::TimeoutNotANumber) = set_text(profile, slot, draft) {
                    return Err(t::TIMEOUT_NOT_A_NUMBER.get().to_string());
                }
            }
            (AiRowTarget::ProfileCommand, Edit::Text(draft)) => {
                // The type is kept when it is set; otherwise a command naming a known agent gives it.
                let old = presets::harness_of(profile).map(|h| h.command);
                profile.command = draft.trim().to_string();
                if profile.harness.trim().is_empty() {
                    match (presets::harness_for(&profile.command), old) {
                        (Some(h), _) => {
                            profile.harness = h.command.into();
                            if old != Some(h.command) {
                                reset_args_for(profile, h);
                            }
                        }
                        (None, Some(old)) => profile.harness = old.into(),
                        (None, None) => {}
                    }
                }
            }
            _ => return Ok(()),
        }
        if profiles == PrefsStore::get(cx).common().ai.profiles {
            return Ok(());
        }
        self.write_ai_profiles(&profiles, cx)?;
        self.probe_ai_keys(cx);
        self.rebuild(cx);
        Ok(())
    }

    /// An edit of a row of the repository AI page (`None`: not one of its rows). Each is written to the
    /// repository's own `repo-state.toml`; an override left empty is removed, so "inherit" is the absence
    /// of a table.
    fn edit_repo_ai(
        &mut self,
        target: AiRowTarget,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        use gitpoulpi_app::settings::ai::{AiScope, AiSection};
        use gitpoulpi_config::RepoInstructionsMode;
        Some(match (target, edit) {
            (AiRowTarget::RepoMode, Edit::Index(next)) => {
                let mode = *RepoInstructionsMode::ALL.get(*next)?;
                let result = self.save_prefs(|p| {
                    p.ai_instructions.mode = mode;
                    true
                });
                self.after_repo_write(cx);
                result
            }
            (AiRowTarget::ActionProfile(AiScope::Repo, action), Edit::Index(next)) => {
                let id = gitpoulpi_app::settings::lists::ai_profiles::action_profile_for_choice(
                    &PrefsStore::get(cx).common().ai,
                    *next,
                );
                self.edit_repo_override(action, cx, move |o| o.profile = id)
            }
            (AiRowTarget::Instructions(AiScope::Repo, section), Edit::Text(text)) => {
                let text = text.clone();
                match section {
                    AiSection::Action(action) => {
                        self.edit_repo_override(action, cx, move |o| o.instructions = text)
                    }
                    _ => {
                        let result = self.save_prefs(|p| {
                            p.ai_instructions.text = text;
                            true
                        });
                        self.after_repo_write(cx);
                        result
                    }
                }
            }
            _ => return None,
        })
    }

    /// Changes this repository's override for `action` and saves `repo-state.toml`.
    fn edit_repo_override(
        &mut self,
        action: gitpoulpi_config::AiAction,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut gitpoulpi_config::AiActionSettings),
    ) -> Result<(), String> {
        let ai = PrefsStore::get(cx).common().ai.clone();
        let result = self.save_prefs(|p| {
            let mut o = p.ai_override(action.key(), &ai).unwrap_or_default();
            change(&mut o);
            p.ai_presets.remove(action.key());
            if o.is_empty() {
                p.ai_overrides.remove(action.key());
            } else {
                p.ai_overrides.insert(action.key().to_string(), o);
            }
            true
        });
        self.after_repo_write(cx);
        result
    }

    /// A button of the selected profile.
    pub(super) fn press_ai(
        &mut self,
        button: AiRowButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            AiRowButton::Test => self.test_ai_profile(cx),
            AiRowButton::EnvRemove(n) => {
                let Some(i) = self.ai_selected(cx) else {
                    return;
                };
                let mut profiles = PrefsStore::get(cx).common().ai.profiles.clone();
                if let Some(name) = profiles[i].env.keys().nth(n).cloned() {
                    profiles[i].env.remove(&name);
                    let result = self.write_ai_profiles(&profiles, cx);
                    self.finished(result, cx);
                    self.rebuild(cx);
                }
            }
            AiRowButton::EnvEdit(n) => self.open_env_form(n, window, cx),
            AiRowButton::OpenAgent => {
                let Some(i) = self.ai_selected(cx) else {
                    return;
                };
                let profile = PrefsStore::get(cx).common().ai.profiles[i].clone();
                // Without a repository the agent runs in its own dedicated folder.
                let root = super::active_root(cx).unwrap_or_default();
                let notice = match crate::launch::open_agent(
                    PrefsStore::get(cx).common(),
                    &profile,
                    &root,
                ) {
                    Ok(done) => Notice::info(done),
                    Err(why) => Notice::error(why),
                };
                self.say(notice, cx);
            }
            AiRowButton::ResetRepo(action) => {
                let result = self.edit_repo_override(action, cx, |o| *o = Default::default());
                self.finished(result, cx);
            }
        }
    }

    /// The value of a variable of the profile's environment, typed from scratch when it is a secret.
    fn open_env_form(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.ai_selected(cx) else {
            return;
        };
        let profile = PrefsStore::get(cx).common().ai.profiles[i].clone();
        let Some((name, value)) = profile
            .env
            .iter()
            .nth(n)
            .map(|(k, v)| (k.clone(), v.clone()))
        else {
            return;
        };
        let secret = presets::env_value_is_secret(&name, &value);
        let field = if secret {
            Field::secret(name.clone(), "")
        } else {
            Field::text(name.clone(), "", &value)
        };
        let spec = FormSpec {
            title: name.clone(),
            intro: Vec::new(),
            fields: vec![field],
            submit: gitpoulpi_i18n::msg::keys_page::BTN_SAVE.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |values, _, cx| {
                let typed = values.text(0).to_string();
                // A hidden value is typed from scratch: empty leaves it alone.
                if secret && typed.is_empty() {
                    return;
                }
                let _ = me.update(cx, |v, cx| {
                    let mut profiles = PrefsStore::get(cx).common().ai.profiles.clone();
                    if let Some(p) = profiles.get_mut(i) {
                        p.env.insert(name, typed);
                    }
                    let result = v.write_ai_profiles(&profiles, cx);
                    v.finished(result, cx);
                    v.rebuild(cx);
                });
            },
        );
    }

    /// The form that stores the API key of the selected profile: masked while typed, kept in the
    /// credential helper, never shown again.
    pub fn open_ai_key_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.ai_selected(cx) else {
            return;
        };
        let profile = PrefsStore::get(cx).common().ai.profiles[i].clone();
        let spec = FormSpec {
            title: t::API_KEY.get().to_string(),
            intro: Vec::new(),
            fields: vec![Field::secret(t::API_KEY.get(), "")],
            submit: gitpoulpi_i18n::msg::keys_page::BTN_SAVE.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |values| {
                if values.text(0).trim().is_empty() {
                    Err(t::EMPTY_KEY.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |values, _, cx| {
                let key = values.text(0).trim().to_string();
                let _ = me.update(cx, |v, cx| v.store_ai_key(profile, key, cx));
            },
        );
    }

    fn store_ai_key(&mut self, profile: AiProfile, key: String, cx: &mut Context<Self>) {
        let mut profile = profile;
        if profile.token_ref.is_empty() {
            profile.token_ref = AiProfile::token_ref_for(&profile.id);
            let mut profiles = PrefsStore::get(cx).common().ai.profiles.clone();
            if let Some(p) = profiles.iter_mut().find(|p| p.id == profile.id) {
                p.token_ref = profile.token_ref.clone();
            }
            if let Err(why) = self.write_ai_profiles(&profiles, cx) {
                self.say(Notice::error(why), cx);
                return;
            }
        }
        let token_ref = profile.token_ref.clone();
        self.extras.ai.key_present.insert(token_ref.clone(), None);
        self.say(Notice::info(t::STORING_KEY.get()), cx);
        let tokens = super::integrations::check::env(cx).tokens;
        cx.spawn(async move |this, cx| {
            let r = token_ref.clone();
            let result = cx
                .background_executor()
                .spawn(async move { tokens.store(&r, &key).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.extras.ai.key_present.insert(token_ref, Some(true));
                        this.say(Notice::info(t::KEY_SAVED.get()), cx);
                    }
                    Err(why) => {
                        this.extras.ai.key_present.insert(token_ref, Some(false));
                        this.say(Notice::error(t::key_not_saved(why)), cx);
                    }
                }
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// "Test connection": a one-line request to the profile's provider or agent, off the window's thread.
    pub fn test_ai_profile(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.ai_selected(cx) else {
            return;
        };
        let profile = PrefsStore::get(cx).common().ai.profiles[i].clone();
        let id = profile.id.clone();
        self.extras.ai.tests.insert(id.clone(), TestView::Running);
        self.rebuild(cx);
        let tokens = super::integrations::check::env(cx).tokens;
        let repo = super::active_root(cx);
        let fake = crate::ai::state::test_client();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let key = if profile.kind.needs_key() && !profile.token_ref.is_empty() {
                        tokens.load(&profile.token_ref).ok().flatten()
                    } else {
                        None
                    };
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    runtime
                        .block_on(async {
                            if let Some(client) = fake {
                                return gitpoulpi_ai::test_connection(&*client).await;
                            }
                            let client = gitpoulpi_ai::client_for_network_in(
                                &profile,
                                key,
                                repo.as_deref(),
                                &gitpoulpi_ai::Privacy::default(),
                            )?;
                            gitpoulpi_ai::test_connection(&*client).await
                        })
                        .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let state = match result {
                    Ok(()) => TestView::Ok,
                    Err(why) => TestView::Failed(why),
                };
                this.extras.ai.tests.insert(id, state);
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// The test state of the selected profile (tests read it).
    pub fn ai_test_state(&self, cx: &Context<Self>) -> Option<&TestView> {
        let i = self.ai_selected(cx)?;
        let id = &PrefsStore::get(cx).common().ai.profiles.get(i)?.id;
        self.extras.ai.tests.get(id)
    }

    /// Whether the key of the selected profile is known to be stored.
    pub fn ai_key_stored(&self, cx: &Context<Self>) -> Option<bool> {
        let i = self.ai_selected(cx)?;
        let r = &PrefsStore::get(cx).common().ai.profiles.get(i)?.token_ref;
        self.extras.ai.key_present.get(r).copied().flatten()
    }
}

/// Whether this build has the feature an AI action needs (an action it lacks has no block).
fn action_built(action: gitpoulpi_config::AiAction) -> bool {
    use gitpoulpi_config::AiAction as A;
    match action {
        A::RewriteScript | A::RewriteRules => cfg!(feature = "history-rewrite"),
        _ => true,
    }
}

/// Repo-Specific Settings > AI for the repository of the active tab: one block per action, each row an
/// override of the global page (empty inherits). The code review context rows of the terminal UI are
/// not on this page yet.
pub fn repo_rows(
    extras: &Extras,
    config: &gitpoulpi_config::Config,
) -> Option<Vec<gitpoulpi_app::settings::Row>> {
    use gitpoulpi_app::settings::ai::{repo_rows, RepoAiCtx, RepoAiPiece};
    let snap = extras.repo.as_ref()?;
    let pieces = repo_rows(
        &RepoAiCtx {
            ai: &config.ai,
            prefs: &snap.prefs,
            repo_label: &snap.label,
        },
        action_built,
    );
    Some(
        pieces
            .into_iter()
            .filter_map(|p| match p {
                RepoAiPiece::Row(row) => Some(*row),
                RepoAiPiece::Slot(_) => None,
            })
            .collect(),
    )
}
