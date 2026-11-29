//! What `#123` / `!45` / `ABC-12` in a commit message mean: the repository's
//! two linked sources folded into the [`RefContext`] the reference scan
//! resolves against (`gitpoulpi_hosting::refs`). Unlinked: an empty context,
//! so no token is ever a link.

use gitpoulpi_config::{ApiFamily, Integration};
use gitpoulpi_hosting::refs::{IssueLinker, KnownCard, PullLinker, RefContext};
use gitpoulpi_hosting::IssueSummary;

/// The linked sources a context is built from.
#[derive(Debug, Clone, Default)]
pub struct TokenSources<'a> {
    /// The ISSUES source: its profile id and project.
    pub issue: Option<(&'a str, &'a str)>,
    /// Jira keys, from the profile's cached project list.
    pub project_keys: Vec<String>,
    /// Trello's `#N`, from the cached cards.
    pub cards: Vec<KnownCard>,
    /// The linked pull-request source: its profile id (when it has one) and
    /// project.
    pub pull: Option<(Option<&'a str>, &'a str)>,
}

/// The cards of `issues` that a Trello `#N` can resolve to.
pub fn known_cards(issues: &[IssueSummary]) -> Vec<KnownCard> {
    issues
        .iter()
        .filter(|i| !i.web_url.is_empty())
        .map(|i| KnownCard {
            id_short: i.number,
            url: i.web_url.clone(),
        })
        .collect()
}

/// The context for `sources`, against the configured `integrations`. A
/// source whose profile is gone, or has no web address, links nothing.
pub fn build(integrations: &[Integration], sources: &TokenSources<'_>) -> RefContext {
    let mut bases = RefContext::default();
    if let Some((profile, project)) = sources.issue {
        if let Some(i) = integrations.iter().find(|i| i.id == profile) {
            if let Some(web_base) = gitpoulpi_hosting::integration_web_base(i) {
                let family = i.kind.family();
                bases.issues = Some(IssueLinker {
                    family,
                    web_base,
                    project: project.to_string(),
                    project_keys: sources.project_keys.clone(),
                    cards: if family == ApiFamily::Trello {
                        sources.cards.clone()
                    } else {
                        Vec::new()
                    },
                });
            }
        }
    }
    if let Some((Some(profile), project)) = sources.pull {
        if let Some(i) = integrations.iter().find(|i| i.id == profile) {
            if let Some(web_base) = gitpoulpi_hosting::integration_web_base(i) {
                bases.pulls = Some(PullLinker {
                    family: i.kind.family(),
                    web_base,
                    project: project.to_string(),
                });
            }
        }
    }
    bases
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(id: &str, kind: &str) -> Integration {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": kind, "url": "https://github.com", "token_ref": ""
        }))
        .unwrap()
    }

    #[test]
    fn unlinked_sources_make_an_empty_context() {
        let ctx = build(&[], &TokenSources::default());
        assert!(ctx.issues.is_none() && ctx.pulls.is_none());
    }

    #[test]
    fn a_source_without_its_profile_links_nothing() {
        let sources = TokenSources {
            issue: Some(("gone", "o/r")),
            pull: Some((Some("gone"), "o/r")),
            ..TokenSources::default()
        };
        let ctx = build(&[profile("other", "github")], &sources);
        assert!(ctx.issues.is_none() && ctx.pulls.is_none());
    }

    #[test]
    fn a_github_profile_links_issues_and_pulls_without_trello_cards() {
        let sources = TokenSources {
            issue: Some(("gh", "o/r")),
            cards: vec![KnownCard {
                id_short: 3,
                url: "https://x".into(),
            }],
            pull: Some((Some("gh"), "o/r")),
            ..TokenSources::default()
        };
        let ctx = build(&[profile("gh", "github")], &sources);
        let issues = ctx.issues.expect("issues linked");
        assert_eq!(issues.project, "o/r");
        assert!(issues.cards.is_empty());
        assert_eq!(ctx.pulls.expect("pulls linked").project, "o/r");
    }
}
