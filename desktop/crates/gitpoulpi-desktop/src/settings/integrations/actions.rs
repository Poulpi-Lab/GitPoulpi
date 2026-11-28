//! What the Integrations page does: the connect form, Connect and Check (the network call runs off the
//! window's thread), Disconnect, Remove, the token page and the Radar options of a profile. A token goes
//! only into the credential helper, after the check passed; it is never shown and never written to a
//! file.

use gitpoulpi_app::settings::integrations as shared;
use gitpoulpi_config::{
    set_list_in_file, AccountField, ConnectedUser, Integration, IntegrationKind, RemoteReviewMode,
};
use gitpoulpi_hosting::TrustGate;
use gitpoulpi_i18n::msg::{
    integrations as msg, integrations_page as msg2, list_editor, local_issues,
    settings_screen as screen, trust_dialog as tmsg,
};
use gpui_kit::{Context, Window};

use super::check::{self, TrustOptions};
use super::rows::{self, ADD, ADD_KEY, CHECK, DISCONNECT, EDIT, REMOVE};
use crate::commands::picker::{self, PickRow, Provider};
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec, Values};
use crate::prefs::PrefsStore;
use crate::settings::edit::Edit;
use crate::settings::model::Item;
use crate::settings::view::SettingsView;

/// What the page's keys do (`integrations.*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntOp {
    Add,
    Edit,
    OpenToken,
    Remove,
}

/// Where the fields of a connect form are.
#[derive(Debug, Clone, Copy, Default)]
struct Layout {
    host: Option<usize>,
    org: Option<usize>,
    account: Option<usize>,
    token: Option<usize>,
    plain: Option<usize>,
    strict: Option<usize>,
}

fn host_texts(kind: IntegrationKind) -> (&'static str, &'static str, &'static str) {
    use IntegrationKind as K;
    let (name, example) = match kind {
        K::JiraCloud => (msg2::HOST_SITE, msg2::HOST_SITE_EXAMPLE),
        K::AzureDevopsServer => (msg2::HOST_COLLECTION, msg2::HOST_COLLECTION_EXAMPLE),
        K::JiraDataCenter => (msg2::HOST_SERVER, msg2::HOST_SERVER_EXAMPLE),
        K::Youtrack => (msg2::HOST_SITE, msg2::HOST_YOUTRACK_EXAMPLE),
        K::Redmine => (msg2::HOST_SITE, msg2::HOST_REDMINE_EXAMPLE),
        K::Gerrit => (msg2::HOST_SERVER, msg2::HOST_GERRIT_EXAMPLE),
        _ => (msg::HOST_DOMAIN, msg::HOST_EXAMPLE),
    };
    let placeholder = match kind {
        K::Forgejo => "codeberg.org",
        K::Gitea => "gitea.example.com",
        K::Youtrack => "acme.youtrack.cloud",
        K::Redmine => "redmine.example.com",
        K::Gerrit => "gerrit.example.com",
        _ => "gitlab.example.com",
    };
    (name.get(), example.get(), placeholder)
}

/// The form of a product, filled from `editing` when a profile is edited.
fn form_spec(kind: IntegrationKind, editing: Option<&Integration>) -> (FormSpec, Layout) {
    let caps = kind.capabilities();
    let mut fields = Vec::new();
    let mut layout = Layout::default();
    let mut intro = Vec::new();
    let current_url = editing.map(|e| e.url.clone()).unwrap_or_default();
    if caps.local_folder {
        layout.host = Some(fields.len());
        fields.push(Field::text(
            local_issues::FOLDER_LABEL.get(),
            "docs/issues",
            &current_url,
        ));
        intro.push(local_issues::FOLDER_EXAMPLE.get().to_string());
    } else if caps.needs_host {
        let (name, example, placeholder) = host_texts(kind);
        layout.host = Some(fields.len());
        let shown = current_url
            .strip_prefix("https://")
            .unwrap_or(&current_url)
            .to_string();
        fields.push(Field::text(name, placeholder, &shown));
        intro.push(example.to_string());
    }
    if caps.org {
        layout.org = Some(fields.len());
        let org = editing.and_then(|e| e.azure_org()).unwrap_or_default();
        fields.push(Field::text(msg2::ORG_LABEL.get(), "contoso", &org));
        intro.push(msg2::ORG_EXAMPLE.get().to_string());
    }
    if let Some(account) = caps.account {
        let (name, example) = match account {
            AccountField::Email => (msg2::ACCOUNT_EMAIL, msg2::ACCOUNT_EMAIL_EXAMPLE),
            AccountField::ApiKey => (msg2::ACCOUNT_KEY, msg2::ACCOUNT_KEY_EXAMPLE),
            AccountField::Username => (msg2::ACCOUNT_USERNAME, msg2::ACCOUNT_USERNAME_EXAMPLE),
        };
        layout.account = Some(fields.len());
        fields.push(Field::text(
            name.get(),
            "",
            editing.map(|e| e.account.as_str()).unwrap_or(""),
        ));
        intro.push(example.get().to_string());
    }
    if !caps.local_folder {
        layout.token = Some(fields.len());
        fields.push(Field::secret(
            msg::TOKEN_LABEL.get(),
            msg::TOKEN_PLACEHOLDER.get(),
        ));
        if editing.is_some() {
            intro.push(msg::TOKEN_KEPT.get().to_string());
        }
        if let Some(help) = kind.token_help() {
            intro.push(format!("{}{}", msg::SCOPES.get(), help.scopes.join(", ")));
        }
        layout.strict = Some(fields.len());
        fields.push(Field::check(tmsg::STRICT_LABEL.get(), false));
        layout.plain = Some(fields.len());
        fields.push(Field::check(tmsg::PLAIN_LABEL.get(), false));
    }
    let title = match editing {
        Some(e) => format!("{} - {}", msg::EDIT.get(), shared::profile_label(e)),
        None => format!("{} - {}", msg::ADD_PROFILE.get(), kind.label()),
    };
    (
        FormSpec {
            title,
            intro,
            fields,
            submit: msg::CONNECT.get().to_string(),
            cancel: screen::CANCEL.get().to_string(),
        },
        layout,
    )
}

/// What the form holds, read into the shared form of the model.
struct Typed {
    host: String,
    org: String,
    account: String,
    token: String,
}

fn typed(layout: Layout, values: &Values) -> Typed {
    let text = |at: Option<usize>| at.map(|i| values.text(i).to_string()).unwrap_or_default();
    Typed {
        host: text(layout.host),
        org: text(layout.org),
        account: text(layout.account),
        token: layout
            .token
            .map(|i| values.texts.get(i).cloned().unwrap_or_default())
            .unwrap_or_default(),
    }
}

/// Plans a Connect from the typed values, against the profiles in the file.
fn plan_of(
    kind: IntegrationKind,
    layout: Layout,
    values: &Values,
    editing: Option<&Integration>,
    stored_token: bool,
    existing: &[Integration],
) -> Result<(shared::ConnectPlan, TrustOptions), shared::ConnectRefusal> {
    let t = typed(layout, values);
    let form = shared::ConnectForm {
        kind,
        host: &t.host,
        org: &t.org,
        account: &t.account,
    };
    let url = form.url().unwrap_or_default();
    let local = kind.capabilities().local_folder;
    // An absolute folder must exist; a relative one is read against each repository.
    let folder_missing =
        local && std::path::Path::new(&url).is_absolute() && !std::path::Path::new(&url).is_dir();
    // A changed address is only accepted together with a token typed for it.
    let address_moved = editing.is_some_and(|e| {
        !local
            && gitpoulpi_hosting::trust::integration_origin(e).ok()
                != gitpoulpi_hosting::trust::normalize(&url)
    });
    let plan = shared::plan_connect(
        &shared::ConnectInput {
            form,
            token: &t.token,
            editing,
            stored_token,
            address_moved,
            folder_missing,
        },
        existing,
    )?;
    let trust = TrustOptions {
        trust_new_origin: plan.trust_new_origin,
        allow_plain_http: layout.plain.is_some_and(|i| values.check(i))
            && gitpoulpi_hosting::trust::origin::is_plain_http_remote(&plan.integration.url),
        strict: layout.strict.is_some_and(|i| values.check(i))
            && plan
                .integration
                .url
                .to_ascii_lowercase()
                .starts_with("https://"),
    };
    Ok((plan, trust))
}

impl SettingsView {
    /// The profile a key names, from the configuration.
    fn profile(&self, id: &str, cx: &Context<Self>) -> Option<Integration> {
        PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .find(|i| i.id == id)
            .cloned()
    }

    /// The profile the keyboard is on (a profile line or a Radar row of it).
    pub fn selected_profile(&self) -> Option<String> {
        let key = self.selected_key()?;
        rows::profile_of_key(&key).map(str::to_string)
    }

    /// Reads which profiles have a token stored, off the window's thread.
    pub(in crate::settings) fn probe_tokens(&mut self, cx: &mut Context<Self>) {
        let tokens = check::env(cx).tokens;
        let refs: Vec<String> = PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .map(|i| i.token_ref.clone())
            .collect();
        if refs.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    refs.into_iter()
                        .map(|r| {
                            let has = tokens.has(&r);
                            (r, has)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.extras.integrations.presence.extend(found);
                this.rebuild(cx);
            });
        })
        .detach();
    }

    /// Puts the keyboard on the profile `id` (its line, or its Radar block when `radar`).
    pub fn focus_profile(
        &mut self,
        id: &str,
        radar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extras.integrations.focus = Some(id.to_string());
        self.rebuild(cx);
        let key = if radar {
            format!("{}{id}:review_requests", rows::RADAR_KEY)
        } else {
            format!("{}{id}", rows::PROFILE_KEY)
        };
        self.select_key(&key, window, cx);
    }

    /// The commands of the page's keys and the palette.
    pub fn integration_op(&mut self, op: IntOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            IntOp::Add => self.pick_product(window, cx),
            IntOp::Edit | IntOp::OpenToken | IntOp::Remove => {
                let Some(id) = self.selected_profile().or_else(|| self.only_profile(cx)) else {
                    self.say(Notice::error(screen::NONE.get()), cx);
                    return;
                };
                self.integration_press(&id, rows_name(op), window, cx);
            }
        }
    }

    fn only_profile(&self, cx: &Context<Self>) -> Option<String> {
        let list = &PrefsStore::get(cx).common().integrations;
        (list.len() == 1).then(|| list[0].id.clone())
    }

    /// A button of a profile line or of an Add row (`key` names which).
    pub fn integration_press_key(
        &mut self,
        key: &str,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key.starts_with(ADD_KEY) && name == ADD {
            self.pick_product(window, cx);
            return true;
        }
        let Some(id) = key.strip_prefix(rows::PROFILE_KEY) else {
            return false;
        };
        self.integration_press(id, name, window, cx);
        true
    }

    fn integration_press(
        &mut self,
        id: &str,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.profile(id, cx) else {
            return;
        };
        self.extras.integrations.focus = Some(profile.id.clone());
        match name {
            EDIT => self.open_form(profile.kind, Some(profile), window, cx),
            CHECK => self.check_profile(profile, cx),
            DISCONNECT => self.disconnect(profile, cx),
            REMOVE => self.ask_remove_profile(profile, window, cx),
            "integration.open_token" => self.open_token_page(&profile, cx),
            _ => {}
        }
        self.rebuild(cx);
    }

    /// "+ Add profile": the product first, then its form.
    fn pick_product(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = rows::kinds()
            .into_iter()
            .map(|kind| {
                let me = me.clone();
                let mut row =
                    crate::commands::palette::pick(kind.label().to_string(), String::new(), |_| {});
                row.run = std::rc::Rc::new(move |window, cx| {
                    let _ = me.update(cx, |v, cx| v.open_form(kind, None, window, cx));
                });
                row
            })
            .collect();
        let provider: Provider = std::rc::Rc::new(move |query, _| {
            crate::commands::palette::filtered(rows.clone(), query)
        });
        let title = msg::ADD_PROFILE.get().to_string();
        picker::open(
            window,
            cx,
            crate::commands::palette::simple_texts(&title, screen::SEARCH_PLACEHOLDER.get()),
            provider,
        );
    }

    /// The connect form of `kind`; `editing` is the profile it edits.
    pub fn open_form(
        &mut self,
        kind: IntegrationKind,
        editing: Option<Integration>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (spec, layout) = form_spec(kind, editing.as_ref());
        let existing = PrefsStore::get(cx).common().integrations.clone();
        let stored = editing
            .as_ref()
            .is_some_and(|e| check::env(cx).tokens.has(&e.token_ref));
        let (validate_edit, submit_edit) = (editing.clone(), editing);
        let (validate_existing, submit_existing) = (existing.clone(), existing);
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            move |values| {
                plan_of(
                    kind,
                    layout,
                    values,
                    validate_edit.as_ref(),
                    stored,
                    &validate_existing,
                )
                .map(|_| ())
                .map_err(|why| why.text())
            },
            move |values, _window, cx| {
                let Ok((plan, trust)) = plan_of(
                    kind,
                    layout,
                    &values,
                    submit_edit.as_ref(),
                    stored,
                    &submit_existing,
                ) else {
                    return;
                };
                let _ = me.update(cx, |v, cx| {
                    v.start_check(plan.integration, plan.typed, trust, cx)
                });
            },
        );
    }

    /// Checks a profile with the token that is stored for it.
    fn check_profile(&mut self, profile: Integration, cx: &mut Context<Self>) {
        let trust = TrustOptions::default();
        self.start_check(profile, String::new(), trust, cx);
    }

    /// Runs the token check off the window's thread; a pass keeps the profile (and the typed token).
    fn start_check(
        &mut self,
        integration: Integration,
        typed: String,
        trust: TrustOptions,
        cx: &mut Context<Self>,
    ) {
        if self.extras.integrations_pending {
            return;
        }
        self.extras.integrations_pending = true;
        let host = integration.host().unwrap_or_else(|| integration.id.clone());
        self.say(Notice::info(msg::connecting_to(&host)), cx);
        let env = check::env(cx);
        let paths = PrefsStore::get(cx).paths().cloned();
        let job = integration.clone();
        let tokens = env.tokens.clone();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let gate = match paths {
                        Some(p) => TrustGate::load(&p),
                        None => TrustGate::ambient(),
                    };
                    check::run_check(&tokens, job, typed, env.transport, trust, &gate)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.checked(integration, answer, cx));
        })
        .detach();
    }

    /// The check's answer: a pass keeps the profile as connected and saves the list.
    fn checked(
        &mut self,
        integration: Integration,
        answer: Result<gitpoulpi_hosting::TokenCheck, String>,
        cx: &mut Context<Self>,
    ) {
        self.extras.integrations_pending = false;
        let check = match answer {
            Ok(check) => check,
            Err(why) => {
                self.say(Notice::error(why), cx);
                return;
            }
        };
        let id = integration.id.clone();
        let token_ref = integration.token_ref.clone();
        let local = integration.kind.capabilities().local_folder;
        let host = integration.host().unwrap_or_default();
        let url = integration.url.clone();
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        shared::apply_connected(
            &mut list,
            integration,
            ConnectedUser {
                login: check.user.login.clone(),
                name: check.user.name.clone(),
                id: check.user.id.clone(),
            },
        );
        if let Err(why) = self.write_integrations(&list, cx) {
            self.say(Notice::error(why), cx);
            return;
        }
        let facts = &mut self.extras.integrations;
        facts.presence.insert(token_ref.clone(), !local);
        if check.missing_scopes.is_empty() {
            facts.warnings.remove(&id);
        } else {
            facts
                .warnings
                .insert(id.clone(), check.missing_scopes.clone());
        }
        facts.focus = Some(id);
        let said = if local {
            local_issues::folder_added(&url)
        } else {
            let connected = msg::connected_to(host, &check.user.login);
            match check::env(cx).tokens.session_only_reason(&token_ref) {
                Some(why) => msg::connected_session_only(connected, why),
                None => connected,
            }
        };
        self.say(Notice::info(said), cx);
        self.rebuild(cx);
    }

    fn write_integrations(
        &mut self,
        list: &[Integration],
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        PrefsStore::write_config_file(cx, |path| set_list_in_file(path, "integrations", list))
            .map_err(msg::config_write_failed)
    }

    /// Drops the trust record and the caches filled from `integration`.
    fn forget_trust(&mut self, integration: &Integration, cx: &mut Context<Self>) {
        if let Some(paths) = PrefsStore::get(cx).paths().cloned() {
            gitpoulpi_hosting::trust::forget(&paths, integration);
        }
        self.extras.integrations.warnings.remove(&integration.id);
    }

    /// Forgets the token and marks the profile as not connected; the profile stays.
    fn disconnect(&mut self, profile: Integration, cx: &mut Context<Self>) {
        let tokens = check::env(cx).tokens;
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        let Some(at) = list.iter().position(|i| i.id == profile.id) else {
            return;
        };
        let Some(shared::TokenRequest::Delete { key }) = shared::disconnect_request(&list, at)
        else {
            return;
        };
        if let Err(err) = tokens.delete(&key) {
            self.say(Notice::error(msg::token_not_removed(err)), cx);
            return;
        }
        shared::apply_disconnected(&mut list, at);
        if let Err(why) = self.write_integrations(&list, cx) {
            self.say(Notice::error(why), cx);
            return;
        }
        self.forget_trust(&profile, cx);
        self.extras.integrations.presence.insert(key, false);
        self.say(Notice::info(msg::disconnected(&profile.id)), cx);
    }

    fn ask_remove_profile(
        &mut self,
        profile: Integration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = Spec {
            title: list_editor::REMOVE_TITLE.get().to_string(),
            lines: vec![
                msg::remove_profile_q(&profile.id),
                msg::REMOVE_NOTE.get().to_string(),
            ],
            choices: vec![
                Choice::new(msg::KEEP.get()),
                Choice::destructive(msg::REMOVE.get()),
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
                    let _ = me.update(cx, |v, cx| v.remove_profile(profile, cx));
                }
            },
            || {},
        );
    }

    fn remove_profile(&mut self, profile: Integration, cx: &mut Context<Self>) {
        let tokens = check::env(cx).tokens;
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        let Some(at) = list.iter().position(|i| i.id == profile.id) else {
            return;
        };
        let Some(shared::Removal { removed, token }) = shared::remove_profile(&mut list, at) else {
            return;
        };
        if let Err(why) = self.write_integrations(&list, cx) {
            self.say(Notice::error(why), cx);
            return;
        }
        // The token outlives the configuration entry unless it is removed here.
        if let shared::TokenRequest::Delete { key } = token {
            let _ = tokens.delete(&key);
            self.extras.integrations.presence.remove(&key);
        }
        self.forget_trust(&removed, cx);
        if self.extras.integrations.focus.as_deref() == Some(removed.id.as_str()) {
            self.extras.integrations.focus = None;
        }
        self.say(Notice::info(msg::removed(&removed.id)), cx);
        self.rebuild(cx);
    }

    /// Opens the page of the host that mints a token for the profile.
    fn open_token_page(&mut self, profile: &Integration, cx: &mut Context<Self>) {
        match profile.token_link_url(&profile.url) {
            Some(url) => {
                cx.open_url(&url);
                self.say(Notice::info(msg::opened_url(url)), cx);
            }
            None => {
                let why = match profile.kind.capabilities().account {
                    Some(AccountField::ApiKey) => msg2::ERR_ACCOUNT_KEY,
                    Some(AccountField::Username) => msg2::ERR_ACCOUNT_USERNAME,
                    _ => msg::ENTER_HOST_FIRST,
                };
                self.say(Notice::error(why.get()), cx);
            }
        }
    }

    /// An edit of a Radar row of a profile. `None`: not one.
    pub(in crate::settings) fn edit_integration(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let key = item.key.as_deref()?;
        let rest = key.strip_prefix(rows::RADAR_KEY)?;
        let (id, field) = rest.split_once(':')?;
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        let at = list.iter().position(|i| i.id == id)?;
        let before = list[at].radar_options();
        let mut radar = before.clone();
        match (field, edit) {
            ("review_requests", Edit::Toggle(on)) => radar.review_requests = *on,
            ("open_requests", Edit::Toggle(on)) => radar.open_requests = *on,
            ("include_drafts", Edit::Toggle(on)) => radar.include_drafts = *on,
            ("assigned_issues", Edit::Toggle(on)) => radar.assigned_issues = *on,
            ("namespaces_regex", Edit::Toggle(on)) => {
                if *on {
                    let names =
                        gitpoulpi_config::parse_namespace_text(&radar.namespaces.join("\n"), true);
                    if let Some(why) = gitpoulpi_hosting::account::first_regex_error(&names) {
                        return Some(Err(gitpoulpi_i18n::msg::radar_settings::regex_invalid(
                            &why,
                        )));
                    }
                }
                radar.namespaces_regex = *on
            }
            ("namespaces", Edit::Text(text)) => {
                let names = gitpoulpi_config::parse_namespace_text(text, radar.namespaces_regex);
                if radar.namespaces_regex {
                    if let Some(why) = gitpoulpi_hosting::account::first_regex_error(&names) {
                        return Some(Err(gitpoulpi_i18n::msg::radar_settings::regex_invalid(
                            &why,
                        )));
                    }
                }
                radar.namespaces = names;
            }
            ("review_mode", Edit::Index(i)) => {
                radar.review_mode = *RemoteReviewMode::ALL.get(*i)?;
            }
            _ => return None,
        }
        if radar == before {
            return Some(Ok(()));
        }
        list[at].radar = (radar != gitpoulpi_config::IntegrationRadar::default()).then_some(radar);
        let written = self.write_integrations(&list, cx);
        self.rebuild(cx);
        Some(written)
    }
}

fn rows_name(op: IntOp) -> &'static str {
    match op {
        IntOp::Edit => EDIT,
        IntOp::Remove => REMOVE,
        IntOp::OpenToken => "integration.open_token",
        IntOp::Add => ADD,
    }
}
