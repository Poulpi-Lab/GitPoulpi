//! The Secrets tab: what a scan found, which findings are ticked, and the
//! rule "Remove from history" turns them into.
//!
//! A finding carries a rule id, paths, two commits, counts and a redacted
//! preview; the rule it adds names findings by their id (`f-` and twelve hex
//! digits), and the daemon maps ids to values for the length of the preview
//! call. Findings are stale after any rewrite, so the tab says so and offers
//! to scan again.

use std::collections::HashSet;

use gitpoulpi_core::domain::rewrite::{
    ContentFind, ContentReplace, Rule, RuleKind, Scope, SecretFinding, SecretScan, SecretText,
};
use gitpoulpi_i18n::msg::rewrite_secrets as s;
use gitpoulpi_i18n::M;

/// What a finished scan found, and which findings are ticked.
pub struct ScanResult {
    pub scan: SecretScan,
    /// The scope the scan read, to tell when the recipe's has moved on.
    pub scope: Scope,
    pub ticked: HashSet<String>,
}

impl ScanResult {
    /// A fresh result: every finding ticked.
    pub fn new(scan: SecretScan, scope: Scope) -> Self {
        let ticked = scan.findings.iter().map(|f| f.id.clone()).collect();
        Self {
            scan,
            scope,
            ticked,
        }
    }
}

/// The tab's rows and selection.
#[derive(Default)]
pub struct SecretsList {
    pub result: Option<ScanResult>,
    pub cursor: usize,
    /// A rewrite ran (or the daemon refused an id) since the scan.
    pub stale: bool,
    /// Why the last scan failed.
    pub error: Option<String>,
}

impl SecretsList {
    pub fn findings(&self) -> &[SecretFinding] {
        self.result.as_ref().map_or(&[][..], |r| &r.scan.findings)
    }

    pub fn len(&self) -> usize {
        self.findings().len()
    }

    pub fn is_empty(&self) -> bool {
        self.findings().is_empty()
    }

    pub fn ticked_count(&self) -> usize {
        self.result.as_ref().map_or(0, |r| {
            r.scan
                .findings
                .iter()
                .filter(|f| r.ticked.contains(&f.id))
                .count()
        })
    }

    /// The ids of the ticked findings, in list order.
    pub fn ticked_ids(&self) -> Vec<String> {
        self.result.as_ref().map_or_else(Vec::new, |r| {
            r.scan
                .findings
                .iter()
                .filter(|f| r.ticked.contains(&f.id))
                .map(|f| f.id.clone())
                .collect()
        })
    }

    /// Why the findings on screen should not be trusted any more, given the
    /// recipe's current `scope`.
    pub fn stale_reason(&self, scope: &Scope) -> Option<M> {
        let result = self.result.as_ref()?;
        if self.stale {
            Some(s::STALE_REWRITE)
        } else if result.scope != *scope {
            Some(s::STALE_SCOPE)
        } else {
            None
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let last = self.len().saturating_sub(1);
        self.cursor = (self.cursor as isize + delta).clamp(0, last as isize) as usize;
    }

    /// Ticks or unticks finding `index`.
    pub fn toggle(&mut self, index: usize) {
        let Some(result) = self.result.as_mut() else {
            return;
        };
        let Some(id) = result.scan.findings.get(index).map(|f| f.id.clone()) else {
            return;
        };
        if !result.ticked.remove(&id) {
            result.ticked.insert(id);
        }
    }

    pub fn check_all(&mut self) {
        if let Some(r) = self.result.as_mut() {
            r.ticked = r.scan.findings.iter().map(|f| f.id.clone()).collect();
        }
    }

    pub fn uncheck_all(&mut self) {
        if let Some(r) = self.result.as_mut() {
            r.ticked.clear();
        }
    }

    /// A scan answered: keep it, everything ticked, cursor on top.
    pub fn finished(&mut self, scan: SecretScan, scope: Scope) {
        self.result = Some(ScanResult::new(scan, scope));
        self.cursor = 0;
        self.stale = false;
    }
}

/// The label of a scanner rule id; `None` for one this build does not know.
pub fn rule_label(id: &str) -> Option<M> {
    Some(match id {
        "github-token" => s::R_GITHUB_TOKEN,
        "github-pat" => s::R_GITHUB_PAT,
        "gitlab-token" => s::R_GITLAB_TOKEN,
        "slack-token" => s::R_SLACK_TOKEN,
        "stripe-key" => s::R_STRIPE_KEY,
        "anthropic-key" => s::R_ANTHROPIC_KEY,
        "openai-key" => s::R_OPENAI_KEY,
        "google-api-key" => s::R_GOOGLE_API_KEY,
        "npm-token" => s::R_NPM_TOKEN,
        "aws-access-key" => s::R_AWS_ACCESS_KEY,
        "private-key" => s::R_PRIVATE_KEY,
        "jwt" => s::R_JWT,
        "url-credentials" => s::R_URL_CREDENTIALS,
        "generic-secret" => s::R_GENERIC_SECRET,
        _ => return None,
    })
}

/// The finding's rule as text: the label, else the raw id.
pub fn rule_text(finding: &SecretFinding) -> String {
    rule_label(&finding.rule)
        .map(|m| m.get().to_string())
        .unwrap_or_else(|| finding.rule.clone())
}

/// Whether `rule` is a scanning secrets rule made of finding ids only (what
/// "Remove from history" writes, and may extend).
pub fn is_id_rule(rule: &Rule) -> bool {
    matches!(
        &rule.kind,
        RuleKind::ContentReplace(ContentReplace {
            paths,
            find: ContentFind::Secrets { literals, scan: true },
            with,
            ..
        }) if paths.is_empty()
            && with.is_empty()
            && !literals.is_empty()
            && literals.iter().all(|l| l.finding_id().is_some())
    )
}

/// "Remove from history": the finding `ids` become one scanning rule of
/// `rules` (an earlier one made here is extended, not repeated). Returns the
/// index of the rule.
pub fn add_findings_rule(rules: &mut Vec<Rule>, ids: &[String]) -> usize {
    match rules.iter().position(is_id_rule) {
        Some(i) => {
            if let RuleKind::ContentReplace(ContentReplace {
                find: ContentFind::Secrets { literals, .. },
                ..
            }) = &mut rules[i].kind
            {
                for id in ids {
                    if !literals.iter().any(|l| l.0 == *id) {
                        literals.push(SecretText(id.clone()));
                    }
                }
            }
            i
        }
        None => {
            rules.push(Rule::new(RuleKind::ContentReplace(ContentReplace {
                paths: Vec::new(),
                find: ContentFind::Secrets {
                    literals: ids.iter().map(|id| SecretText(id.clone())).collect(),
                    scan: true,
                },
                with: String::new(),
                max_blob_bytes: None,
            })));
            rules.len() - 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule_ids(rules: &[Rule]) -> Vec<Vec<String>> {
        rules
            .iter()
            .filter_map(|r| match &r.kind {
                RuleKind::ContentReplace(ContentReplace {
                    find: ContentFind::Secrets { literals, .. },
                    ..
                }) => Some(literals.iter().map(|l| l.0.clone()).collect()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_second_removal_extends_the_first_rule() {
        let mut rules = Vec::new();
        let a = "f-000000000001".to_string();
        let b = "f-000000000002".to_string();
        assert_eq!(add_findings_rule(&mut rules, std::slice::from_ref(&a)), 0);
        assert!(is_id_rule(&rules[0]));
        assert_eq!(add_findings_rule(&mut rules, &[a.clone(), b.clone()]), 0);
        assert_eq!(rules.len(), 1);
        assert_eq!(rule_ids(&rules), vec![vec![a, b]]);
    }

    #[test]
    fn the_cursor_stays_in_the_list() {
        let mut list = SecretsList::default();
        list.move_cursor(5);
        assert_eq!(list.cursor, 0);
        assert!(list.is_empty());
        assert_eq!(list.ticked_count(), 0);
    }

    #[test]
    fn known_scanner_rules_have_labels() {
        assert!(rule_label("github-token").is_some());
        assert!(rule_label("no-such-rule").is_none());
    }
}
