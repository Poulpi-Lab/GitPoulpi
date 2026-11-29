//! The Identities tab: every name and email of the scope with its commit
//! counts, which of them the repository's `.mailmap` already maps, and the
//! "Merge into..." choice that turns several of them into one canonical
//! identity.
//!
//! Nothing is rewritten and nothing is committed: the daemon edits the
//! `.mailmap` as one journaled step that Undo takes back. The tab is also
//! where a rewrite that would touch commits already pushed offers to "Use
//! .mailmap instead", with the matching identities already ticked
//! ([`offer_matches`], [`mailmap_selection`]).

use std::cell::Cell;
use std::collections::HashSet;

use gitpoulpi_core::domain::rewrite::{
    CompiledMatch, Ident, IdentityCount, IdentityList, MailmapAdded, PushState, RewritePlan, Rule,
    RuleKind, Scope,
};

/// The dialog that picks which identity the others become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePick {
    /// The ticked identities, then the ones a rule offered, in that order.
    pub candidates: Vec<Candidate>,
    pub cursor: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub ident: Ident,
    /// Commits it authored (0 for an identity only a rule names).
    pub commits: u64,
}

pub struct Loaded {
    pub list: IdentityList,
    /// The scope the list was read for, to tell when the recipe's moved on.
    pub scope: Scope,
}

/// The tab's rows, selection and dialog.
#[derive(Default)]
pub struct IdentitiesList {
    pub loaded: Option<Loaded>,
    pub cursor: usize,
    pub ticked: HashSet<Ident>,
    /// Identities an identity rule would set, offered as the canonical one
    /// even though no commit carries them yet.
    pub extras: Vec<Ident>,
    /// Ticks to make when the list arrives (the rule's matches).
    pub select_rules: Vec<CompiledMatch>,
    pub pick: Option<MergePick>,
    /// What the last merge wrote (Undo is offered while it is the latest).
    pub done: Option<MailmapAdded>,
    pub error: Option<String>,
    /// First row shown.
    pub top: Cell<usize>,
}

/// An identity as one line: `Name <email>`, or `<email>` alone.
pub fn show(i: &Ident) -> String {
    if i.name.is_empty() {
        format!("<{}>", i.email)
    } else {
        format!("{} <{}>", i.name, i.email)
    }
}

impl IdentitiesList {
    pub fn rows(&self) -> &[IdentityCount] {
        self.loaded.as_ref().map_or(&[][..], |l| &l.list.identities)
    }

    pub fn ticked_count(&self) -> usize {
        self.rows()
            .iter()
            .filter(|r| self.ticked.contains(&r.ident()))
            .count()
    }

    /// Two identities to choose between are available (ticked or offered).
    pub fn has_two_to_merge(&self) -> bool {
        self.ticked_count() + self.extras.len() >= 2
    }

    /// "Merge into..." has something to merge: two identities to choose
    /// between, one of them ticked. `blocked` is whether a run, a load or a
    /// save is in the way.
    pub fn can_merge(&self, blocked: bool) -> bool {
        self.ticked_count() >= 1 && self.has_two_to_merge() && !blocked
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let last = self.rows().len().saturating_sub(1);
        self.cursor = (self.cursor as isize + delta).clamp(0, last as isize) as usize;
    }

    pub fn toggle(&mut self, index: usize) {
        let Some(ident) = self.rows().get(index).map(|r| r.ident()) else {
            return;
        };
        if !self.ticked.remove(&ident) {
            self.ticked.insert(ident);
        }
    }

    pub fn check_all(&mut self) {
        self.ticked = self.rows().iter().map(|r| r.ident()).collect();
    }

    pub fn uncheck_all(&mut self) {
        self.ticked.clear();
    }

    /// The list for `scope` is missing or was read for another scope.
    pub fn needs_load(&self, scope: &Scope) -> bool {
        match &self.loaded {
            None => true,
            Some(l) => l.scope != *scope,
        }
    }

    /// A list arrived: keep it, clamp the cursor, drop ticks of identities
    /// it no longer has and make the ticks a rule asked for.
    pub fn loaded_list(&mut self, list: IdentityList, scope: Scope) {
        let rows = &list.identities;
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
        let known: HashSet<Ident> = rows.iter().map(|r| r.ident()).collect();
        self.ticked.retain(|i| known.contains(i));
        let rules = std::mem::take(&mut self.select_rules);
        if !rules.is_empty() {
            for row in rows {
                if rules.iter().any(|r| r.matches(&row.ident())) {
                    self.ticked.insert(row.ident());
                }
            }
        }
        self.loaded = Some(Loaded { list, scope });
    }

    /// A merge was written: remember it for Undo (nothing when it added
    /// nothing) and clear the selection; the caller reads the list again.
    pub fn merged(&mut self, added: MailmapAdded) {
        self.done = (added.added > 0).then_some(added);
        self.ticked.clear();
        self.extras.clear();
    }

    /// Opens the "Merge into..." dialog on the ticked identities (the one
    /// with most commits first), then the offered ones. The caller has
    /// checked [`Self::can_merge`].
    pub fn open_pick(&mut self) {
        let mut candidates: Vec<Candidate> = self
            .rows()
            .iter()
            .filter(|r| self.ticked.contains(&r.ident()))
            .map(|r| Candidate {
                ident: r.ident(),
                commits: r.as_author,
            })
            .collect();
        candidates.sort_by_key(|c| std::cmp::Reverse(c.commits));
        for extra in &self.extras {
            if !candidates.iter().any(|c| c.ident == *extra) {
                candidates.push(Candidate {
                    ident: extra.clone(),
                    commits: 0,
                });
            }
        }
        self.pick = Some(MergePick {
            candidates,
            cursor: 0,
        });
    }

    pub fn close_pick(&mut self) {
        self.pick = None;
    }

    /// What candidate `index` being kept means: the canonical identity and
    /// the ones mapped to it. Closes the dialog.
    pub fn merge_plan(&mut self, index: usize) -> Option<(Ident, Vec<Ident>)> {
        let pick = self.pick.take()?;
        let canonical = pick.candidates.get(index)?.ident.clone();
        let from = pick
            .candidates
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, c)| c.ident.clone())
            .collect();
        Some((canonical, from))
    }
}

/// A rewrite that changes an author on commits already pushed: a `.mailmap`
/// would fix the display without the force push.
pub fn offer_matches(plan: &RewritePlan, rules: &[Rule]) -> bool {
    let pushed = plan
        .refs
        .iter()
        .any(|r| matches!(r.pushed, PushState::OnRemote { .. }));
    if !pushed {
        return false;
    }
    rules.iter().enumerate().any(|(i, rule)| {
        rule.enabled
            && matches!(&rule.kind, RuleKind::Identity(_))
            && plan.per_rule.iter().any(|c| c.rule == i && c.commits > 0)
    })
}

/// "Use .mailmap instead": what the enabled identity rules match (ticked when
/// the list arrives) and the identities they would set (offered as the one to
/// keep).
pub fn mailmap_selection(rules: &[Rule]) -> (Vec<CompiledMatch>, Vec<Ident>) {
    let mut matches = Vec::new();
    let mut extras = Vec::new();
    for rule in rules {
        if !rule.enabled {
            continue;
        }
        let RuleKind::Identity(r) = &rule.kind else {
            continue;
        };
        if let Ok(m) = CompiledMatch::new(&r.when) {
            matches.push(m);
        }
        if let (Some(name), Some(email)) = (&r.set.name, &r.set.email) {
            let ident = Ident::new(name, email);
            if !extras.contains(&ident) {
                extras.push(ident);
            }
        }
    }
    (matches, extras)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_shows_with_or_without_a_name() {
        assert_eq!(show(&Ident::new("Ada", "ada@x.org")), "Ada <ada@x.org>");
        assert_eq!(show(&Ident::new("", "ada@x.org")), "<ada@x.org>");
    }

    #[test]
    fn nothing_to_merge_without_a_list() {
        let list = IdentitiesList::default();
        assert!(!list.can_merge(false));
        assert!(!list.has_two_to_merge());
        assert!(list.needs_load(&Scope::default()));
    }

    #[test]
    fn extras_alone_do_not_enable_the_merge() {
        let mut list = IdentitiesList::default();
        list.extras.push(Ident::new("A", "a@x"));
        list.extras.push(Ident::new("B", "b@x"));
        assert!(list.has_two_to_merge());
        assert!(!list.can_merge(false), "nothing is ticked");
    }

    #[test]
    fn merge_plan_maps_the_others_to_the_kept_one() {
        let mut list = IdentitiesList::default();
        let (a, b, c) = (
            Ident::new("A", "a@x"),
            Ident::new("B", "b@x"),
            Ident::new("C", "c@x"),
        );
        let cand = |ident: &Ident, commits| Candidate {
            ident: ident.clone(),
            commits,
        };
        list.pick = Some(MergePick {
            candidates: vec![cand(&a, 3), cand(&b, 2), cand(&c, 0)],
            cursor: 0,
        });
        let (canonical, from) = list.merge_plan(1).unwrap();
        assert_eq!(canonical, b);
        assert_eq!(from, vec![a, c]);
        assert!(list.pick.is_none());
        assert!(list.merge_plan(0).is_none());
    }
}
