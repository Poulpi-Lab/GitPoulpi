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

/// The address a link of [`linked_markdown`] carries for `url` (what its click hands back).
pub fn link_target(url: &str) -> String {
    url.replace(')', "%29").replace(' ', "%20")
}

/// `text` as markdown that reads the same, with every reference that resolves a link
/// (`[#123](https://...)`), the terminal UI's underlined tokens, and every web address typed in it a link
/// too (its click asks first: [`crate::commands::message_links`]). `None` when there is neither (the text
/// then stays in its verbatim block). Every ASCII punctuation mark is escaped and a line break is a hard
/// break, so the message keeps its words, only the links are marked up; leading spaces stay.
pub fn linked_markdown(text: &str, ctx: &RefContext) -> Option<String> {
    // (start, end, url) in characters: the references first, then the addresses that overlap none.
    let mut spans: Vec<(usize, usize, String)> = refs::scan_message(text, ctx)
        .into_iter()
        .filter_map(|f| {
            let url = f.url.filter(|u| !u.is_empty())?;
            Some((f.start, f.end, url))
        })
        .collect();
    for (start, end) in crate::commands::message_links::spans(text) {
        if !spans.iter().any(|(s, e, _)| start < *e && *s < end) {
            let url: String = text.chars().skip(start).take(end - start).collect();
            spans.push((start, end, url));
        }
    }
    if spans.is_empty() {
        return None;
    }
    spans.sort_by_key(|(s, _, _)| *s);
    let chars: Vec<char> = text.chars().collect();
    // Leading spaces of a line are kept as no-break spaces; the others are plain, so a line still wraps.
    let escape = |piece: &[char], start: usize, out: &mut String| {
        for (i, &c) in piece.iter().enumerate() {
            let at = start + i;
            let leading = at == 0
                || chars[..at]
                    .iter()
                    .rev()
                    .take_while(|c| **c != '\n')
                    .all(|c| *c == ' ');
            match c {
                '\n' => out.push_str("  \n"),
                ' ' if leading => out.push('\u{a0}'),
                c if c.is_ascii_punctuation() => {
                    out.push('\\');
                    out.push(c);
                }
                c => out.push(c),
            }
        }
    };
    let mut out = String::new();
    let mut at = 0;
    for (start, end, url) in spans {
        if start < at || end > chars.len() {
            continue;
        }
        escape(&chars[at..start], at, &mut out);
        let mut shown = String::new();
        escape(&chars[start..end], start, &mut shown);
        out.push_str(&format!("[{shown}]({})", link_target(&url)));
        at = end;
    }
    escape(&chars[at..], at, &mut out);
    Some(out)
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

    fn github_context() -> RefContext {
        RefContext {
            issues: Some(IssueLinker {
                family: ApiFamily::Github,
                web_base: "https://example.com".into(),
                project: "orbit/app".into(),
                project_keys: Vec::new(),
                cards: Vec::new(),
            }),
            pulls: None,
        }
    }

    #[test]
    fn a_resolving_token_becomes_a_link_and_the_rest_reads_the_same() {
        let md = linked_markdown("Fix the login (see #123)\n  indented", &github_context())
            .expect("#123 resolves");
        assert!(
            md.contains("[\\#123](https://example.com/orbit/app/issues/123)"),
            "{md}"
        );
        // A line break stays one, the punctuation is escaped so it is shown as typed.
        assert!(md.contains("  \n"), "{md:?}");
        assert!(md.contains("\\("), "{md}");
        // Nothing linked: the text stays in its verbatim block.
        assert_eq!(
            linked_markdown("Fix the login (see #123)", &RefContext::default()),
            None
        );
        assert_eq!(linked_markdown("no token here", &github_context()), None);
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
