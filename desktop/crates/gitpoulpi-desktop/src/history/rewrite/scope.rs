//! The workbench's scope and its protected branches, over the recipe's own `scope` and `scope_options`.
//!
//! The terminal UI keeps the same rules private to its `rewrite_view::scope` (an extraction request for
//! `main`); what the desktop offers is the part it has a control for: the current branch (optionally only
//! the commits after one), every local branch and tag, the Log's selection, and the ticked protected
//! branches of the preview.

use gitpoulpi_core::domain::rewrite::{
    PushState, Recipe, RefChange, RewritePlan, RewriteWarning, Scope,
};
use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::{msg::rewrite_view as t, M};

/// What the scope can be built from, read when the workbench opens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeContext {
    /// The Log's multi-selection (empty when none).
    pub selection: Vec<Oid>,
    /// The commit "From the selected commit to HEAD" starts after (its first parent).
    pub since: Option<Oid>,
    /// Start on the Log's selection instead of the current branch.
    pub use_selection: bool,
}

/// The kinds of scope the desktop offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    CurrentBranch,
    AllLocal,
    Selection,
}

impl ScopeKind {
    pub const ALL: [ScopeKind; 3] = [
        ScopeKind::CurrentBranch,
        ScopeKind::AllLocal,
        ScopeKind::Selection,
    ];

    pub const fn label(self) -> M {
        match self {
            ScopeKind::CurrentBranch => t::S_CURRENT_BRANCH,
            ScopeKind::AllLocal => t::S_ALL_LOCAL,
            ScopeKind::Selection => t::S_SELECTION,
        }
    }

    pub fn of(scope: &Scope) -> Option<Self> {
        match scope {
            Scope::CurrentBranch { .. } => Some(ScopeKind::CurrentBranch),
            Scope::AllLocal => Some(ScopeKind::AllLocal),
            Scope::Selection { .. } => Some(ScopeKind::Selection),
            // A recipe loaded from a file may carry a scope the desktop has no control for.
            Scope::Refs { .. } | Scope::Range { .. } => None,
        }
    }
}

/// The kinds that can be chosen now: a selection needs a Log selection (or being the scope already).
pub fn kinds_offered(ctx: &ScopeContext, recipe: &Recipe) -> Vec<ScopeKind> {
    ScopeKind::ALL
        .into_iter()
        .filter(|k| {
            *k != ScopeKind::Selection
                || !ctx.selection.is_empty()
                || ScopeKind::of(&recipe.scope) == Some(*k)
        })
        .collect()
}

/// Switches the scope to `kind`; `false` when it cannot be built (a selection with nothing selected).
pub fn set_kind(recipe: &mut Recipe, ctx: &ScopeContext, kind: ScopeKind) -> bool {
    if ScopeKind::of(&recipe.scope) == Some(kind) {
        return true;
    }
    recipe.scope = match kind {
        ScopeKind::CurrentBranch => Scope::CurrentBranch { since: None },
        ScopeKind::AllLocal => Scope::AllLocal,
        ScopeKind::Selection => {
            if ctx.selection.is_empty() {
                return false;
            }
            Scope::Selection {
                commits: ctx.selection.clone(),
            }
        }
    };
    true
}

/// Limits the current branch to the commits after `since` (or lifts the limit); `false` for other scopes.
pub fn set_since(recipe: &mut Recipe, since: Option<Oid>) -> bool {
    match &mut recipe.scope {
        Scope::CurrentBranch { since: s } => {
            *s = since;
            true
        }
        _ => false,
    }
}

pub fn since(recipe: &Recipe) -> Option<Oid> {
    match &recipe.scope {
        Scope::CurrentBranch { since } => *since,
        _ => None,
    }
}

/// Moves tags that point at rewritten commits, or leaves them.
pub fn toggle_tags(recipe: &mut Recipe) {
    recipe.scope_options.include_tags = !recipe.scope_options.include_tags;
}

// ---- protected branches ---------------------------------------------------------------------------

/// One protected branch the preview met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedEntry {
    /// The full ref name (`refs/heads/main`).
    pub name: String,
    /// Ticked: the run rewrites it.
    pub included: bool,
    /// It is already on a remote (a force push follows).
    pub pushed: bool,
}

fn short(name: &str) -> &str {
    name.strip_prefix("refs/heads/").unwrap_or(name)
}

fn is_included(recipe: &Recipe, name: &str) -> bool {
    recipe
        .scope_options
        .include_protected
        .iter()
        .any(|n| n == name || n == short(name))
}

fn pushed(change: &RefChange) -> bool {
    matches!(change.pushed, PushState::OnRemote { .. })
}

/// The protected branches of a preview, ticked as the recipe says: the ones the plan moves and the ones it
/// reported leaving out. Sorted by name.
pub fn protected_entries(recipe: &Recipe, plan: &RewritePlan) -> Vec<ProtectedEntry> {
    let mut out: Vec<ProtectedEntry> = plan
        .refs
        .iter()
        .filter(|r| r.protected)
        .map(|r| ProtectedEntry {
            name: r.name.clone(),
            included: is_included(recipe, &r.name),
            pushed: pushed(r),
        })
        .collect();
    for warning in &plan.warnings {
        if let RewriteWarning::ProtectedExcluded { refs } = warning {
            for name in refs {
                if !out.iter().any(|e| &e.name == name) {
                    out.push(ProtectedEntry {
                        name: name.clone(),
                        included: is_included(recipe, name),
                        pushed: true,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Ticks or unticks one protected branch.
pub fn toggle_protected(recipe: &mut Recipe, name: &str) {
    let list = &mut recipe.scope_options.include_protected;
    let before = list.len();
    list.retain(|n| n != name && n != short(name));
    if list.len() == before {
        list.push(name.to_string());
    }
}

/// "Check all": every protected branch of the plan is included. `true` when the recipe changed.
pub fn check_all_protected(recipe: &mut Recipe, plan: &RewritePlan) -> bool {
    let all: Vec<String> = protected_entries(recipe, plan)
        .into_iter()
        .map(|e| e.name)
        .collect();
    let list = &mut recipe.scope_options.include_protected;
    let before = list.clone();
    for name in all {
        if !list.iter().any(|n| *n == name || n == short(&name)) {
            list.push(name);
        }
    }
    *list != before
}

/// "Uncheck all": every protected branch is left out again. `true` when the recipe changed.
pub fn uncheck_all_protected(recipe: &mut Recipe) -> bool {
    let had = !recipe.scope_options.include_protected.is_empty();
    recipe.scope_options.include_protected.clear();
    had
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::rewrite::{Counts, PlanDigest, Rule, RuleKind, RunId};

    fn recipe() -> Recipe {
        Recipe::new(
            "t",
            Scope::CurrentBranch { since: None },
            vec![Rule::new(RuleKind::CommitterFromAuthor)],
        )
    }

    fn change(name: &str, protected: bool) -> RefChange {
        RefChange {
            name: name.into(),
            old: Oid([1; 20]),
            new: Some(Oid([2; 20])),
            pushed: PushState::OnRemote {
                remote: "origin".into(),
                remote_oid: Oid([1; 20]),
                rewritten_on_remote: 1,
            },
            protected,
            included: false,
            checked_out_in: None,
        }
    }

    fn plan(refs: Vec<RefChange>, excluded: &[&str]) -> RewritePlan {
        RewritePlan {
            run: RunId("r".into()),
            digest: PlanDigest("d".into()),
            counts: Counts::default(),
            refs,
            warnings: vec![RewriteWarning::ProtectedExcluded {
                refs: excluded.iter().map(|s| s.to_string()).collect(),
            }],
            per_rule: Vec::new(),
            rows: Vec::new(),
        }
    }

    #[test]
    fn protected_branches_toggle_and_check_all_covers_the_excluded_ones() {
        let mut r = recipe();
        let p = plan(
            vec![
                change("refs/heads/main", true),
                change("refs/heads/dev", false),
            ],
            &["refs/heads/release"],
        );
        let names = |r: &Recipe| {
            protected_entries(r, &p)
                .into_iter()
                .map(|e| (e.name, e.included))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&r),
            [
                ("refs/heads/main".into(), false),
                ("refs/heads/release".into(), false)
            ]
        );
        toggle_protected(&mut r, "refs/heads/main");
        assert!(names(&r)[0].1);
        assert!(check_all_protected(&mut r, &p));
        assert!(names(&r).iter().all(|(_, on)| *on));
        assert!(uncheck_all_protected(&mut r));
        assert!(names(&r).iter().all(|(_, on)| !*on));
    }

    #[test]
    fn a_selection_scope_needs_a_selection() {
        let mut r = recipe();
        let none = ScopeContext::default();
        assert!(!set_kind(&mut r, &none, ScopeKind::Selection));
        let some = ScopeContext {
            selection: vec![Oid([3; 20])],
            ..ScopeContext::default()
        };
        assert!(kinds_offered(&some, &r).contains(&ScopeKind::Selection));
        assert!(set_kind(&mut r, &some, ScopeKind::Selection));
        assert!(!set_since(&mut r, Some(Oid([1; 20]))));
    }
}
