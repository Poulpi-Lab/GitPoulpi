//! Issue references: what `#123` / `!45` / `ABC-12` mean for this repository (only when its issues or
//! requests are linked), the rows of the "Insert issue reference" chooser and what lands in the commit
//! message, and the references of a commit message that can be opened. Restated from the terminal UI's
//! `hosting_ui::token_bases` and `issue_ref_picker`; the grammar is the shared `gitpoulpi_hosting::refs`.

use gitpoulpi_config::ApiFamily;
use gitpoulpi_hosting::refs::{self, IssueLinker, KnownCard, PullLinker, RefContext};
use gitpoulpi_hosting::IssueSummary;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::ProjectsState;

use super::state::HostingUi;

/// What an issue row inserts: the provider's own spelling, else its label.
fn reference_of(issue: &IssueSummary) -> &str {
    if issue.reference.is_empty() {
        &issue.iid_label
    } else {
        &issue.reference
    }
}

/// The short label listed in front of the title: the reference unless it is a long URL (a Trello short
/// link), where the card number reads better.
fn short<'a>(issue: &'a IssueSummary, reference: &'a str) -> &'a str {
    if reference.contains("://") && !issue.iid_label.is_empty() {
        &issue.iid_label
    } else {
        reference
    }
}

/// The rows of the chooser, the branch's own reference first: `(label, reference to insert)`.
pub fn ref_options(
    branch: Option<&str>,
    ctx: &RefContext,
    issues: &[IssueSummary],
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let from_branch = branch.and_then(|b| refs::from_branch(b, ctx));
    if let Some(found) = &from_branch {
        let title = issues
            .iter()
            .find(|i| reference_of(i) == found.reference)
            .map(|i| i.title.as_str())
            .unwrap_or("");
        let label = if title.is_empty() {
            format!(
                "{}  {}",
                found.reference,
                msg::composer::REF_FROM_BRANCH.get()
            )
        } else {
            format!(
                "{}  {}  {}",
                found.reference,
                title,
                msg::composer::REF_FROM_BRANCH.get()
            )
        };
        out.push((label, found.reference.clone()));
    }
    for issue in issues {
        let reference = reference_of(issue);
        if reference.is_empty()
            || from_branch
                .as_ref()
                .is_some_and(|f| f.reference == reference)
        {
            continue;
        }
        out.push((
            format!("{}  {}", short(issue, reference), issue.title),
            reference.to_string(),
        ));
    }
    out
}

/// What to type at the caret of `text` (byte offset `at`) to insert `reference` as a word of its own: a
/// space before it unless the text starts there or already has whitespace just before, and one after.
pub fn insertion(text: &str, at: usize, reference: &str) -> String {
    let before = text[..at.min(text.len())].chars().next_back();
    let lead = before.is_some_and(|c| !c.is_whitespace());
    format!("{}{reference} ", if lead { " " } else { "" })
}

/// The references of `message` that resolve, as `(label, url)`, each once.
pub fn commit_references(message: &str, ctx: &RefContext) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for found in refs::scan_message(message, ctx) {
        let Some(url) = found.url.filter(|u| !u.is_empty()) else {
            continue;
        };
        if !out.iter().any(|(l, _)| *l == found.reference) {
            out.push((found.reference, url));
        }
    }
    out
}

impl HostingUi {
    /// What `#123` / `!45` / `ABC-12` in a commit message mean: only for a repository whose issues or
    /// requests are linked, else nothing.
    pub fn ref_context(&self) -> RefContext {
        let snap = self.snapshot();
        let issue_target = self
            .issues_source()
            .and(snap)
            .and_then(|s| s.issues_target.as_ref())
            .filter(|t| !t.project.is_empty());
        let pull = self
            .pulls_linked()
            .then(|| self.linked_snapshot())
            .flatten()
            .filter(|s| !s.project.is_empty());
        let integrations = self.profiles();
        let mut bases = RefContext::default();
        if let Some(t) = issue_target {
            if let Some(i) = integrations.iter().find(|i| i.id == t.profile.id) {
                if let Some(web_base) = gitpoulpi_hosting::integration_web_base(i) {
                    let family = i.kind.family();
                    let project_keys: Vec<String> = match self.projects_of(&t.profile.id) {
                        Some(ProjectsState::Ready(all)) => {
                            all.iter().map(|p| p.full_name.clone()).collect()
                        }
                        _ => Vec::new(),
                    };
                    let cards: Vec<KnownCard> = if family == ApiFamily::Trello {
                        snap.map(|s| {
                            s.issues
                                .iter()
                                .filter(|i| !i.web_url.is_empty())
                                .map(|i| KnownCard {
                                    id_short: i.number,
                                    url: i.web_url.clone(),
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    bases.issues = Some(IssueLinker {
                        family,
                        web_base,
                        project: t.project.clone(),
                        project_keys,
                        cards,
                    });
                }
            }
        }
        if let Some(s) = pull {
            if let Some(i) = integrations
                .iter()
                .find(|i| Some(&i.id) == s.profile_id.as_ref())
            {
                if let Some(web_base) = gitpoulpi_hosting::integration_web_base(i) {
                    bases.pulls = Some(PullLinker {
                        family: i.kind.family(),
                        web_base,
                        project: s.project.clone(),
                    });
                }
            }
        }
        bases
    }

    /// The chooser rows for "Insert issue reference".
    pub fn issue_ref_options(&self) -> Vec<(String, String)> {
        let branch = self.inputs().and_then(|i| i.head_branch.clone());
        let issues = self.snapshot().map_or(&[][..], |s| &s.issues[..]);
        ref_options(branch.as_deref(), &self.ref_context(), issues)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(reference: &str, iid: &str, title: &str) -> IssueSummary {
        IssueSummary {
            number: 1,
            reference: reference.into(),
            iid_label: iid.into(),
            title: title.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_reference_goes_in_as_a_word_of_its_own() {
        assert_eq!(insertion("", 0, "#7"), "#7 ");
        assert_eq!(insertion("Fix login", 9, "#7"), " #7 ");
        assert_eq!(insertion("Fix ", 4, "#7"), "#7 ");
    }

    #[test]
    fn the_issues_are_listed_in_their_own_spelling() {
        let rows = ref_options(
            None,
            &RefContext::default(),
            &[issue("ABC-1", "#1", "Login"), issue("", "#2", "Logout")],
        );
        assert_eq!(rows[0], ("ABC-1  Login".to_string(), "ABC-1".to_string()));
        assert_eq!(rows[1].1, "#2");
    }

    #[test]
    fn nothing_resolves_without_a_link() {
        assert!(commit_references("fixes #3", &RefContext::default()).is_empty());
    }
}
