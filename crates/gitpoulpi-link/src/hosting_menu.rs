//! The rules of the pull request / issue rows' menus as plain data: whether a
//! provider has an in-app review, what Enter does on a request row, which
//! first row the row menu shows, and the rows of the "pick a request" /
//! "pick an issue" lists the palette opens.
//!
//! How a frontend uses it: ask [`pull_opening`] with the list's provider for
//! a request row. [`PullOpening::Review`] opens the review, [`Conversation`]
//! (a host with no review view but a readable conversation) opens the
//! conversation, [`Page`] opens `web_url` in the browser; Enter does exactly
//! that, and the row menu leads with [`PullOpening::menu_label`] (and a
//! separator) when there is one. For an issue row, Enter opens the
//! conversation when [`issue_opens_conversation`] says so, else the page. The
//! pickers list [`request_picker_rows`] / [`issue_picker_rows`], each row
//! opening the review (or conversation) of its `number`.
//!
//! [`Conversation`]: PullOpening::Conversation
//! [`Page`]: PullOpening::Page

use gitpoulpi_config::IntegrationKind;
use gitpoulpi_hosting::{IssueSummary, PullRequestSummary};

/// How many requests (or issues) a picker offers: the sidebar is the place
/// for more.
pub const PICKER_LIMIT: usize = 40;

pub use gitpoulpi_app::provider_caps::supports_review;

/// Requests of this host have a conversation to read (a build without the
/// `conversation` feature has none).
fn requests_readable(kind: IntegrationKind) -> bool {
    #[cfg(feature = "conversation")]
    {
        crate::item_target::supports_requests(kind)
    }
    #[cfg(not(feature = "conversation"))]
    {
        let _ = kind;
        false
    }
}

fn issues_readable(kind: IntegrationKind) -> bool {
    #[cfg(feature = "conversation")]
    {
        crate::item_target::supports_issues(kind)
    }
    #[cfg(not(feature = "conversation"))]
    {
        let _ = kind;
        false
    }
}

/// What opening a listed request does, by provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullOpening {
    /// The in-app review.
    Review,
    /// No review view, but a conversation to read (Azure DevOps, Bitbucket).
    Conversation,
    /// Neither: the request's page in the browser.
    Page,
}

impl PullOpening {
    /// The row menu's leading row (followed by a separator), if any.
    pub fn menu_label(self) -> Option<&'static str> {
        match self {
            Self::Review => Some(gitpoulpi_i18n::msg::hosting_ui::REVIEW.get()),
            Self::Conversation => Some(gitpoulpi_i18n::msg::item_view::OPEN_CONVERSATION.get()),
            Self::Page => None,
        }
    }
}

/// What Enter (and the row menu's first row) does on a request of the list
/// on `kind` (`None`: the list has no provider yet): the review where one
/// exists, else the conversation, else the page.
pub fn pull_opening(kind: Option<IntegrationKind>) -> PullOpening {
    match kind {
        Some(k) if supports_review(k) => PullOpening::Review,
        Some(k) if requests_readable(k) => PullOpening::Conversation,
        _ => PullOpening::Page,
    }
}

/// Whether Enter on an issue of a list on `kind` opens its conversation
/// (else the page).
pub fn issue_opens_conversation(kind: IntegrationKind) -> bool {
    issues_readable(kind)
}

/// One row of a picker: the item's number and its text (`#12  Title`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerRow {
    pub number: u64,
    pub label: String,
}

/// The rows of the "review a request" picker, newest as listed.
pub fn request_picker_rows(prs: &[PullRequestSummary]) -> Vec<PickerRow> {
    prs.iter()
        .take(PICKER_LIMIT)
        .map(|p| PickerRow {
            number: p.number,
            label: format!("{}  {}", p.iid_label, p.title),
        })
        .collect()
}

/// The rows of the "open an issue" picker.
pub fn issue_picker_rows(issues: &[IssueSummary]) -> Vec<PickerRow> {
    issues
        .iter()
        .take(PICKER_LIMIT)
        .map(|i| PickerRow {
            number: i.number,
            label: format!("{}  {}", i.iid_label, i.title),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use IntegrationKind as K;

    #[test]
    fn enter_reviews_where_a_review_exists_else_the_conversation_else_the_page() {
        assert_eq!(pull_opening(Some(K::Github)), PullOpening::Review);
        assert_eq!(pull_opening(Some(K::Gitlab)), PullOpening::Review);
        assert_eq!(pull_opening(Some(K::Gerrit)), PullOpening::Review);
        assert_eq!(
            pull_opening(Some(K::AzureDevops)),
            PullOpening::Conversation
        );
        assert_eq!(pull_opening(Some(K::Bitbucket)), PullOpening::Conversation);
        assert_eq!(pull_opening(None), PullOpening::Page);
        assert!(PullOpening::Page.menu_label().is_none());
        assert!(PullOpening::Review.menu_label().is_some());
    }

    #[test]
    fn issues_open_their_conversation_only_where_one_is_readable() {
        assert!(issue_opens_conversation(K::Github));
        assert!(!issue_opens_conversation(K::Bitbucket));
    }
}
