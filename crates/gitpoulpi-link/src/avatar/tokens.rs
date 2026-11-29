//! Where the avatar lookups get their credentials: the integrations' tokens
//! (environment variable first, then the OS credential helper). Each is
//! asked lazily on the worker, because the store is `git credential fill`,
//! a subprocess.

use gitpoulpi_app::avatar::bitbucket;
use gitpoulpi_app::avatar::github::is_github_dot_com;
use gitpoulpi_app::avatar::gitlab;
use gitpoulpi_config::{Integration, IntegrationKind};

use super::resolve::{BitbucketAuths, GitLabTokens, TokenProvider};

/// Where the GitHub API token comes from: the first `[[integrations]]`
/// entry of kind `github` on github.com, its `GITPOULPI_TOKEN_<ID>`
/// environment variable first, then the token the Preferences screen stored
/// under its `token_ref`. `None` (the unauthenticated 60-an-hour limit,
/// public repositories only) when no such integration exists.
///
/// The environment-variable rule is `gitpoulpi_hosting::token_env_var`'s,
/// restated here.
pub fn github_token_provider(integrations: &[Integration]) -> TokenProvider {
    let integration = integrations
        .iter()
        .find(|i| i.kind == IntegrationKind::Github && is_github_dot_com(&i.url))
        .cloned();
    Box::new(move || token_of(&integration?))
}

/// The GitLab token for a host (`https://host`), from the enabled `gitlab`
/// integration whose URL is that host. Never returns another host's token.
pub fn gitlab_token_provider(integrations: &[Integration]) -> GitLabTokens {
    let integrations: Vec<Integration> = integrations
        .iter()
        .filter(|i| gitlab::is_gitlab(i))
        .cloned()
        .collect();
    Box::new(move |base| {
        let integration = integrations
            .iter()
            .find(|i| gitlab::base_of(&i.url).eq_ignore_ascii_case(base))?;
        token_of(integration)
    })
}

/// The Bitbucket credentials of an integration, if a token is stored.
pub fn bitbucket_auth_provider() -> BitbucketAuths {
    Box::new(|integration| {
        let token = token_of(integration)?;
        Some(bitbucket::auth_with(integration, token))
    })
}

/// The token of one integration: its `GITPOULPI_TOKEN_<ID>` environment
/// variable, else the one stored under its `token_ref`.
pub fn token_of(integration: &Integration) -> Option<String> {
    use gitpoulpi_secrets::TokenStore;
    let var: String = integration
        .id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if let Some(token) = std::env::var(format!("GITPOULPI_TOKEN_{var}"))
        .ok()
        .filter(|t| !t.trim().is_empty())
    {
        return Some(token);
    }
    gitpoulpi_secrets::CredentialHelperTokens::new()
        .load(&integration.token_ref)
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a github.com integration's token is ever handed to the
    /// avatar worker - a GitLab or GitHub Enterprise token must never
    /// reach api.github.com.
    #[test]
    fn the_token_comes_only_from_a_github_dot_com_integration() {
        let none = github_token_provider(&[
            Integration::new("gl", IntegrationKind::Gitlab, "https://gitlab.com"),
            Integration::new("ghe", IntegrationKind::Github, "https://github.example.com"),
        ]);
        assert_eq!(none(), None);
    }
}
