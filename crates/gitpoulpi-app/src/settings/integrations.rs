//! The Integrations page's pure half: which products are listed, the profile
//! strip, the connect form's validation and the plan a Connect produces.
//!
//! A frontend keeps its own view state (focus, typed text, the background
//! token check, the browser, the trust store). It fills a [`ConnectForm`]
//! from what was typed, asks it what is missing, and hands a [`ConnectInput`]
//! to [`plan_connect`], which answers with a [`ConnectPlan`] (the profile to
//! check, and the token to keep once the check passes) or a
//! [`ConnectRefusal`]. Token values never appear in a row or a label: the
//! plan carries one as a [`TokenRequest::Store`] and the frontend performs it
//! through `gitpoulpi-secrets`.

use gitpoulpi_config::{AccountField, ConnectedUser, Integration, IntegrationKind, TokenLink};
use gitpoulpi_i18n::{
    msg::{integrations as msg, integrations_page as msg2, local_issues, trust_dialog as tmsg},
    M,
};

/// The products the page lists, Hosting first, then the issue trackers, in
/// display order. `built` is what this build has a client for; a product
/// without one is not listed.
pub fn page_kinds(built: &[IntegrationKind]) -> Vec<IntegrationKind> {
    use IntegrationKind as K;
    [
        K::Github,
        K::GithubEnterprise,
        K::Gitlab,
        K::GitlabSelfManaged,
        K::AzureDevops,
        K::AzureDevopsServer,
        K::Bitbucket,
        K::BitbucketDataCenter,
        K::Gitea,
        K::Forgejo,
        K::Gerrit,
        K::JiraCloud,
        K::JiraDataCenter,
        K::Trello,
        K::Linear,
        K::Youtrack,
        K::Redmine,
        K::LocalMarkdown,
    ]
    .into_iter()
    .filter(|k| built.contains(k))
    .collect()
}

/// Indices into `integrations` of the profiles of `kind`, in file order.
pub fn profile_ids(integrations: &[Integration], kind: IntegrationKind) -> Vec<usize> {
    integrations
        .iter()
        .enumerate()
        .filter(|(_, i)| i.kind == kind)
        .map(|(n, _)| n)
        .collect()
}

/// The text of a profile's chip in the strip (the frontend shortens it to its
/// width): `@login`, `Name (@login)`, the name, or the host / id of a profile
/// that was never connected.
pub fn profile_label(integration: &Integration) -> String {
    match (&integration.user, integration.name.is_empty()) {
        (Some(u), true) => format!("@{}", u.login),
        (Some(u), false) => format!("{} (@{})", integration.name, u.login),
        (None, true) => integration.host().unwrap_or_else(|| integration.id.clone()),
        (None, false) => integration.name.clone(),
    }
}

/// The Azure organization name from what was typed: a bare name, a
/// `dev.azure.com/{org}` URL or a `{org}.visualstudio.com` one.
pub fn azure_org_input(input: &str) -> Option<String> {
    let t = input.trim().trim_matches('/');
    if t.is_empty() || t.chars().any(char::is_whitespace) {
        return None;
    }
    let url = if t.contains("://") {
        t.to_string()
    } else if t.contains('/') || t.ends_with(".visualstudio.com") {
        format!("https://{t}")
    } else if t
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Some(t.to_string());
    } else {
        return None;
    };
    Integration::new("form", IntegrationKind::AzureDevops, url).azure_org()
}

/// `gitlab.example.com`, `https://gitlab.example.com/` or
/// `http://host:8080` to a base URL, or `None` when it isn't a host.
///
/// A dotless name (a Docker service, a LAN machine) needs a port or an
/// explicit `http://`: `gitea:3000`, `http://nas`, `192.168.1.10:3000`,
/// `[::1]:3000`. A bare `gitlab` is still a typo, not a host.
pub fn normalize_host(input: &str) -> Option<String> {
    let t = input.trim().trim_end_matches('/');
    if t.is_empty() || t.chars().any(char::is_whitespace) || t.contains('@') {
        return None;
    }
    let (scheme, rest) = match t.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => ("https".to_string(), t),
    };
    if scheme != "https" && scheme != "http" {
        return None;
    }
    let authority = rest.split('/').next().unwrap_or("");
    // `host:` with nothing after the colon is a typo.
    if authority.ends_with(':') {
        return None;
    }
    let (name, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (inner, after) = v6.split_once(']')?;
        let hex = inner.contains(':') && inner.chars().all(|c| c.is_ascii_hexdigit() || c == ':');
        if !hex || !(after.is_empty() || after.starts_with(':')) {
            return None;
        }
        (None, after.strip_prefix(':'))
    } else {
        match authority.split_once(':') {
            Some((n, p)) => (Some(n), Some(p)),
            None => (Some(authority), None),
        }
    };
    if port.is_some_and(|p| p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let reachable = port.is_some() || scheme == "http";
    let plausible = match name {
        // A bracketed IPv6 literal is a host on its own.
        None => true,
        Some(n) => {
            let ok_chars = !n.is_empty()
                && !n.starts_with('.')
                && !n.ends_with('.')
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
            ok_chars && (n.contains('.') || n == "localhost" || reachable)
        }
    };
    plausible.then(|| format!("{scheme}://{rest}"))
}

/// What the connect form holds apart from the token (which a frontend keeps
/// to itself and passes to [`plan_connect`]).
#[derive(Debug, Clone, Copy)]
pub struct ConnectForm<'a> {
    pub kind: IntegrationKind,
    /// The Host Domain field, or the local notes folder.
    pub host: &'a str,
    /// Azure DevOps organization (a name, or a pasted URL).
    pub org: &'a str,
    /// The non-secret identity: Atlassian email, Trello API key, username.
    pub account: &'a str,
}

impl ConnectForm<'_> {
    /// The base URL the form currently points at.
    pub fn url(&self) -> Option<String> {
        let caps = self.kind.capabilities();
        if caps.org {
            let org = azure_org_input(self.org)?;
            return Some(format!("https://dev.azure.com/{org}"));
        }
        if caps.local_folder {
            let folder = self.host.trim();
            return (!folder.is_empty()).then(|| folder.to_string());
        }
        if caps.needs_host {
            normalize_host(self.host)
        } else {
            self.kind.public_url().map(str::to_string)
        }
    }

    /// The typed account, trimmed.
    pub fn account_text(&self) -> String {
        self.account.trim().to_string()
    }

    /// Why Connect cannot start yet (the token is not checked here).
    pub fn missing_input(&self) -> Option<M> {
        let caps = self.kind.capabilities();
        if self.url().is_none() {
            return Some(if caps.local_folder {
                local_issues::ERR_FOLDER
            } else if caps.org {
                msg2::ERR_ORG
            } else {
                msg::ERR_HOST
            });
        }
        match caps.account {
            Some(AccountField::Email) if !self.account_text().contains('@') => {
                Some(msg2::ERR_ACCOUNT_EMAIL)
            }
            Some(AccountField::ApiKey) if self.account_text().is_empty() => {
                Some(msg2::ERR_ACCOUNT_KEY)
            }
            Some(AccountField::Username) if self.account_text().is_empty() => {
                Some(msg2::ERR_ACCOUNT_USERNAME)
            }
            _ => None,
        }
    }

    /// The page that mints the token: it needs the host (or organization)
    /// for most kinds, the typed API key for Trello.
    pub fn token_url(&self) -> Option<String> {
        let help = self.kind.token_help()?;
        let url = self.url().unwrap_or_default();
        if matches!(help.link, TokenLink::Path(_)) && url.is_empty() {
            return None;
        }
        let mut probe = Integration::new("form", self.kind, url.clone());
        probe.account = self.account_text();
        probe.token_link_url(&url)
    }

    /// Why the "Generate a token" link has nothing to open yet.
    pub fn token_link_missing(&self) -> M {
        let caps = self.kind.capabilities();
        match caps.account {
            Some(AccountField::ApiKey) => msg2::ERR_ACCOUNT_KEY,
            Some(AccountField::Username) => msg2::ERR_ACCOUNT_USERNAME,
            _ if caps.org => msg2::ERR_ORG,
            _ => msg::ENTER_HOST_FIRST,
        }
    }

    /// Whether the form offers the certificate pinning toggle: an https
    /// address of a product with an address.
    pub fn strict_offered(&self) -> bool {
        !self.kind.capabilities().local_folder
            && self
                .url()
                .is_some_and(|u| u.to_ascii_lowercase().starts_with("https://"))
    }
}

/// A secret the frontend moves through the credential helper. Its token is
/// never printed (`Debug` hides it) and never part of a row.
#[derive(Clone, PartialEq, Eq)]
pub enum TokenRequest {
    /// Keep `token` under `key` (once the check of it passed).
    Store { key: String, token: String },
    /// Forget what is kept under `key`.
    Delete { key: String },
}

impl std::fmt::Debug for TokenRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store { key, .. } => write!(f, "Store {{ key: {key:?}, token: <hidden> }}"),
            Self::Delete { key } => write!(f, "Delete {{ key: {key:?} }}"),
        }
    }
}

/// What Connect needs to decide.
#[derive(Debug, Clone, Copy)]
pub struct ConnectInput<'a> {
    pub form: ConnectForm<'a>,
    /// The typed token (trimmed by the plan). Empty when the stored one is
    /// kept.
    pub token: &'a str,
    /// The profile being edited, when the form edits one.
    pub editing: Option<&'a Integration>,
    /// A token is already kept for the edited profile.
    pub stored_token: bool,
    /// For an edited profile: the new address is not the one the profile was
    /// trusted for (the frontend asks the trust store).
    pub address_moved: bool,
    /// An absolute notes folder was typed and it does not exist.
    pub folder_missing: bool,
}

/// Why Connect did not start; [`ConnectRefusal::text`] is what the form shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectRefusal {
    Missing(M),
    FolderNotFound(String),
    NoToken,
    /// The address changed: the saved token must not travel to it, type one.
    UrlChangedNeedsToken,
}

impl ConnectRefusal {
    pub fn text(&self) -> String {
        match self {
            Self::Missing(m) => m.get().to_string(),
            Self::FolderNotFound(folder) => local_issues::err_not_folder(folder),
            Self::NoToken => msg::ERR_TOKEN.get().to_string(),
            Self::UrlChangedNeedsToken => tmsg::URL_CHANGED_NEEDS_TOKEN.get().to_string(),
        }
    }
}

/// What a Connect starts: the profile to check and what to keep after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectPlan {
    /// The profile with the form's address and account applied.
    pub integration: Integration,
    /// The edited profile's id (`None`: a new profile).
    pub editing: Option<String>,
    /// The typed token, trimmed (empty: check the stored one).
    pub typed: String,
    /// Keep the token under its key once the check passed (`None`: nothing
    /// was typed, or the product has no token).
    pub store: Option<TokenRequest>,
    /// Accept the new address in the security check: it moved together with a
    /// typed token, or the profile was never connected.
    pub trust_new_origin: bool,
}

/// Validates the form and builds the profile a Connect checks. Mirrors the
/// order the form shows its errors in.
pub fn plan_connect(
    input: &ConnectInput<'_>,
    existing: &[Integration],
) -> Result<ConnectPlan, ConnectRefusal> {
    let kind = input.form.kind;
    if let Some(why) = input.form.missing_input() {
        return Err(ConnectRefusal::Missing(why));
    }
    let Some(url) = input.form.url() else {
        return Err(ConnectRefusal::Missing(msg::ERR_HOST));
    };
    let typed = input.token.trim().to_string();
    let local = kind.capabilities().local_folder;
    if local {
        if input.folder_missing {
            return Err(ConnectRefusal::FolderNotFound(url));
        }
    } else if typed.is_empty() && !input.stored_token {
        return Err(ConnectRefusal::NoToken);
    }
    let mut integration = match input.editing {
        Some(found) => found.clone(),
        None => Integration::new(
            Integration::new_id(kind, existing.iter()),
            kind,
            url.clone(),
        ),
    };
    let moved = input.editing.is_some() && !local && input.address_moved;
    if moved && typed.is_empty() {
        return Err(ConnectRefusal::UrlChangedNeedsToken);
    }
    integration.url = url;
    integration.account = input.form.account_text();
    let store = (!typed.is_empty() && !local).then(|| TokenRequest::Store {
        key: integration.token_ref.clone(),
        token: typed.clone(),
    });
    Ok(ConnectPlan {
        trust_new_origin: moved || integration.user.is_none(),
        editing: input.editing.map(|e| e.id.clone()),
        integration,
        typed,
        store,
    })
}

/// Records a passed token check: the profile is connected as `user` and
/// enabled, replacing the one with its id or appended. Returns its index.
pub fn apply_connected(
    integrations: &mut Vec<Integration>,
    mut integration: Integration,
    user: ConnectedUser,
) -> usize {
    integration.user = Some(user);
    integration.enabled = true;
    match integrations.iter().position(|i| i.id == integration.id) {
        Some(at) => {
            integrations[at] = integration;
            at
        }
        None => {
            integrations.push(integration);
            integrations.len() - 1
        }
    }
}

/// Disconnecting profile `index` first drops its token: the request to run.
pub fn disconnect_request(integrations: &[Integration], index: usize) -> Option<TokenRequest> {
    integrations.get(index).map(|i| TokenRequest::Delete {
        key: i.token_ref.clone(),
    })
}

/// Marks profile `index` as not connected (after its token was dropped).
pub fn apply_disconnected(integrations: &mut [Integration], index: usize) -> bool {
    match integrations.get_mut(index) {
        Some(i) => {
            i.user = None;
            true
        }
        None => false,
    }
}

/// What removing a profile leaves to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    pub removed: Integration,
    /// Drop its token too: an orphaned secret in a keychain can no longer be
    /// seen.
    pub token: TokenRequest,
}

/// Removes profile `index`; the frontend writes the array and runs
/// `Removal::token`.
pub fn remove_profile(integrations: &mut Vec<Integration>, index: usize) -> Option<Removal> {
    if index >= integrations.len() {
        return None;
    }
    let removed = integrations.remove(index);
    Some(Removal {
        token: TokenRequest::Delete {
            key: removed.token_ref.clone(),
        },
        removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(kind: IntegrationKind, host: &'static str) -> ConnectForm<'static> {
        ConnectForm {
            kind,
            host,
            org: "",
            account: "",
        }
    }

    fn input<'a>(form: ConnectForm<'a>, token: &'a str) -> ConnectInput<'a> {
        ConnectInput {
            form,
            token,
            editing: None,
            stored_token: false,
            address_moved: false,
            folder_missing: false,
        }
    }

    #[test]
    fn hosts_are_normalized() {
        assert_eq!(
            normalize_host(" https://gitlab.example.com/ ").as_deref(),
            Some("https://gitlab.example.com")
        );
        assert_eq!(normalize_host("gitlab"), None);
        assert_eq!(
            normalize_host("gitea:3000").as_deref(),
            Some("https://gitea:3000")
        );
        assert_eq!(azure_org_input("contoso").as_deref(), Some("contoso"));
    }

    #[test]
    fn a_plan_asks_for_a_token_and_keeps_a_typed_one_for_after_the_check() {
        let f = form(IntegrationKind::GitlabSelfManaged, "gitlab.example.com");
        assert_eq!(
            plan_connect(&input(f, "  "), &[]),
            Err(ConnectRefusal::NoToken)
        );
        let plan = plan_connect(&input(f, " secret "), &[]).unwrap();
        assert_eq!(plan.typed, "secret");
        assert!(plan.trust_new_origin);
        match &plan.store {
            Some(TokenRequest::Store { key, token }) => {
                assert_eq!(key, &plan.integration.token_ref);
                assert_eq!(token, "secret");
            }
            other => panic!("{other:?}"),
        }
        assert!(!format!("{:?}", plan.store).contains("secret"));
    }

    #[test]
    fn a_moved_address_needs_a_typed_token_and_a_stored_one_is_enough_otherwise() {
        let f = form(IntegrationKind::GitlabSelfManaged, "gitlab.example.com");
        let existing = Integration::new(
            "a",
            IntegrationKind::GitlabSelfManaged,
            "https://old.example.com",
        );
        let mut i = input(f, "");
        i.editing = Some(&existing);
        i.stored_token = true;
        let plan = plan_connect(&i, std::slice::from_ref(&existing)).unwrap();
        assert!(plan.store.is_none() && plan.editing.as_deref() == Some("a"));
        i.address_moved = true;
        assert_eq!(
            plan_connect(&i, &[]),
            Err(ConnectRefusal::UrlChangedNeedsToken)
        );
    }

    #[test]
    fn connect_writers_upsert_disconnect_and_remove() {
        let mut list = Vec::new();
        let p = Integration::new("a", IntegrationKind::Github, "https://github.com");
        let user = ConnectedUser {
            login: "me".into(),
            name: String::new(),
            id: String::new(),
        };
        assert_eq!(apply_connected(&mut list, p.clone(), user.clone()), 0);
        assert_eq!(apply_connected(&mut list, p, user), 0);
        assert!(list[0].enabled && list[0].user.is_some() && list.len() == 1);
        assert_eq!(profile_label(&list[0]), "@me");
        assert!(matches!(
            disconnect_request(&list, 0),
            Some(TokenRequest::Delete { .. })
        ));
        assert!(apply_disconnected(&mut list, 0) && list[0].user.is_none());
        let removal = remove_profile(&mut list, 0).unwrap();
        assert!(list.is_empty() && removal.removed.id == "a");
        assert!(remove_profile(&mut list, 0).is_none());
    }
}
