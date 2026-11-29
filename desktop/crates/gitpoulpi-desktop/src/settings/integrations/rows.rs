//! The rows of the Integrations page below its generic rows: one line per profile with its buttons, the
//! Add button of each group, and the Radar block of the profile in focus. A token is never in a row: a
//! profile only says whether one is stored.

use std::collections::HashMap;

use gitpoulpi_app::settings::integrations as shared;
use gitpoulpi_app::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::{
    ApiFamily, Config, Integration, IntegrationCategory, IntegrationKind, RemoteReviewMode,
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
    let mut buttons = vec![
        Btn::new(msg::EDIT.get(), Action::Host(EDIT)),
        Btn::new(
            gitpoulpi_i18n::msg::desktop::INTEGRATION_CHECK.get(),
            Action::Host(CHECK),
        ),
    ];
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

fn add_item(group: &str) -> Item {
    let row = Row::button(msg::ADD_PROFILE.get(), Action::Host(ADD));
    Item {
        row,
        key: Some(format!("{ADD_KEY}{group}")),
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
        row: Row::heading(&format!(
            "{} - {}",
            radar::HEADING.get(),
            shared::profile_label(i)
        )),
        key: None,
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

/// The rows of the Integrations page after its generic rows.
pub fn items(config: &Config, facts: &Facts) -> Vec<Item> {
    let kinds = kinds();
    let mut out = Vec::new();
    for (group, head, category) in [
        ("hosting", msg::HOSTING_HEAD, IntegrationCategory::Hosting),
        (
            "trackers",
            msg::ISSUE_TRACKERS_HEAD,
            IntegrationCategory::IssueTracker,
        ),
    ] {
        if !kinds.iter().any(|k| k.category() == category) {
            continue;
        }
        out.push(Item {
            row: Row::heading(head.get()),
            key: None,
        });
        for i in config
            .integrations
            .iter()
            .filter(|i| i.kind.category() == category)
        {
            out.push(profile_item(i, facts));
        }
        out.push(add_item(group));
    }
    let focus = facts
        .focus
        .as_deref()
        .and_then(|id| config.integrations.iter().find(|i| i.id == id))
        .or_else(|| config.integrations.iter().find(|i| i.user.is_some()))
        .or_else(|| config.integrations.first());
    if let Some(i) = focus {
        if i.kind.capabilities().ssh_keys {
            out.extend(super::ssh_keys::items(i, facts));
        }
        if i.user.is_some() {
            out.extend(radar_items(i));
        }
    }
    out
}

/// The id of the profile a key names (`@integration:<id>`), or the profile of a Radar row.
pub fn profile_of_key(key: &str) -> Option<&str> {
    if let Some(id) = key.strip_prefix(PROFILE_KEY) {
        return Some(id);
    }
    if let Some(id) = key.strip_prefix(SSH_KEY) {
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
