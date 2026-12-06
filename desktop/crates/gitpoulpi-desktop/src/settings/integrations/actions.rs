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
use super::form::{form_spec, plan_of};
use super::rows::{self, ADD, ADD_KEY, CHECK, DISCONNECT, EDIT, REMOVE};
use crate::commands::picker::{self, PickRow, Provider};
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog;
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

impl SettingsView {
    /// The products of the left-hand list, in the page's order.
    pub fn integration_kinds(&self) -> Vec<IntegrationKind> {
        rows::kinds()
    }

    /// The product selected in the left-hand list.
    pub fn integration_kind(&self) -> IntegrationKind {
        rows::selected_kind(&self.extras.integrations)
    }

    /// Selects product `kind`: its profiles and its Add or Connect button are what the right shows.
    pub fn select_kind(&mut self, kind: IntegrationKind, cx: &mut Context<Self>) {
        // Another product: an open connect form belonged to the one before.
        if self.extras.integrations.kind != Some(kind) {
            self.int_form = None;
        }
        self.extras.integrations.kind = Some(kind);
        let first = PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .find(|i| i.kind == kind && i.user.is_some())
            .or_else(|| {
                PrefsStore::get(cx)
                    .common()
                    .integrations
                    .iter()
                    .find(|i| i.kind == kind)
            })
            .map(|i| i.id.clone());
        self.extras.integrations.focus = first;
        self.rebuild(cx);
    }

    /// Whether the keyboard is on the strip of profile chips.
    pub(in crate::settings) fn on_strip(&self) -> bool {
        self.selected_key().is_some_and(|k| k.starts_with(ADD_KEY))
            && match self.selected() {
                Some(crate::settings::Vis::Item(p, i)) => self
                    .item(p, i)
                    .is_some_and(|it| it.row.label == msg::ADD_PROFILE.get()),
                _ => false,
            }
    }

    /// Left and Right on the strip: the next or previous chip. `false` at an end.
    pub(in crate::settings) fn step_profile(
        &mut self,
        delta: isize,
        cx: &mut Context<Self>,
    ) -> bool {
        let kind = self.integration_kind();
        let list = PrefsStore::get(cx).common().integrations.clone();
        let ids: Vec<String> = list
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| i.id.clone())
            .collect();
        let at = rows::focus_in(&list, &self.extras.integrations, kind)
            .and_then(|f| ids.iter().position(|id| *id == f.id))
            .unwrap_or(0) as isize;
        let to = at + delta;
        if to < 0 || to >= ids.len() as isize || ids.is_empty() {
            return false;
        }
        self.select_profile(&ids[to as usize].clone(), cx);
        true
    }

    /// A click on the chip of profile `id`: the right-hand view shows it.
    pub fn select_profile(&mut self, id: &str, cx: &mut Context<Self>) {
        self.extras.integrations.focus = Some(id.to_string());
        self.rebuild(cx);
    }

    /// Up and Down on the products' list.
    pub(in crate::settings) fn step_kind(&mut self, delta: isize, cx: &mut Context<Self>) {
        let kinds = rows::kinds();
        let at = kinds
            .iter()
            .position(|k| *k == self.integration_kind())
            .unwrap_or(0) as isize;
        let to = (at + delta).clamp(0, kinds.len() as isize - 1) as usize;
        if to as isize != at {
            self.select_kind(kinds[to], cx);
        }
    }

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
        self.probe_fingerprints(cx);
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
        self.extras.integrations.kind = rows::kind_of_profile(PrefsStore::get(cx).common(), id);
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
            IntOp::Add => {
                let kind = rows::selected_kind(&self.extras.integrations);
                self.open_form(kind, None, window, cx)
            }
            IntOp::Edit | IntOp::OpenToken | IntOp::Remove => {
                let Some(id) = self.selected_profile().or_else(|| self.only_profile(cx)) else {
                    // No profile: the terminal UI's `o` opens the token page of the product on show (its
                    // empty connect form), `e` and `d` do nothing.
                    if op == IntOp::OpenToken {
                        self.open_kind_token_page(cx);
                    }
                    return;
                };
                self.integration_press(&id, rows_name(op), window, cx);
            }
        }
    }

    /// The profile of the account card on show (the terminal UI's selected chip of the product).
    fn only_profile(&self, cx: &Context<Self>) -> Option<String> {
        let facts = &self.extras.integrations;
        rows::focus_profile(
            PrefsStore::get(cx).common(),
            facts,
            rows::selected_kind(facts),
        )
        .map(|p| p.id.clone())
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
            match rows::kind_of_add_key(key) {
                Some(kind) => self.open_form(kind, None, window, cx),
                None => self.pick_product(window, cx),
            }
            return true;
        }
        if let Some(id) = rows::ssh_profile_of_key(key) {
            self.ssh_press(id, name, window, cx);
            return true;
        }
        if let Some(id) = key.strip_prefix(rows::MARKUP_KEY) {
            self.toggle_markup(id, cx);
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

    /// Swaps the Redmine profile `id` between Textile and Markdown, saved at once like the rest of the page.
    fn toggle_markup(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        let Some(at) = list.iter().position(|i| i.id == id) else {
            return;
        };
        list[at].markup = list[at].markup.toggled();
        if let Err(why) = self.write_integrations(&list, cx) {
            self.say(Notice::error(why), cx);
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
        let (mut spec, layout, notes) = form_spec(kind, editing.as_ref());
        // Drawn in the detail pane under the product's header, as the terminal UI's form: no title of
        // its own.
        spec.title = String::new();
        let existing = PrefsStore::get(cx).common().integrations.clone();
        let stored = editing
            .as_ref()
            .is_some_and(|e| check::env(cx).tokens.has(&e.token_ref));
        let (validate_edit, submit_edit) = (editing.clone(), editing);
        let (validate_existing, submit_existing) = (existing.clone(), existing);
        let me = cx.entity().downgrade();
        let closer = me.clone();
        let form = form_dialog::inline(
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
            move |window, cx| {
                let _ = closer.update(cx, |v, cx| {
                    v.int_form = None;
                    v.focus.focus(window, cx);
                    cx.notify();
                });
            },
        );
        // The terminal UI's lines under the trust switches, each switch offered only while the address
        // calls for it (strict pinning for https://, "Allow plain http" for http:// to another machine).
        let (strict, plain) = layout.trust_boxes();
        let show = move |f: &mut form_dialog::FormView, cx: &mut Context<form_dialog::FormView>| {
            let (strict_on, plain_on) = super::form::trust_offered(kind, layout, &f.values(cx));
            if let Some(ix) = strict {
                f.set_hidden(ix, !strict_on, cx);
            }
            if let Some(ix) = plain {
                f.set_hidden(ix, !plain_on, cx);
            }
        };
        let weak = form.downgrade();
        form.update(cx, |f, cx| {
            for (ix, note) in notes {
                f.set_note(ix, Some(note), cx);
            }
            if let Some(ix) = strict {
                f.set_note(ix, Some(tmsg::STRICT_HELP.get().to_string()), cx);
            }
            if let Some(ix) = plain {
                f.set_warning(ix, Some(tmsg::PLAIN_WARNING.get().to_string()), cx);
            }
            show(f, cx);
            // The terminal UI's connect form: bold labels above the fields, the scopes line in the warning
            // colour under the switches with the "Generate a token" button under it, then Connect (greyed
            // until the form can connect) and Cancel at the left.
            f.set_labels_bold(cx);
            f.set_buttons_left(cx);
            f.set_submit_first(cx);
            f.set_live_check_quiet(cx);
            if let Some(scopes) = super::form::scopes_line(kind) {
                f.set_preview(std::rc::Rc::new(move |_| Some((scopes.clone(), true))), cx);
            }
            if !kind.capabilities().local_folder {
                f.set_link_button(
                    std::rc::Rc::new(move |values| {
                        let (label, url) = super::form::token_link(kind, layout, values);
                        (label, url.is_some())
                    }),
                    std::rc::Rc::new(move |values, _window, cx| {
                        if let (_, Some(url)) = super::form::token_link(kind, layout, values) {
                            cx.open_url(&url);
                        }
                    }),
                    cx,
                );
            }
            f.set_on_edit(std::rc::Rc::new(move |_, _window, cx| {
                if let Some(form) = weak.upgrade() {
                    form.update(cx, |f, cx| show(f, cx));
                }
            }));
        });
        self.int_form = Some(form);
        cx.notify();
    }

    /// The connect form drawn in the detail pane, if open.
    pub fn integration_form(&self) -> Option<&gpui_kit::Entity<form_dialog::FormView>> {
        self.int_form.as_ref()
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
                    check::run_check(&*tokens, job, typed, env.transport, trust, &gate)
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

    pub(super) fn write_integrations(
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
            highlight_first: true,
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
    /// `o` with no profile: the token page of the product on show, from an empty connect form (the
    /// terminal UI's `open_token_page`), or why it has nothing to open yet.
    fn open_kind_token_page(&mut self, cx: &mut Context<Self>) {
        let form = shared::ConnectForm {
            kind: rows::selected_kind(&self.extras.integrations),
            host: "",
            org: "",
            account: "",
        };
        match form.token_url() {
            Some(url) => {
                cx.open_url(&url);
                self.say(Notice::info(msg::opened_url(url)), cx);
            }
            None => self.say(Notice::error(form.token_link_missing().get()), cx),
        }
    }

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

    /// The git over HTTPS row of profile `id`: saved at once. Turning it on is refused (the reason under the
    /// row) for an address that is not `https://` and for a host another profile already has it on, as the
    /// terminal UI's row does.
    fn set_git_https(&mut self, id: &str, on: bool, cx: &mut Context<Self>) -> Result<(), String> {
        use gitpoulpi_config::GitHttpsRefusal;
        use gitpoulpi_i18n::msg::git_https_settings as gmsg;
        self.extras.integrations.git_https_error = None;
        let mut list = PrefsStore::get(cx).common().integrations.clone();
        let Some(at) = list.iter().position(|i| i.id == id) else {
            return Ok(());
        };
        if on && !list[at].git_https {
            if let Err(why) = gitpoulpi_config::git_https_check(&list, at) {
                let text = match why {
                    GitHttpsRefusal::HostTaken(other) => gmsg::refused_taken(other),
                    _ => gmsg::REFUSED_ADDRESS.get().to_string(),
                };
                self.extras.integrations.git_https_error = Some((id.to_string(), text));
                self.rebuild(cx);
                return Ok(());
            }
        }
        if list[at].git_https == on {
            self.rebuild(cx);
            return Ok(());
        }
        list[at].git_https = on;
        let written = self.write_integrations(&list, cx);
        self.rebuild(cx);
        written
    }

    /// An edit of a Radar row of a profile. `None`: not one.
    pub(in crate::settings) fn edit_integration(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let key = item.key.as_deref()?;
        // The typed pieces of the SSH key block live in the page's facts, not in a file.
        if let Some(id) = key.strip_prefix(rows::SSH_TITLE_KEY) {
            let Edit::Text(text) = edit else { return None };
            self.extras
                .integrations
                .ssh_title
                .insert(id.to_string(), text.trim().to_string());
            self.rebuild(cx);
            return Some(Ok(()));
        }
        if let Some(id) = key.strip_prefix(rows::SSH_PATH_KEY) {
            let Edit::Text(text) = edit else { return None };
            self.extras
                .integrations
                .ssh_path
                .insert(id.to_string(), text.trim().to_string());
            self.rebuild(cx);
            return Some(Ok(()));
        }
        if let Some(id) = key.strip_prefix(rows::SSH_UPLOAD_KEY) {
            let Edit::Toggle(on) = edit else { return None };
            self.extras
                .integrations
                .ssh_upload
                .insert(id.to_string(), *on);
            self.rebuild(cx);
            return Some(Ok(()));
        }
        if let Some(id) = key.strip_prefix(rows::GIT_HTTPS_KEY) {
            let Edit::Toggle(on) = edit else { return None };
            return Some(self.set_git_https(id, *on, cx));
        }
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
