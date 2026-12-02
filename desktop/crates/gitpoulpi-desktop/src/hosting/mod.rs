//! Hosting: the PULL REQUESTS and ISSUES sections of the Refs sidebar, their menus and the actions behind
//! them, as plain state (no toolkit types). The terminal UI's `hosting_ui` is the model; the shared
//! `gitpoulpi-link` supplies the worker (`hosting_task`), the rows (`hosting_rows`) and the item targets.
//!
//! | Module    | Role |
//! |-----------|------|
//! | `state`   | [`HostingUi`]: the worker, the refresh policy, the snapshot, the folds and search texts, the sources |
//! | `act`     | [`HostingAct`]: what a menu row or a command does, and the [`Effect`] the window carries out |
//! | `menus`   | the rows of the context menus of a pull request, an issue and the Reconnect row |
//! | `carry`   | what the Radar carries to a repository's tab: what it waits for, the reveal of a row |
//! | `local`   | the local Markdown issue source: close, reopen, Obsidian, the Base |
//! | `pull_ai` | the Create pull request form's "Generate title and description" button |
//! | `push_review` | "Push for review": the branches a Gerrit change can target |
//! | `create_forms` | opening those forms: the dropdowns, tabs, branch lists, pickers and the web and AI helpers |
//! | `forms`   | the New issue and Create pull request forms and what submits them |
//! | `wake`    | the process-wide notifier the hosting workers poke when an answer is ready |
//! | `testing` | a hook that lets tests put a fake host and fake profiles in place of the real ones |
//!
//! Hosting stays client-side as in the terminal UI: what a host says about a repository is not state the
//! other frontends must agree on, and a token lookup must never run on the render thread.

pub mod act;
pub mod board;
pub mod carry;
pub mod chip;
pub mod create_forms;
pub mod forms;
pub mod local;
pub mod menus;
pub mod meta;
#[cfg(feature = "ai")]
pub mod pull_ai;
pub mod push_review;
pub mod refs;
pub mod state;
pub mod testing;
pub mod wake;

pub use act::{Effect, HostingAct};
pub use state::HostingUi;

use gitpoulpi_hosting::IssueSummary;

/// The placeholder of the ISSUES section's extra query row (Jira JQL, Azure WIQL, YouTrack, Trello lists).
pub fn issue_query_placeholder(family: Option<gitpoulpi_config::ApiFamily>) -> &'static str {
    use gitpoulpi_config::ApiFamily as F;
    use gitpoulpi_i18n::msg::hosting_ui as m;
    match family {
        Some(F::AzureDevops) => m::FILTER_WIQL.get(),
        Some(F::YouTrack) => m::FILTER_YOUTRACK.get(),
        Some(F::Trello) => m::FILTER_LISTS_ALL.get(),
        _ => m::FILTER_JQL.get(),
    }
}

/// The branch name "Create branch from issue" offers for `issue` of a provider of `family`: Jira, Linear
/// and YouTrack name it from their key (`ABC-123-fix-login`; Linear's own `branchName` wins when it sent
/// one); the others from the number (`123-fix-login`).
pub fn issue_branch_for(
    family: Option<gitpoulpi_config::ApiFamily>,
    issue: &IssueSummary,
) -> String {
    if let Some(name) = issue.branch_name.as_deref().filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    use gitpoulpi_config::ApiFamily as F;
    if matches!(family, Some(F::Jira | F::Linear | F::YouTrack)) && !issue.reference.is_empty() {
        let slug = issue_branch_name(0, &issue.title);
        let slug = slug.strip_prefix("0-").unwrap_or("");
        return if slug.is_empty() {
            issue.reference.clone()
        } else {
            format!("{}-{slug}", issue.reference)
        };
    }
    issue_branch_name(issue.number, &issue.title)
}

/// `12-fix-the-thing`: the branch name "Create branch from issue" offers.
pub fn issue_branch_name(number: u64, title: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = true;
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(40).collect();
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        number.to_string()
    } else {
        format!("{number}-{slug}")
    }
}

/// The ref name a pull request's source branch can be checked out as: a local branch of that name if
/// there is one, else the remote-tracking one from the profile's remote. `None` when neither exists.
pub fn branch_target(
    refs: &[gitpoulpi_core::domain::Ref],
    remote: &str,
    branch: &str,
) -> Option<String> {
    use gitpoulpi_core::domain::RefKind;
    let local = refs
        .iter()
        .any(|r| matches!(&r.kind, RefKind::LocalBranch { name } if name == branch));
    if local {
        return Some(branch.to_string());
    }
    refs.iter()
        .any(|r| {
            matches!(&r.kind, RefKind::RemoteBranch { remote: rm, name }
                if rm == remote && name == branch)
        })
        .then(|| format!("{remote}/{branch}"))
}

/// The host's page to edit a pull / merge request.
pub fn edit_url(kind: Option<gitpoulpi_config::IntegrationKind>, web_url: &str) -> String {
    gitpoulpi_hosting::pull_request_edit_url(kind, web_url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_name_is_a_short_slug_after_the_number() {
        assert_eq!(issue_branch_name(12, "Fix the  thing!"), "12-fix-the-thing");
        assert_eq!(issue_branch_name(7, "!!!"), "7");
    }
}
