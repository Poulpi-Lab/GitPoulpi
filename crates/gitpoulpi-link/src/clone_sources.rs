//! The hosted accounts the Clone form can list repositories of, and which
//! source a fresh form opens on. A frontend calls [`hosted_sources`] with the
//! configured integrations and [`start_source_index`] with
//! `repos.clone_start_source`; index 0 of its source list is always the URL
//! form.

/// A connected GitHub / GitLab profile the dialog can list repositories
/// of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedSource {
    pub profile_id: String,
    /// `GitLab · corp`.
    pub label: String,
    /// The connected user's login: their own repositories are the first
    /// section of the list.
    pub login: Option<String>,
}

/// The profiles worth a source: enabled, with a client, able to list
/// repositories, and *connected* - a user recorded by the connect flow,
/// or a token in the profile's environment variable.
pub fn hosted_sources(integrations: &[gitpoulpi_config::Integration]) -> Vec<HostedSource> {
    if !gitpoulpi_app::features::HOSTING {
        // No provider in this build: the dialog is the URL form only.
        return Vec::new();
    }
    integrations
        .iter()
        .filter(|i| {
            let caps = i.kind.capabilities();
            i.enabled
                && caps.implemented
                && gitpoulpi_app::features::kind_built(i.kind)
                && caps.repos
                && (i.user.is_some()
                    || std::env::var(gitpoulpi_hosting::token_env_var(&i.id))
                        .is_ok_and(|t| !t.trim().is_empty()))
        })
        .map(|i| {
            let name = if i.name.trim().is_empty() {
                i.host().unwrap_or_else(|| i.id.clone())
            } else {
                i.name.clone()
            };
            HostedSource {
                profile_id: i.id.clone(),
                label: format!("{} \u{00B7} {name}", provider_name(i.kind)),
                login: i
                    .user
                    .as_ref()
                    .map(|u| u.login.clone())
                    .filter(|l| !l.is_empty()),
            }
        })
        .collect()
}

/// The index of the source a fresh dialog opens on (0 = Clone with URL):
/// `setting` is `repos.clone_start_source` (`url`, `last`, empty = `last`,
/// or a profile id) and `last` the profile id the dialog last showed
/// (`None` = URL). A profile that is not among `hosted` (removed, disabled,
/// not connected, not a repository source) is URL, silently.
pub fn start_source_index(setting: &str, last: Option<&str>, hosted: &[HostedSource]) -> usize {
    let setting = setting.trim();
    let wanted =
        if setting.is_empty() || setting.eq_ignore_ascii_case(gitpoulpi_config::CLONE_START_LAST) {
            last
        } else if setting.eq_ignore_ascii_case(gitpoulpi_config::CLONE_START_URL) {
            None
        } else {
            Some(setting)
        };
    wanted
        .and_then(|id| hosted.iter().position(|h| h.profile_id == id))
        .map_or(0, |at| at + 1)
}

/// `GitHub` / `GitLab` / `Azure DevOps` / `Bitbucket` for a profile kind
/// (the same names as the sidebar's dropdowns).
fn provider_name(kind: gitpoulpi_config::IntegrationKind) -> &'static str {
    use gitpoulpi_config::ApiFamily;
    match kind.family() {
        ApiFamily::Github => "GitHub",
        ApiFamily::Gitlab => "GitLab",
        ApiFamily::AzureDevops => "Azure DevOps",
        ApiFamily::Bitbucket => "Bitbucket",
        ApiFamily::Jira => "Jira",
        ApiFamily::Trello => "Trello",
        ApiFamily::Gitea => kind.label(),
        ApiFamily::Linear => "Linear",
        ApiFamily::YouTrack => "YouTrack",
        ApiFamily::Redmine => "Redmine",
        ApiFamily::Gerrit => "Gerrit",
        ApiFamily::LocalMarkdown => "Local Markdown", // i18n-english
    }
}
