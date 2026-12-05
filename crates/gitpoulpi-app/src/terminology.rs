//! `ui.pr_terminology`: "Pull Request" or "Merge Request" in every label.
//!
//! The effective term is the setting, or with `auto` the linked host's
//! (GitLab says "merge request"). Each frontend keeps the setting and the
//! linked host where it lives and mirrors [`is_merge`] into
//! `gitpoulpi_i18n::set_merge_terms`; [`rewrite`] is for the English
//! literals not extracted to the catalogs yet.

use std::borrow::Cow;

use gitpoulpi_config::PrTerminology;

/// Whether the effective term is "merge request".
pub fn is_merge(setting: PrTerminology, linked_gitlab: bool) -> bool {
    match setting {
        PrTerminology::PullRequest => false,
        PrTerminology::MergeRequest => true,
        PrTerminology::Auto => linked_gitlab,
    }
}

// i18n-scan: off
/// Rewrites every "pull request" in `text` to the effective term (`merge`),
/// and the neutral "Pull/Merge Request" to whichever applies.
pub fn rewrite(text: &str, merge: bool) -> Cow<'_, str> {
    let lower = text.to_ascii_lowercase();
    if !lower.contains("pull request") && !lower.contains("pull/merge") {
        return Cow::Borrowed(text);
    }
    let (word_t, word_l, word_u) = if merge {
        ("Merge", "merge", "MERGE")
    } else {
        ("Pull", "pull", "PULL")
    };
    let mut out = text.to_string();
    out = out.replace("Pull/Merge Request", &format!("{word_t} Request"));
    out = out.replace("pull/merge request", &format!("{word_l} request"));
    if merge {
        out = out
            .replace("Pull Request", "Merge Request")
            .replace("Pull request", "Merge request")
            .replace("pull request", "merge request")
            .replace("PULL REQUEST", &format!("{word_u} REQUEST"));
    }
    Cow::Owned(out)
}
// i18n-scan: on

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_host_and_explicit_settings_win() {
        assert!(!is_merge(PrTerminology::Auto, false));
        assert!(is_merge(PrTerminology::Auto, true));
        assert!(is_merge(PrTerminology::MergeRequest, false));
        assert!(!is_merge(PrTerminology::PullRequest, true));
    }

    #[test]
    fn rewrites_every_spelling_when_merge_and_leaves_pull_alone() {
        assert_eq!(rewrite("PULL REQUESTS (3)", true), "MERGE REQUESTS (3)");
        assert_eq!(
            rewrite("Start a pull request", true),
            "Start a merge request"
        );
        assert_eq!(
            rewrite("Open Linked Pull/Merge Request", true),
            "Open Linked Merge Request"
        );
        assert_eq!(
            rewrite("Open Linked Pull/Merge Request", false),
            "Open Linked Pull Request"
        );
        assert_eq!(
            rewrite("Pull Requests: Search", false),
            "Pull Requests: Search"
        );
    }
}
