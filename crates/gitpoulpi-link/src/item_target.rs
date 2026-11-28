//! What the conversation view of an issue or a pull / merge request opens
//! on: the item and where it lives. A frontend builds one from a list row (or
//! from a [`crate::review_model::ReviewTarget`]) and hands it to its own view.

use std::path::PathBuf;

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::conversation::{ItemKey, ItemKind};
use gitpoulpi_hosting::refs::RefContext;

/// What the view opens on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemTarget {
    pub integration: Integration,
    /// Every profile (the token source reads them all).
    pub all: Vec<Integration>,
    pub project: String,
    pub key: ItemKey,
    /// What a human types for it (`#142`, `ABC-12`): the title until the
    /// header arrives.
    pub reference: String,
    pub title: String,
    pub web_url: String,
    /// The repository the work tree belongs to; `None`: no clone (a commit
    /// link then opens on the host).
    pub repo_root: Option<PathBuf>,
    /// The repository's linked ISSUES and PULLS sources: what `#N` means.
    pub bases: RefContext,
}

impl ItemTarget {
    /// The key the "seen" state of this item is stored under.
    pub fn seen_key(&self) -> String {
        gitpoulpi_session::conversation_key(
            &self.integration.id,
            &self.project,
            match self.key.kind {
                ItemKind::Issue => "issue",
                ItemKind::PullRequest => "request",
            },
            self.key.number,
        )
    }

    /// Whether a change the host announced is about this item.
    pub fn is(&self, change: &gitpoulpi_ipc::HostingChangeArgs) -> bool {
        use gitpoulpi_ipc::HostingItemKind as K;
        change.integration_id == self.integration.id
            && change.project == self.project
            && change.number == self.key.number
            && matches!(
                (change.kind, self.key.kind),
                (K::Issue, ItemKind::Issue) | (K::PullRequest, ItemKind::PullRequest)
            )
            && (change.id.is_empty() || self.key.id.is_empty() || change.id == self.key.id)
    }
}

/// Whether the issues of this provider have a conversation to read in the
/// app (every code host and tracker but Bitbucket and Gerrit): a frontend
/// offers "open" on an issue row only then, else it opens the browser.
pub fn supports_issues(kind: gitpoulpi_config::IntegrationKind) -> bool {
    !matches!(
        kind.family(),
        gitpoulpi_config::ApiFamily::Bitbucket | gitpoulpi_config::ApiFamily::Gerrit
    )
}

/// Whether the requests of this provider have a conversation to read where no
/// review view exists (Azure DevOps, Bitbucket): a frontend whose review view
/// does not cover the provider opens the conversation instead.
pub fn supports_requests(kind: gitpoulpi_config::IntegrationKind) -> bool {
    matches!(
        kind.family(),
        gitpoulpi_config::ApiFamily::AzureDevops | gitpoulpi_config::ApiFamily::Bitbucket
    )
}

/// The key an issue of the list is read under: the number, or the provider's
/// own key where the tracker addresses it that way (the reference for Jira,
/// Linear and YouTrack, the id for Trello). Pair it with [`ItemTarget`].
pub fn issue_key(
    kind: gitpoulpi_config::IntegrationKind,
    issue: &gitpoulpi_hosting::IssueSummary,
) -> ItemKey {
    use gitpoulpi_config::ApiFamily as F;
    let id = match kind.family() {
        F::Jira | F::Linear | F::YouTrack if !issue.reference.is_empty() => issue.reference.clone(),
        F::Trello => issue.id.clone(),
        _ => String::new(),
    };
    ItemKey {
        kind: ItemKind::Issue,
        number: issue.number,
        id,
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;
    use gitpoulpi_config::IntegrationKind as K;

    #[test]
    fn providers_without_a_conversation_are_told_apart() {
        assert!(supports_issues(K::Github));
        assert!(!supports_issues(K::Bitbucket));
        assert!(!supports_issues(K::Gerrit));
        assert!(supports_requests(K::AzureDevops));
        assert!(supports_requests(K::Bitbucket));
        assert!(!supports_requests(K::Gitlab));
    }

    #[test]
    fn an_issue_is_keyed_by_the_trackers_own_address() {
        let issue = gitpoulpi_hosting::IssueSummary {
            number: 12,
            id: "card-id".into(),
            reference: "ABC-12".into(),
            ..Default::default()
        };
        assert_eq!(issue_key(K::JiraCloud, &issue).id, "ABC-12");
        assert_eq!(issue_key(K::Trello, &issue).id, "card-id");
        let github = issue_key(K::Github, &issue);
        assert_eq!((github.number, github.id.as_str()), (12, ""));
    }
}
