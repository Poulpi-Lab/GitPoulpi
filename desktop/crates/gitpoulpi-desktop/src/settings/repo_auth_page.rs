//! The SSH & credentials page (Settings > Repository): how the active repository signs in over HTTPS
//! and SSH. The profile belongs to the daemon (`RepoAuthGet / Set / Clear / Test`); the page keeps a
//! draft that Save sends whole, and never writes the profile itself. A helper or a token command is
//! confirmed first, with the command verbatim and its SHA-256, no default answer. The rows, the draft
//! and the lines of the connection test are `gitpoulpi_app::settings::repo_auth`.

use gitpoulpi_app::settings::repo_auth::{
    self as shared, results, Draft, HttpsKind, RaButton, RaTarget, RowsCtx, TestState,
};
use gitpoulpi_app::settings::Row;
use gitpoulpi_config::Config;
use gitpoulpi_core::domain::{
    HttpsAuth, OperationKind, RemoteAccessReport, RepoAuthProfile, RepoAuthSetArgs,
    RepoAuthTestArgs, RepoAuthView,
};
use gitpoulpi_i18n::msg::{repo_auth as t, settings_screen as screen};
use gitpoulpi_session::RepoState;
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::model::{Extras, Item};
use super::view::SettingsView;
use crate::dialogs::{self, Choice, Spec};

/// What the page keeps between rebuilds.
#[derive(Debug, Clone, Default)]
pub struct AuthState {
    /// The daemon's view arrived.
    pub loaded: bool,
    pub view: RepoAuthView,
    /// The stored profile with its commands (the daemon's view blanks them).
    pub stored: RepoAuthProfile,
    pub baseline: Draft,
    pub draft: Draft,
    pub status: Option<String>,
    /// A save, a clear or a test is in flight.
    pub busy: bool,
    pub testing: bool,
    /// Private keys found in the home folder's `.ssh`.
    pub keys: Vec<String>,
    keys_scanned: bool,
    /// The next answer of the daemon replaces the unsaved edits (after a save, a clear or a revert).
    reset_on_get: bool,
    /// The key text the permission check was started for, and what it found (other accounts can read it).
    acl_path: Option<String>,
    acl_exposed: bool,
    /// "Restrict to my account" runs.
    acl_fixing: bool,
    /// "Move into GitPoulpi" runs (the profile save, then the removal of the pin).
    pin_move_busy: bool,
}

impl AuthState {
    /// The draft differs from what is stored.
    pub fn dirty(&self) -> bool {
        self.loaded && self.draft != self.baseline
    }
}

/// The rows of the page for the repository of the active tab.
pub fn rows(extras: &Extras, config: &Config) -> Option<Vec<Row>> {
    let snap = extras.repo.as_ref()?;
    let ra = &extras.auth;
    let accounts = shared::accounts(&ra.view.remotes, &config.integrations);
    let state = RepoState::load(&snap.state_path).unwrap_or_default();
    let repo_helpers = ra
        .view
        .overrides
        .iter()
        .filter(|o| {
            o.key == "credential.helper" && matches!(o.scope.as_str(), "local" | "worktree")
        })
        .map(|o| (o.value.clone(), o.origin.clone()))
        .collect();
    let cx = RowsCtx {
        draft: &ra.draft,
        dirty: ra.dirty(),
        view: &ra.view,
        accounts_offered: true,
        accounts: &accounts,
        scope_notes: None,
        repo_helpers,
        keys: &ra.keys,
        key_exposed: ra.acl_exposed
            && ra.acl_path.as_deref() == Some(ra.draft.key.trim())
            && ra.draft.ssh == shared::SshKind::KeyFile,
        assignment_blocked: state.assignment_blocked,
        post_as: state.hosting_post_as.as_deref().unwrap_or(""),
        loaded: ra.loaded,
        busy: ra.busy || ra.testing || ra.acl_fixing,
        pin_move_busy: ra.pin_move_busy,
        test: if ra.testing {
            TestState::Spinner(t::test_running("\u{2026}"))
        } else {
            TestState::Idle
        },
        status: ra.status.as_deref(),
    };
    Some(shared::rows(&cx))
}

/// Lists the private keys of `<home>/.ssh` (a file with a `.pub` beside it, or named `id_*`) plus
/// `extra` (the integrations' own keys).
fn scan_keys(home: Option<std::path::PathBuf>, extra: Vec<String>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if let Some(dir) = home.map(|h| h.join(".ssh")) {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let is_private = path.is_file()
                    && !name.ends_with(".pub")
                    && !matches!(
                        name.as_str(),
                        "known_hosts" | "known_hosts.old" | "config" | "authorized_keys"
                    )
                    && (name.starts_with("id_")
                        || path.with_file_name(format!("{name}.pub")).is_file());
                if is_private {
                    found.push(path.to_string_lossy().into_owned());
                }
            }
        }
    }
    found.extend(extra);
    found.sort();
    found.dedup();
    found
}

/// The stored profile with its commands, from the private file (the daemon's view blanks them).
fn read_stored(
    paths: Option<&gitpoulpi_config::ConfigPaths>,
    root: &std::path::Path,
) -> Option<RepoAuthProfile> {
    gitpoulpi_session::load_repo_auth(paths?, root)
        .ok()
        .flatten()
        .map(|record| record.profile())
}

/// `~` and `~/...` as the home folder (ssh does the same for `-i`).
fn expand(text: &str) -> std::path::PathBuf {
    let rest = text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\"));
    match (rest, gitpoulpi_config::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => std::path::PathBuf::from(text),
    }
}

fn backend(cx: &gpui_kit::App) -> Option<crate::daemon::Shared> {
    let ws = crate::app::workspace_of(cx)?;
    Some(ws.read(cx).backend().clone())
}

impl SettingsView {
    fn ra(&mut self) -> &mut AuthState {
        &mut self.extras.auth
    }

    /// Reads the profile's view from the daemon (and scans for keys once).
    pub(super) fn ask_repo_auth(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.extras.repo.clone() else {
            return;
        };
        let Some(backend) = backend(cx) else { return };
        if !self.extras.auth.keys_scanned {
            self.extras.auth.keys_scanned = true;
            let extra: Vec<String> = crate::prefs::PrefsStore::get(cx)
                .common()
                .integrations
                .iter()
                .filter_map(|i| i.ssh.as_ref()?.private_key_path.clone())
                .collect();
            cx.spawn(async move |this, cx| {
                let keys = cx
                    .background_executor()
                    .spawn(async move { scan_keys(gitpoulpi_config::home_dir(), extra) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.extras.auth.keys = keys;
                    this.rebuild(cx);
                });
            })
            .detach();
        }
        let paths = crate::prefs::PrefsStore::get(cx).paths().cloned();
        let get = backend.call::<RepoAuthView>(OperationKind::RepoAuthGet, serde_json::json!({}));
        cx.spawn(async move |this, cx| {
            let answer = get.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(view) => {
                        let stored = read_stored(paths.as_ref(), &snap.root)
                            .unwrap_or_else(|| view.profile.clone());
                        this.repo_auth_view(view, stored);
                    }
                    Err(why) => this.ra().status = Some(t::load_failed(why)),
                }
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// Installs a view and the stored profile. The first one, and the one after our own save, replace
    /// the draft; a later one keeps the edits.
    pub fn repo_auth_view(&mut self, view: RepoAuthView, stored: RepoAuthProfile) {
        let ra = self.ra();
        let replace = !ra.loaded || ra.reset_on_get || !ra.dirty();
        ra.view = view;
        ra.stored = stored;
        ra.baseline = Draft::from_profile(&ra.stored);
        if replace {
            ra.draft = ra.baseline.clone();
        }
        ra.loaded = true;
        ra.reset_on_get = false;
    }

    /// An edit of a row of the page.
    pub(super) fn edit_repo_auth(
        &mut self,
        target: RaTarget,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let _ = item;
        let config = crate::prefs::PrefsStore::get(cx).common().clone();
        let accounts = {
            let ra = &self.extras.auth;
            shared::accounts(&ra.view.remotes, &config.integrations)
        };
        match (target, edit) {
            (RaTarget::PostAs, Edit::Text(v)) => {
                // A setting of the repository, not part of the profile: saved at once.
                self.save_repo_state(|s| {
                    s.hosting_post_as = Some(v.trim().to_string()).filter(|t| !t.is_empty())
                })?;
            }
            (RaTarget::Assignment, Edit::Index(next)) => {
                let blocked = *next == 1;
                self.save_repo_state(|s| s.assignment_blocked = blocked)?;
            }
            (_, Edit::Text(v)) => {
                let text = v.trim().to_string();
                let d = &mut self.ra().draft;
                match target {
                    RaTarget::Username => d.username = text,
                    RaTarget::Helper => d.helper = text,
                    RaTarget::Command => d.command = text,
                    RaTarget::Hosts => d.hosts = text,
                    RaTarget::Cache => d.cache = text,
                    RaTarget::Key => d.key = text,
                    RaTarget::KnownHosts => d.known_hosts = text,
                    _ => {}
                }
            }
            (_, Edit::Toggle(on)) => {
                let d = &mut self.ra().draft;
                match target {
                    RaTarget::IgnoreHelpers => d.ignore_repo_helpers = *on,
                    RaTarget::Strict => d.strict = *on,
                    RaTarget::UseForHosting => d.use_for_hosting = *on,
                    _ => {}
                }
            }
            (_, Edit::Index(next)) => match target {
                RaTarget::HttpsSource => {
                    if let Some(kind) = shared::https_kinds(true).get(*next) {
                        self.ra().draft.https = *kind;
                    }
                }
                RaTarget::SshSource => {
                    if let Some(kind) = shared::ssh_kinds(true).get(*next) {
                        self.ra().draft.ssh = *kind;
                    }
                }
                RaTarget::Account | RaTarget::SshAccount => {
                    let id = next
                        .checked_sub(1)
                        .and_then(|i| accounts.get(i))
                        .map(|(id, _)| id.clone())
                        .unwrap_or_default();
                    if target == RaTarget::Account {
                        self.ra().draft.account = id;
                    } else {
                        self.ra().draft.ssh_account = id;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        self.rebuild(cx);
        Ok(())
    }

    fn save_repo_state(&mut self, change: impl FnOnce(&mut RepoState)) -> Result<(), String> {
        let Some(snap) = self.extras.repo.as_ref() else {
            return Err(screen::NONE.get().to_string());
        };
        let mut state = RepoState::load(&snap.state_path).map_err(screen::repo_settings_error)?;
        change(&mut state);
        state
            .save(&snap.state_path)
            .map_err(screen::repo_settings_error)
    }

    /// A button of the page.
    pub(super) fn press_repo_auth(
        &mut self,
        button: RaButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            RaButton::Test => {
                if self.extras.auth.dirty() {
                    self.ra().status = Some(t::TEST_SAVE_FIRST.get().to_string());
                } else {
                    self.start_auth_test(window, cx);
                }
            }
            RaButton::Save => self.save_auth(window, cx),
            RaButton::Revert => {
                let ra = self.ra();
                ra.draft = ra.baseline.clone();
                ra.status = Some(t::REVERTED.get().to_string());
            }
            RaButton::UseDefaults => self.ask_auth_defaults(window, cx),
            RaButton::Clear => self.clear_auth(cx),
            RaButton::ImportHelper => {
                let helper = self
                    .extras
                    .auth
                    .view
                    .overrides
                    .iter()
                    .find(|o| {
                        o.key == "credential.helper"
                            && matches!(o.scope.as_str(), "local" | "worktree")
                    })
                    .map(|o| o.value.clone());
                let ra = self.ra();
                match helper {
                    Some(value) => {
                        ra.draft.https = HttpsKind::Helper;
                        ra.draft.helper = value;
                        ra.status = Some(t::IMPORT_DONE.get().to_string());
                    }
                    None => ra.status = Some(t::IMPORT_NONE.get().to_string()),
                }
            }
            RaButton::MovePin => self.move_pin(cx),
            RaButton::RestrictKey => self.restrict_key(cx),
        }
        self.rebuild(cx);
    }

    /// Starts the permission check when the draft's key changed (a key on a slow share would stall a
    /// frame, so it runs off the window's thread). Called on every rebuild: it does nothing when the
    /// key is the one already looked at.
    pub(super) fn refresh_key_acl(&mut self, cx: &mut Context<Self>) {
        let ra = self.ra();
        let want = (ra.loaded
            && ra.draft.ssh == shared::SshKind::KeyFile
            && !ra.draft.key.trim().is_empty())
        .then(|| ra.draft.key.trim().to_string());
        if ra.acl_path == want {
            return;
        }
        ra.acl_path = want.clone();
        ra.acl_exposed = false;
        let Some(key) = want else { return };
        cx.spawn(async move |this, cx| {
            let path = key.clone();
            let exposed = cx
                .background_executor()
                .spawn(
                    async move { gitpoulpi_config::secure_fs::readable_by_others(&expand(&path)) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                // The draft moved on while the check ran: its own check follows.
                if this.ra().acl_path.as_deref() == Some(key.as_str()) {
                    this.ra().acl_exposed = exposed;
                    this.rebuild(cx);
                }
            });
        })
        .detach();
    }

    /// "Restrict to my account": `chmod 600` (Unix) or a user-only DACL (Windows) on the key file, off
    /// the window's thread; the check then looks again.
    fn restrict_key(&mut self, cx: &mut Context<Self>) {
        let ra = self.ra();
        let key = ra.draft.key.trim().to_string();
        if ra.acl_fixing || key.is_empty() {
            return;
        }
        ra.acl_fixing = true;
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    gitpoulpi_config::secure_fs::restrict_to_user(&expand(&key))
                        .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let ra = this.ra();
                ra.acl_fixing = false;
                match done {
                    Ok(()) => {
                        ra.status = Some(t::ACL_DONE.get().to_string());
                        // Look again: the answer decides whether the warning goes.
                        ra.acl_path = None;
                    }
                    Err(why) => ra.status = Some(t::acl_failed(why)),
                }
                this.rebuild(cx);
            });
        })
        .detach();
        self.rebuild(cx);
    }

    /// "Move into GitPoulpi": saves the equivalent key-file profile, then (when that is saved) unsets
    /// the repository's own `core.sshCommand`. The profile write is a setting and the unset is not
    /// journaled either (nothing is lost: the key is now in the profile), so neither is undoable; a
    /// failed save leaves the pin alone and a failed unset leaves both, which sign in with the same key.
    fn move_pin(&mut self, cx: &mut Context<Self>) {
        let Some(backend) = backend(cx) else { return };
        let Some(key) = shared::pin(&self.extras.auth.view)
            .and_then(|pin| gitpoulpi_core::repo_config::key_of_ssh_command(&pin))
        else {
            return;
        };
        let ra = self.ra();
        if ra.pin_move_busy {
            return;
        }
        if ra.dirty() {
            ra.status = Some(t::PIN_SAVE_FIRST.get().to_string());
            return;
        }
        if !matches!(
            ra.stored.ssh,
            None | Some(gitpoulpi_core::domain::SshAuth::System)
        ) {
            ra.status = Some(t::PIN_SSH_TAKEN.get().to_string());
            return;
        }
        let mut profile = ra.stored.clone();
        profile.ssh = Some(gitpoulpi_core::domain::SshAuth::KeyFile {
            key: key.clone(),
            known_hosts: None,
            strict_host_key: false,
        });
        ra.pin_move_busy = true;
        ra.status = Some(t::SAVING.get().to_string());
        let args = RepoAuthSetArgs {
            profile,
            confirm: false,
        };
        let set = backend.call::<serde_json::Value>(
            OperationKind::RepoAuthSet,
            serde_json::to_value(&args).unwrap_or_default(),
        );
        let unset = backend.call::<serde_json::Value>(
            OperationKind::SetSshCommand,
            serde_json::json!({ "command": null }),
        );
        cx.spawn(async move |this, cx| {
            let saved = set.await;
            // The pin goes only once the profile is saved.
            let outcome = match saved {
                Ok(_) => Some(unset.await),
                Err(why) => {
                    drop(unset);
                    let _ = this.update(cx, |this, cx| {
                        let ra = this.ra();
                        ra.pin_move_busy = false;
                        ra.status = Some(t::refused(why));
                        this.rebuild(cx);
                    });
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                let ra = this.ra();
                ra.pin_move_busy = false;
                ra.status = Some(match outcome {
                    Some(Ok(_)) => t::pin_moved(key),
                    Some(Err(why)) => t::pin_unset_failed(why),
                    None => String::new(),
                });
                ra.reset_on_get = true;
                this.ask_repo_auth(cx);
                this.rebuild(cx);
            });
        })
        .detach();
        self.rebuild(cx);
    }

    /// The question before the profile is forgotten (a palette command and the button).
    pub fn ask_auth_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let spec = Spec {
            title: t::DEFAULTS_TITLE.get().to_string(),
            lines: vec![t::DEFAULTS_BODY.get().to_string()],
            choices: vec![
                Choice::new(screen::CANCEL.get()),
                Choice::destructive(t::DEFAULTS_CONFIRM.get()),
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
                    let _ = me.update(cx, |v, cx| v.clear_auth(cx));
                }
            },
            || {},
        );
    }

    fn clear_auth(&mut self, cx: &mut Context<Self>) {
        let Some(backend) = backend(cx) else { return };
        self.ra().busy = true;
        self.ra().status = Some(t::SAVING.get().to_string());
        let clear = backend.call::<bool>(OperationKind::RepoAuthClear, serde_json::json!({}));
        cx.spawn(async move |this, cx| {
            let answer = clear.await;
            let _ = this.update(cx, |this, cx| {
                let ra = this.ra();
                ra.busy = false;
                match answer {
                    Ok(had) => {
                        ra.status = Some(
                            if had {
                                t::CLEARED.get()
                            } else {
                                t::NOTHING_TO_CLEAR.get()
                            }
                            .to_string(),
                        );
                        ra.reset_on_get = true;
                        this.ask_repo_auth(cx);
                    }
                    Err(why) => ra.status = Some(t::refused(why)),
                }
                this.rebuild(cx);
            });
        })
        .detach();
    }

    fn save_auth(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ra = &self.extras.auth;
        let profile = match ra.draft.to_profile(&ra.stored) {
            Ok(p) => p,
            Err(why) => {
                self.ra().status = Some(t::invalid(why));
                return;
            }
        };
        if !ra.draft.needs_confirm(&ra.stored) {
            return self.send_auth(profile, cx);
        }
        let (heading, shown) = match &profile.https {
            Some(HttpsAuth::Helper { helper, .. }) => {
                (t::CONFIRM_HELPER_HEADING.get(), helper.clone())
            }
            Some(HttpsAuth::TokenCommand { argv, .. }) => {
                (t::CONFIRM_COMMAND_HEADING.get(), shared::join_command(argv))
            }
            _ => return self.send_auth(profile, cx),
        };
        let hash = profile
            .https
            .as_ref()
            .and_then(HttpsAuth::command_sha256)
            .unwrap_or_default();
        let spec = Spec {
            title: t::CONFIRM_TITLE.get().to_string(),
            lines: vec![
                t::CONFIRM_QUESTION.get().to_string(),
                heading.to_string(),
                shown,
                t::confirm_hash(hash),
            ],
            choices: vec![
                Choice::new(t::ANSWER_CANCEL.get()),
                Choice::destructive(t::ANSWER_SAVE.get()),
            ],
            hint: t::CONFIRM_HINT.get().to_string(),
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
                    let _ = me.update(cx, |v, cx| v.send_auth(profile, cx));
                }
            },
            || {},
        );
    }

    /// Sends the whole profile to the daemon. A command source was confirmed by the person already.
    pub fn send_auth(&mut self, profile: RepoAuthProfile, cx: &mut Context<Self>) {
        let Some(backend) = backend(cx) else { return };
        let confirm = matches!(
            profile.https,
            Some(HttpsAuth::Helper { .. }) | Some(HttpsAuth::TokenCommand { .. })
        );
        let args = RepoAuthSetArgs { profile, confirm };
        self.ra().busy = true;
        self.ra().status = Some(t::SAVING.get().to_string());
        let set = backend.call::<serde_json::Value>(
            OperationKind::RepoAuthSet,
            serde_json::to_value(&args).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = set.await;
            let _ = this.update(cx, |this, cx| {
                let ra = this.ra();
                ra.busy = false;
                match answer {
                    Ok(_) => {
                        ra.status = Some(t::SAVED.get().to_string());
                        ra.reset_on_get = true;
                        this.ask_repo_auth(cx);
                    }
                    Err(why) => ra.status = Some(t::refused(why)),
                }
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// The connection test: the fetch check first, then the push check (the daemon keeps one
    /// credential outcome per repository, so they run one after the other).
    pub fn start_auth_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let Some(backend) = backend(cx) else { return };
        if self.extras.auth.testing {
            return;
        }
        self.ra().testing = true;
        self.ra().status = None;
        let call = move |push: bool| {
            backend.call::<Vec<RemoteAccessReport>>(
                OperationKind::RepoAuthTest,
                serde_json::to_value(RepoAuthTestArgs { remote: None, push }).unwrap_or_default(),
            )
        };
        let (fetch, push) = (call(false), call(true));
        cx.spawn(async move |this, cx| {
            let fetch = fetch.await;
            let push = match &fetch {
                Ok(_) => Some(push.await),
                Err(_) => None,
            };
            let _ = this.update(cx, |this, cx| {
                let identities = this.extras.auth.view.remotes.clone();
                this.ra().testing = false;
                let lines = match (fetch, push) {
                    (Ok(fetch), Some(Ok(push))) => {
                        results::lines(&identities, &fetch, &push, &|detail| {
                            gitpoulpi_link::friendly::wording(detail.kind(), &detail.stderr)
                        })
                    }
                    (Err(why), _) | (_, Some(Err(why))) => results::error_lines(&why),
                    _ => Vec::new(),
                };
                this.show_auth_results(lines, cx);
                this.rebuild(cx);
            });
        })
        .detach();
    }

    fn show_auth_results(&mut self, lines: Vec<results::Line>, cx: &mut Context<Self>) {
        self.extras.auth_results = lines.into_iter().map(|(_, text)| text).collect();
        cx.notify();
    }

    /// The page's draft and what the daemon answered last.
    pub fn auth(&self) -> &AuthState {
        &self.extras.auth
    }

    /// The lines of the last connection test (the panel under the rows shows them until closed).
    pub fn auth_results(&self) -> &[String] {
        &self.extras.auth_results
    }

    /// Closes the results panel.
    pub fn close_auth_results(&mut self, cx: &mut Context<Self>) {
        self.extras.auth_results.clear();
        cx.notify();
    }
}
