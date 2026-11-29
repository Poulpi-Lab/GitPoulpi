//! The rows of the SSH & credentials page, built from the page's draft, the
//! daemon's view of the repository and a few facts the frontend gathers
//! (accounts offered, keys found, whether the key file is exposed, the state
//! of a running test).

use super::{split_command, Draft, HttpsKind, SshKind};
use crate::remote_rules::split_remote_url;
use crate::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::Integration;
use gitpoulpi_core::domain::{RemoteIdentity, RepoAuthView};
use gitpoulpi_i18n::msg::repo_auth as t;

/// The rows of this page that are not plain config keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaTarget {
    HttpsSource,
    Username,
    IgnoreHelpers,
    Account,
    Helper,
    Command,
    Hosts,
    Cache,
    /// "Use for the hosting API" of a token command.
    UseForHosting,
    /// The repository's assignment block (Allowed / Blocked), saved at once.
    Assignment,
    /// The repository's "Post as" name, saved at once.
    PostAs,
    SshSource,
    Key,
    SshAccount,
    KnownHosts,
    Strict,
}

/// A button of this page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaButton {
    Test,
    Save,
    Revert,
    /// Asks first, then [`RaButton::Clear`].
    UseDefaults,
    /// What the "Use defaults" question runs.
    Clear,
    ImportHelper,
    /// Moves the repository's own `core.sshCommand` key pin into the profile.
    MovePin,
    /// Makes the key file readable by this account only.
    RestrictKey,
}

/// The state of the connection test, for the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestState {
    /// No test is running.
    Idle,
    /// A test is running but still quick: no status line yet.
    Quiet,
    /// A test is running and shows its spinner line (already worded).
    Spinner(String),
}

/// What the rows read besides the draft.
pub struct RowsCtx<'a> {
    pub draft: &'a Draft,
    /// Whether the unsaved draft differs from the loaded one.
    pub dirty: bool,
    pub view: &'a RepoAuthView,
    /// The account choice needs the hosting feature.
    pub accounts_offered: bool,
    /// The accounts to pick from ([`accounts`]).
    pub accounts: &'a [(String, String)],
    /// The scopes the draft's account lacks and exceeds, when known.
    pub scope_notes: Option<(Vec<String>, Vec<String>)>,
    /// The credential helpers the repository's own git config sets, as
    /// (value, origin).
    pub repo_helpers: Vec<(String, String)>,
    /// Private keys found in the home folder's `.ssh`.
    pub keys: &'a [String],
    /// Other accounts can read the key file named by the draft.
    pub key_exposed: bool,
    pub assignment_blocked: bool,
    pub post_as: &'a str,
    /// The page's view arrived.
    pub loaded: bool,
    /// A save, a clear or a test is in flight.
    pub busy: bool,
    /// A save is in flight or the pin removal is.
    pub pin_move_busy: bool,
    pub test: TestState,
    /// The last thing the page said.
    pub status: Option<&'a str>,
}

/// The HTTPS sources on offer.
pub fn https_kinds(accounts_offered: bool) -> Vec<HttpsKind> {
    let mut kinds = vec![HttpsKind::System];
    if accounts_offered {
        kinds.push(HttpsKind::Account);
    }
    kinds.push(HttpsKind::Helper);
    kinds.push(HttpsKind::TokenCommand);
    kinds
}

/// The SSH sources on offer.
pub fn ssh_kinds(accounts_offered: bool) -> Vec<SshKind> {
    let mut kinds = vec![SshKind::System, SshKind::KeyFile];
    if accounts_offered {
        kinds.push(SshKind::AccountKey);
    }
    kinds
}

/// `host` of a remote URL, for ordering accounts.
fn host_of(url: &str) -> Option<String> {
    split_remote_url(url).map(|(_, host, _)| host.to_ascii_lowercase())
}

/// The accounts to pick from as (id, label): those whose host is one of this
/// repository's remotes first.
pub fn accounts(remotes: &[RemoteIdentity], integrations: &[Integration]) -> Vec<(String, String)> {
    let hosts: Vec<String> = remotes.iter().filter_map(|r| host_of(&r.url)).collect();
    let mut accounts: Vec<(bool, String, String)> = integrations
        .iter()
        .filter_map(|i| {
            let host = i.host()?;
            let matches = hosts.iter().any(|h| {
                let bare = host.split(':').next().unwrap_or(&host).to_ascii_lowercase();
                *h == bare
            });
            Some((matches, i.id.clone(), t::account_option(&i.id, &host)))
        })
        .collect();
    accounts.sort_by_key(|(matches, ..)| !*matches);
    accounts
        .into_iter()
        .map(|(_, id, label)| (id, label))
        .collect()
}

/// The account's scope line: what its token lacks and exceeds.
pub fn scope_line(notes: Option<(Vec<String>, Vec<String>)>) -> String {
    match notes {
        None => t::SCOPE_UNKNOWN.get().to_string(),
        Some((missing, excess)) => {
            let mut parts = Vec::new();
            if !missing.is_empty() {
                parts.push(t::scope_missing(missing.join(", ")));
            }
            if !excess.is_empty() {
                parts.push(t::scope_excess(excess.join(", ")));
            }
            if parts.is_empty() {
                t::SCOPE_OK.get().to_string()
            } else {
                parts.join("; ")
            }
        }
    }
}

/// The SSH program in force: the `core.sshCommand` that wins for this draft.
pub fn ssh_program(view: &RepoAuthView, draft: &Draft) -> String {
    let want_global = draft.ssh != SshKind::System;
    view.overrides
        .iter()
        .filter(|o| o.key.eq_ignore_ascii_case("core.sshCommand"))
        .find(|o| !want_global || matches!(o.scope.as_str(), "global" | "system"))
        .map_or_else(
            || t::SSH_PROGRAM_DEFAULT.get().to_string(),
            |o| o.value.clone(),
        )
}

/// The `core.sshCommand` this repository sets for itself, from the view's
/// overrides (local or worktree scope).
pub fn pin(view: &RepoAuthView) -> Option<String> {
    view.overrides
        .iter()
        .find(|o| {
            o.key.eq_ignore_ascii_case("core.sshCommand")
                && matches!(o.scope.as_str(), "local" | "worktree")
        })
        .map(|o| o.value.clone())
}

fn info(label: &str, text: String) -> Row {
    Row::plain(label, Control::Info(text), Target::None)
}

fn account_choice(
    accounts: &[(String, String)],
    selected: &str,
    target: RaTarget,
    label: &str,
) -> Row {
    let mut options = vec![t::ACCOUNT_NONE.get().to_string()];
    options.extend(accounts.iter().map(|(_, l)| l.clone()));
    let index = accounts
        .iter()
        .position(|(id, _)| id == selected)
        .map_or(0, |i| i + 1);
    Row::plain(
        label,
        Control::Choice { options, index },
        Target::RepoAuth(target),
    )
}

/// The rows of the pin: its command, read-only, and the button that moves it
/// into the profile (or why it cannot be moved).
pub fn pin_rows(view: &RepoAuthView, move_busy: bool) -> Vec<Row> {
    let Some(pin) = pin(view) else {
        return Vec::new();
    };
    let mut rows = vec![info(t::PIN_LABEL.get(), pin.clone()).with_help(t::PIN_HELP.get())];
    if gitpoulpi_core::repo_config::key_of_ssh_command(&pin).is_some() {
        let mut button = Btn::new(t::PIN_MOVE.get(), Action::RepoAuth(RaButton::MovePin));
        button.enabled = !move_busy;
        rows.push(Row::buttons("", vec![button]));
    } else {
        rows.push(info(t::PIN_OTHER.get(), String::new()));
    }
    rows
}

/// The page's rows, top to bottom.
pub fn rows(cx: &RowsCtx) -> Vec<Row> {
    let d = cx.draft;
    let target = Target::RepoAuth;
    let mut f = vec![info(t::INTRO.get(), String::new())];

    // -- HTTPS ----------------------------------------------------------------
    f.push(Row::heading(t::HEADING_HTTPS.get()));
    let kinds = https_kinds(cx.accounts_offered);
    let labels: Vec<String> = kinds
        .iter()
        .map(|k| {
            match k {
                HttpsKind::System => t::HTTPS_SYSTEM,
                HttpsKind::Account => t::HTTPS_ACCOUNT,
                HttpsKind::Helper => t::HTTPS_HELPER,
                HttpsKind::TokenCommand => t::HTTPS_TOKEN_COMMAND,
            }
            .get()
            .to_string()
        })
        .collect();
    f.push(Row::plain(
        t::HTTPS_SOURCE.get(),
        Control::Choice {
            options: labels,
            index: kinds.iter().position(|k| *k == d.https).unwrap_or(0),
        },
        target(RaTarget::HttpsSource),
    ));
    let username = |label: &str| {
        Row::plain(
            label,
            Control::Text(d.username.clone()),
            target(RaTarget::Username),
        )
        .with_help(t::USERNAME_HELP.get())
    };
    match d.https {
        HttpsKind::System => {
            f.push(username(t::USERNAME.get()));
            f.push(
                Row::plain(
                    t::IGNORE_HELPERS.get(),
                    Control::Toggle(d.ignore_repo_helpers),
                    target(RaTarget::IgnoreHelpers),
                )
                .with_help(t::IGNORE_HELPERS_HELP.get()),
            );
            if cx.repo_helpers.is_empty() {
                f.push(info(t::NO_REPO_HELPERS.get(), String::new()));
            }
            for (value, origin) in &cx.repo_helpers {
                f.push(info(
                    t::REPO_HELPER_LABEL.get(),
                    t::repo_helper_line(value, origin),
                ));
            }
        }
        HttpsKind::Account => {
            f.push(account_choice(
                cx.accounts,
                &d.account,
                RaTarget::Account,
                t::ACCOUNT.get(),
            ));
            f.push(username(t::USERNAME.get()));
            f.push(info(
                t::SCOPE_LABEL.get(),
                scope_line(cx.scope_notes.clone()),
            ));
        }
        HttpsKind::Helper => {
            f.push(
                Row::plain(
                    t::HELPER_LABEL.get(),
                    Control::Text(d.helper.clone()),
                    target(RaTarget::Helper),
                )
                .with_help(t::HELPER_HELP.get())
                .with_danger(t::COMMAND_WARNING.get()),
            );
            f.push(Row::buttons(
                "",
                vec![Btn::new(
                    t::IMPORT_HELPER.get(),
                    Action::RepoAuth(RaButton::ImportHelper),
                )],
            ));
            f.push(username(t::USERNAME.get()));
            f.push(
                Row::plain(
                    t::HOSTS_LABEL.get(),
                    Control::Text(d.hosts.clone()),
                    target(RaTarget::Hosts),
                )
                .with_help(t::HOSTS_HELP.get()),
            );
        }
        HttpsKind::TokenCommand => {
            f.push(
                Row::plain(
                    t::COMMAND_LABEL.get(),
                    Control::Text(d.command.clone()),
                    target(RaTarget::Command),
                )
                .with_help(t::COMMAND_HELP.get())
                .with_danger(t::COMMAND_WARNING.get()),
            );
            let preview = match split_command(&d.command) {
                Ok(argv) if !argv.is_empty() => argv
                    .iter()
                    .map(|a| format!("[{a}]"))
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => String::new(),
            };
            f.push(info(t::ARGV_LABEL.get(), preview));
            f.push(
                Row::plain(
                    t::HOSTS_LABEL.get(),
                    Control::Text(d.hosts.clone()),
                    target(RaTarget::Hosts),
                )
                .with_help(t::HOSTS_HELP.get()),
            );
            f.push(
                Row::plain(
                    t::CACHE_LABEL.get(),
                    Control::Text(d.cache.clone()),
                    target(RaTarget::Cache),
                )
                .with_help(t::CACHE_HELP.get()),
            );
            f.push(
                Row::plain(
                    t::USE_FOR_HOSTING.get(),
                    Control::Toggle(d.use_for_hosting),
                    target(RaTarget::UseForHosting),
                )
                .with_help(t::USE_FOR_HOSTING_HELP.get()),
            );
            f.push(username(t::USERNAME.get()));
        }
    }

    // -- SSH ------------------------------------------------------------------
    f.push(Row::heading(t::HEADING_SSH.get()));
    let kinds = ssh_kinds(cx.accounts_offered);
    let labels: Vec<String> = kinds
        .iter()
        .map(|k| {
            match k {
                SshKind::System => t::SSH_SYSTEM,
                SshKind::KeyFile => t::SSH_KEY_FILE,
                SshKind::AccountKey => t::SSH_ACCOUNT_KEY,
            }
            .get()
            .to_string()
        })
        .collect();
    f.push(Row::plain(
        t::SSH_SOURCE.get(),
        Control::Choice {
            options: labels,
            index: kinds.iter().position(|k| *k == d.ssh).unwrap_or(0),
        },
        target(RaTarget::SshSource),
    ));
    match d.ssh {
        SshKind::System => {}
        SshKind::KeyFile => {
            let options: Vec<(String, String)> =
                cx.keys.iter().map(|k| (k.clone(), k.clone())).collect();
            let mut key_row = Row::plain(
                t::KEY_PATH.get(),
                Control::Combo {
                    options,
                    value: d.key.clone(),
                    custom: true,
                },
                target(RaTarget::Key),
            )
            .with_help(t::KEY_HELP.get());
            if cx.key_exposed {
                key_row = key_row.with_danger(t::ACL_WARNING.get());
            }
            f.push(key_row);
            if cx.key_exposed {
                f.push(Row::buttons(
                    "",
                    vec![Btn::new(
                        t::ACL_BUTTON.get(),
                        Action::RepoAuth(RaButton::RestrictKey),
                    )],
                ));
            }
        }
        SshKind::AccountKey => {
            f.push(account_choice(
                cx.accounts,
                &d.ssh_account,
                RaTarget::SshAccount,
                t::ACCOUNT.get(),
            ));
        }
    }
    if d.ssh != SshKind::System {
        f.push(
            Row::plain(
                t::KNOWN_HOSTS.get(),
                Control::Text(d.known_hosts.clone()),
                target(RaTarget::KnownHosts),
            )
            .with_help(t::KNOWN_HOSTS_HELP.get()),
        );
        f.push(
            Row::plain(
                t::STRICT_HOST.get(),
                Control::Toggle(d.strict),
                target(RaTarget::Strict),
            )
            .with_help(t::STRICT_HOST_HELP.get()),
        );
    }
    f.push(info(t::SSH_PROGRAM_LABEL.get(), ssh_program(cx.view, d)));

    f.extend(pin_rows(cx.view, cx.pin_move_busy));

    // -- Hosting ----------------------------------------------------------------
    f.push(Row::heading(t::HEADING_HOSTING.get()));
    f.push(
        Row::plain(
            t::ASSIGNMENT_LABEL.get(),
            Control::Choice {
                options: vec![
                    t::ASSIGNMENT_ALLOWED.get().to_string(),
                    t::ASSIGNMENT_BLOCKED.get().to_string(),
                ],
                index: usize::from(cx.assignment_blocked),
            },
            target(RaTarget::Assignment),
        )
        .with_help(t::ASSIGNMENT_HELP.get()),
    );
    f.push(
        Row::plain(
            t::POST_AS_LABEL.get(),
            Control::Text(cx.post_as.to_string()),
            target(RaTarget::PostAs),
        )
        .with_help(t::POST_AS_HELP.get()),
    );

    // -- Remotes ----------------------------------------------------------------
    f.push(Row::heading(t::HEADING_REMOTES.get()));
    if cx.view.remotes.is_empty() {
        f.push(info(t::NO_REMOTES.get(), String::new()));
    }
    for r in &cx.view.remotes {
        f.push(info(
            &r.remote,
            t::remote_value(
                format!("{:?}", r.transport).to_ascii_lowercase(),
                &r.identity,
            ),
        ));
    }
    for o in &cx.view.overrides {
        let line = if o.overridden {
            t::override_overridden(&o.key, &o.value, &o.origin)
        } else {
            t::override_competes(&o.key, &o.value, &o.origin)
        };
        f.push(info(&line, String::new()));
    }
    for w in &cx.view.warnings {
        f.push(info(w, String::new()));
    }
    if let Some(why) = &cx.view.unavailable {
        f.push(info(t::UNAVAILABLE_LABEL.get(), why.clone()));
    }

    // -- Buttons and the status line -----------------------------------------------
    let mut test = Btn::new(t::BUTTON_TEST.get(), Action::RepoAuth(RaButton::Test));
    test.enabled = !cx.busy;
    let mut save = Btn::new(t::BUTTON_SAVE.get(), Action::RepoAuth(RaButton::Save));
    save.enabled = cx.dirty && !cx.busy;
    let mut revert = Btn::new(t::BUTTON_REVERT.get(), Action::RepoAuth(RaButton::Revert));
    revert.enabled = cx.dirty;
    let defaults = Btn::new(
        t::BUTTON_DEFAULTS.get(),
        Action::RepoAuth(RaButton::UseDefaults),
    );
    f.push(Row::buttons("", vec![test, save, revert, defaults]));
    let status = match &cx.test {
        TestState::Spinner(text) => Some(text.clone()),
        TestState::Quiet => None,
        TestState::Idle if !cx.loaded => Some(t::LOADING.get().to_string()),
        TestState::Idle => cx
            .status
            .map(str::to_string)
            .or_else(|| cx.dirty.then(|| t::DIRTY_NOTE.get().to_string())),
    };
    if let Some(text) = status {
        f.push(info(&text, String::new()));
    }
    f
}
