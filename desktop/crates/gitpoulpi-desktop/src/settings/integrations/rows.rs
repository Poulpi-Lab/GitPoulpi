//! The rows of the Integrations page below its generic rows: one line per profile with its buttons, the
//! Add button of each group, and the Radar block of the profile in focus. A token is never in a row: a
//! profile only says whether one is stored.

use std::collections::HashMap;

use gitpoulpi_app::settings::integrations as shared;
use gitpoulpi_app::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::{
    ApiFamily, Config, Integration, IntegrationCategory, IntegrationKind, RemoteReviewMode, SshMode,
};
use gitpoulpi_i18n::msg::{integrations as msg, radar_settings as radar};

use crate::settings::model::Item;

/// The button names (`Action::Host`), the profile line's keys end in the profile's id.
pub const EDIT: &str = "integration.edit";
pub const CHECK: &str = "integration.check";
pub const DISCONNECT: &str = "integration.disconnect";
pub const REMOVE: &str = "integration.remove";
pub const ADD: &str = "integration.add";

/// The key prefix of a profile's line, then its id.
pub const PROFILE_KEY: &str = "@integration:";
/// The key of an Add button, then the group (`hosting` or `trackers`).
pub const ADD_KEY: &str = "@integration-add:";
/// The key of the SSH key line of a profile, then its id.
pub const SSH_KEY: &str = "@ssh:";
/// The key prefix of a Radar row, then the profile's id and the field.
pub const RADAR_KEY: &str = "@radar:";
/// The key prefix of a block's heading (drawn as the terminal draws it: accent, bold, no rule).
pub const HEAD_KEY: &str = "@int-head:";
/// The key of the "use this account for git over HTTPS" row, then the profile's id.
pub const GIT_HTTPS_KEY: &str = "@git-https:";
/// The key of a Redmine profile's "Text format of the server" row, then the profile's id.
pub const MARKUP_KEY: &str = "@redmine-markup:";
/// The name of that row's press (`Action::Host`): Textile and Markdown swap.
pub const MARKUP: &str = "integration.redmine_markup";
/// The keys of the SSH block's pieces of a profile without a key, then the profile's id.
pub const SSH_JOB_KEY: &str = "@ssh-job:";
pub const SSH_TITLE_KEY: &str = "@ssh-title:";
pub const SSH_PATH_KEY: &str = "@ssh-path:";
pub const SSH_UPLOAD_KEY: &str = "@ssh-upload:";
pub const SSH_GO_KEY: &str = "@ssh-go:";
pub const SSH_USE_KEY: &str = "@ssh-use:";

/// What the page knows besides the configuration.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// Whether a token is stored under a `token_ref` (`None` while it is being read).
    pub presence: HashMap<String, bool>,
    /// The scopes a token lacks, by profile id.
    pub warnings: HashMap<String, Vec<String>>,
    /// The profile whose Radar and SSH key blocks are shown.
    pub focus: Option<String>,
    /// `SHA256:...` of each profile's public key file, read off the window's thread.
    pub fingerprints: HashMap<String, String>,
    /// The key job running: the profile and what it says it does.
    pub ssh_job: Option<(String, String)>,
    /// The product selected in the left-hand list (`None`: the first).
    pub kind: Option<IntegrationKind>,
    /// The product of each profile, by id (the view hides the lines of the other products).
    pub profile_kinds: HashMap<String, IntegrationKind>,
    /// The radio of the SSH key block of a profile without a key (default: the default key).
    pub ssh_mode: HashMap<String, SshMode>,
    /// The typed title of the key to generate, by profile id.
    pub ssh_title: HashMap<String, String>,
    /// The typed path of the private key to use, by profile id.
    pub ssh_path: HashMap<String, String>,
    /// Whether the generated public key is added to the host (default: yes), by profile id.
    pub ssh_upload: HashMap<String, bool>,
    /// Why the git over HTTPS row refused to turn on, under that profile's row (the profile id, the reason).
    pub git_https_error: Option<(String, String)>,
}

/// The kinds this build offers, in the page's order.
pub fn kinds() -> Vec<IntegrationKind> {
    let built: Vec<IntegrationKind> = IntegrationKind::IMPLEMENTED
        .iter()
        .copied()
        .filter(|k| gitpoulpi_app::features::family_built(k.family()))
        .collect();
    shared::page_kinds(&built)
}

/// Whether the host answers account-wide lists (the Radar block).
pub fn has_lists(kind: IntegrationKind) -> bool {
    kind.category() == IntegrationCategory::Hosting && kind != IntegrationKind::Bitbucket
}

fn has_issues(kind: IntegrationKind) -> bool {
    !matches!(kind.family(), ApiFamily::Bitbucket | ApiFamily::Gerrit)
}

/// The profile line's description: the product, the address, whether it is connected, the token.
fn describe(i: &Integration, facts: &Facts) -> String {
    let mut parts = vec![i.kind.label().to_string()];
    if let Some(host) = i.host() {
        parts.push(host);
    }
    if i.user.is_some() {
        parts.push(msg::CONNECTED.get().to_string());
    }
    if !i.kind.capabilities().local_folder {
        let token = match facts.presence.get(&i.token_ref) {
            Some(true) => msg::TOKEN_STORED.get(),
            Some(false) => msg::TOKEN_MISSING.get(),
            None => msg::TOKEN_CHECKING.get(),
        };
        parts.push(format!("{}: {token}", msg::KV_TOKEN.get()));
    }
    parts.join(" | ")
}

fn profile_item(i: &Integration, facts: &Facts) -> Item {
    let mut buttons = vec![Btn::new(msg::EDIT.get(), Action::Host(EDIT))];
    // A connected profile shows Edit, Disconnect and Remove, as the terminal UI's card; Check stays for a
    // profile not connected yet.
    if !i.kind.capabilities().local_folder && i.user.is_none() {
        buttons.push(Btn::new(
            gitpoulpi_i18n::msg::desktop::INTEGRATION_CHECK.get(),
            Action::Host(CHECK),
        ));
    }
    if i.user.is_some() && !i.kind.capabilities().local_folder {
        buttons.push(Btn::new(msg::DISCONNECT.get(), Action::Host(DISCONNECT)));
    }
    buttons.push(Btn::new(msg::REMOVE.get(), Action::Host(REMOVE)));
    let mut row = Row::buttons(&shared::profile_label(i), buttons).with_help(&describe(i, facts));
    if let Some(missing) = facts.warnings.get(&i.id).filter(|m| !m.is_empty()) {
        row = row.with_warning(&msg::token_lacks(missing.join(", ")));
    }
    // The profile line is one stop for the keyboard; its keys act on the profile.
    Item {
        row,
        key: Some(format!("{PROFILE_KEY}{}", i.id)),
    }
}

/// The "Text format of the server: <format>" row of a Redmine profile, as the terminal UI's (`redmine`):
/// a press swaps Textile and Markdown; its help says where Redmine sets it.
fn markup_item(i: &Integration) -> Item {
    use gitpoulpi_i18n::msg::redmine_settings as rmsg;
    let name = match i.markup {
        gitpoulpi_config::RedmineMarkup::Textile => "Textile", // i18n-english
        gitpoulpi_config::RedmineMarkup::Markdown => "Markdown", // i18n-english
    };
    Item {
        row: Row::button(&rmsg::markup_row(name), Action::Host(MARKUP))
            .with_help(rmsg::MARKUP_HELP.get()),
        key: Some(format!("{MARKUP_KEY}{}", i.id)),
    }
}

/// The "Use this account for git over HTTPS on <host>" row of a connected code host, as the terminal UI's
/// (`git_https`: off by default), with its help and, when turning it on was refused, the reason.
fn git_https_item(i: &Integration, facts: &Facts) -> Item {
    use gitpoulpi_i18n::msg::git_https_settings as gmsg;
    let mut row = Row::plain(
        &gmsg::row(i.host().unwrap_or_default()),
        Control::Toggle(i.git_https),
        Target::None,
    )
    .with_help(gmsg::HELP.get());
    if let Some((_, why)) = facts.git_https_error.as_ref().filter(|(id, _)| *id == i.id) {
        row = row.with_danger(why);
    }
    Item {
        row,
        key: Some(format!("{GIT_HTTPS_KEY}{}", i.id)),
    }
}

fn radar_item(id: &str, field: &str, row: Row) -> Item {
    Item {
        row,
        key: Some(format!("{RADAR_KEY}{id}:{field}")),
    }
}

/// The Radar block of `i`.
fn radar_items(i: &Integration) -> Vec<Item> {
    let mut items = vec![Item {
        row: Row::heading(radar::HEADING.get()),
        key: Some(format!("{HEAD_KEY}radar:{}", i.id)),
    }];
    if !has_lists(i.kind) {
        items.push(Item {
            row: Row::plain(
                radar::NOT_AVAILABLE.get(),
                Control::Info(String::new()),
                Target::None,
            ),
            key: None,
        });
        return items;
    }
    let r = i.radar_options();
    let toggle = |label: &str, on: bool| Row::plain(label, Control::Toggle(on), Target::None);
    items.push(radar_item(
        &i.id,
        "review_requests",
        toggle(radar::REVIEW_REQUESTS.get(), r.review_requests),
    ));
    items.push(radar_item(
        &i.id,
        "open_requests",
        toggle(radar::OPEN_REQUESTS.get(), r.open_requests),
    ));
    items.push(radar_item(
        &i.id,
        "include_drafts",
        toggle(radar::INCLUDE_DRAFTS.get(), r.include_drafts),
    ));
    if has_issues(i.kind) {
        items.push(radar_item(
            &i.id,
            "assigned_issues",
            toggle(radar::ASSIGNED_ISSUES.get(), r.assigned_issues),
        ));
    }
    items.push(radar_item(
        &i.id,
        "namespaces",
        Row::plain(
            radar::NAMESPACES.get(),
            Control::Area(r.namespaces.join("\n")),
            Target::None,
        )
        .with_placeholder(radar::NAMESPACES_HINT.get())
        .with_help(if r.namespaces_regex {
            radar::NAMESPACES_REGEX_HELP.get()
        } else {
            radar::NAMESPACES_HELP.get()
        }),
    ));
    items.push(radar_item(
        &i.id,
        "namespaces_regex",
        toggle(radar::REGEX.get(), r.namespaces_regex),
    ));
    let modes = mode_labels();
    items.push(radar_item(
        &i.id,
        "review_mode",
        Row::plain(
            radar::REVIEW_MODE.get(),
            Control::Choice {
                index: RemoteReviewMode::ALL
                    .iter()
                    .position(|m| *m == r.review_mode)
                    .unwrap_or(0),
                options: modes,
            },
            Target::None,
        ),
    ));
    items
}

/// The words of the review mode choice, in `RemoteReviewMode::ALL` order.
pub fn mode_labels() -> Vec<String> {
    RemoteReviewMode::ALL
        .iter()
        .map(|m| {
            match m {
                RemoteReviewMode::Ask => radar::MODE_ASK,
                RemoteReviewMode::Clone => radar::MODE_CLONE,
                RemoteReviewMode::Api => radar::MODE_API,
            }
            .get()
            .to_string()
        })
        .collect()
}

/// The rows of the Integrations page after its generic rows: the strip (one chip per profile of the
/// product and `+ Add profile`), then the view of the profile in focus (its account card, its SSH key and
/// its Radar) or the empty state, as the terminal UI's right-hand view.
pub fn items(config: &Config, facts: &Facts) -> Vec<Item> {
    let kind = selected_kind(facts);
    let mut out = Vec::new();
    let add_key = format!("{ADD_KEY}{}", kind.label());
    out.push(Item {
        row: Row::button(msg::ADD_PROFILE.get(), Action::Host(ADD)),
        key: Some(add_key.clone()),
    });
    let focus = focus_profile(config, facts, kind);
    let Some(i) = focus else {
        out.push(Item {
            row: Row::plain(
                &msg::no_profile_yet(kind.label()),
                Control::Info(String::new()),
                Target::None,
            ),
            key: None,
        });
        out.push(Item {
            row: Row::plain(
                msg::CONNECT_HINT.get(),
                Control::Info(String::new()),
                Target::None,
            ),
            key: None,
        });
        out.push(Item {
            row: Row::button(msg::CONNECT.get(), Action::Host(ADD)),
            key: Some(add_key),
        });
        return out;
    };
    out.push(profile_item(i, facts));
    // Redmine does not say how it formats text: the profile does, right under the account.
    if i.kind.family() == ApiFamily::Redmine {
        out.push(markup_item(i));
    }
    // Only a connected code host has the row (an issue tracker has no remotes), before the SSH key.
    if i.user.is_some() && i.kind.category() == IntegrationCategory::Hosting {
        out.push(git_https_item(i, facts));
    }
    if i.kind.capabilities().ssh_keys {
        out.extend(super::ssh_keys::items(i, facts));
    }
    if i.user.is_some() {
        out.extend(radar_items(i));
    }
    out
}

/// The profile the right-hand view shows: the one in focus (a click on its chip), else the first
/// connected one of the product, else its first.
pub fn focus_profile<'a>(
    config: &'a Config,
    facts: &Facts,
    kind: IntegrationKind,
) -> Option<&'a Integration> {
    focus_in(&config.integrations, facts, kind)
}

/// [`focus_profile`] over a list of profiles.
pub fn focus_in<'a>(
    profiles: &'a [Integration],
    facts: &Facts,
    kind: IntegrationKind,
) -> Option<&'a Integration> {
    facts
        .focus
        .as_deref()
        .and_then(|id| profiles.iter().find(|i| i.id == id))
        .filter(|i| i.kind == kind)
        .or_else(|| profiles.iter().find(|i| i.kind == kind && i.user.is_some()))
        .or_else(|| profiles.iter().find(|i| i.kind == kind))
}

/// The product the right-hand view is about: the selected one, else the first.
pub fn selected_kind(facts: &Facts) -> IntegrationKind {
    facts
        .kind
        .filter(|k| kinds().contains(k))
        .or_else(|| kinds().first().copied())
        .unwrap_or(IntegrationKind::Github)
}

/// The product a `@integration-add:<label>` key names.
pub fn kind_of_add_key(key: &str) -> Option<IntegrationKind> {
    let label = key.strip_prefix(ADD_KEY)?;
    kinds().into_iter().find(|k| k.label() == label)
}

/// The kind of profile `id`'s line.
pub fn kind_of_profile(config: &Config, id: &str) -> Option<IntegrationKind> {
    config
        .integrations
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.kind)
}

/// The id of the profile a key of the SSH key block names (`@ssh:<id>`, `@ssh-go:<id>`...).
pub fn ssh_profile_of_key(key: &str) -> Option<&str> {
    [
        SSH_KEY,
        SSH_JOB_KEY,
        SSH_TITLE_KEY,
        SSH_PATH_KEY,
        SSH_UPLOAD_KEY,
        SSH_GO_KEY,
        SSH_USE_KEY,
    ]
    .iter()
    .find_map(|p| key.strip_prefix(p))
}

/// The id of the profile a key names (`@integration:<id>`), or the profile of a Radar row.
pub fn profile_of_key(key: &str) -> Option<&str> {
    if let Some(id) = key.strip_prefix(PROFILE_KEY) {
        return Some(id);
    }
    if let Some(id) = ssh_profile_of_key(key) {
        return Some(id);
    }
    if let Some(id) = key.strip_prefix(GIT_HTTPS_KEY) {
        return Some(id);
    }
    if let Some(id) = key.strip_prefix(MARKUP_KEY) {
        return Some(id);
    }
    key.strip_prefix(RADAR_KEY)
        .and_then(|rest| rest.split(':').next())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::ConnectedUser;

    fn connected(id: &str) -> Integration {
        let mut i = Integration::new(id, IntegrationKind::Github, "https://github.com");
        i.user = Some(ConnectedUser {
            login: "me".into(),
            name: String::new(),
            id: "1".into(),
        });
        i
    }

    #[test]
    fn a_profile_line_has_its_buttons_and_never_a_token() {
        let config = Config {
            integrations: vec![connected("a")],
            ..Config::default()
        };
        let mut facts = Facts::default();
        facts.presence.insert("integration:a".into(), true);
        let items = items(&config, &facts);
        let line = items
            .iter()
            .find(|i| i.key.as_deref() == Some("@integration:a"))
            .expect("the profile line");
        match &line.row.control {
            Control::Buttons(b) => assert_eq!(b.len(), 4, "edit, check, disconnect, remove"),
            other => panic!("{other:?}"),
        }
        let text = format!("{:?}", line.row);
        assert!(text.contains("stored") || text.contains("Token"));
        // The Radar block follows for a connected profile.
        assert!(items
            .iter()
            .any(|i| i.key.as_deref() == Some("@radar:a:review_requests")));
        assert_eq!(profile_of_key("@radar:a:namespaces"), Some("a"));
    }

    #[test]
    fn an_unconnected_profile_cannot_be_disconnected() {
        let config = Config {
            integrations: vec![Integration::new(
                "b",
                IntegrationKind::Github,
                "https://github.com",
            )],
            ..Config::default()
        };
        let items = items(&config, &Facts::default());
        let line = items
            .iter()
            .find(|i| i.key.as_deref() == Some("@integration:b"))
            .unwrap();
        match &line.row.control {
            Control::Buttons(b) => assert_eq!(b.len(), 3),
            other => panic!("{other:?}"),
        }
    }
}
