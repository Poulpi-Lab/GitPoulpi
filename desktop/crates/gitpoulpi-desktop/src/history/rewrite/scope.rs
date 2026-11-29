//! The workbench's scope and its protected branches: `gitpoulpi_app::rewrite_scope`'s rules. What is kept
//! here is the part the desktop has a control for: the current branch, every local branch and the Log's
//! selection (the shared module also offers a ref list and a range this window has no picker for).

pub use gitpoulpi_app::rewrite_scope::{
    check_all_protected, protected_entries, set_kind, set_since, since, toggle_protected,
    toggle_tags, uncheck_all_protected, ProtectedEntry, ScopeContext, ScopeKind,
};
use gitpoulpi_core::domain::rewrite::{Recipe, Scope};
use gitpoulpi_app::rewrite_scope as shared;

/// The scope kinds the desktop has a control for.
const OFFERED: [ScopeKind; 3] = [
    ScopeKind::CurrentBranch,
    ScopeKind::AllLocal,
    ScopeKind::Selection,
];

/// The kinds that can be chosen now: the shared rule, limited to the ones with a control here.
pub fn kinds_offered(ctx: &ScopeContext, recipe: &Recipe) -> Vec<ScopeKind> {
    shared::kinds_offered(ctx, recipe)
        .into_iter()
        .filter(|k| OFFERED.contains(k))
        .collect()
}

/// The kind of `scope`, `None` for one a recipe loaded from a file may carry but this window cannot show.
pub fn kind_of(scope: &Scope) -> Option<ScopeKind> {
    Some(ScopeKind::of(scope)).filter(|k| OFFERED.contains(k))
}
