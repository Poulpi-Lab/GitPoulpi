//! The workbench's scope and its protected branches: `gitpoulpi_app::rewrite_scope`'s rules, the kinds the
//! terminal UI's Scope dropdown offers (current branch, every local branch, chosen branches and tags, the
//! Log's selection, a range a loaded recipe carries).

use gitpoulpi_app::rewrite_scope as shared;
pub use gitpoulpi_app::rewrite_scope::{
    check_all_protected, counts, protected_entries, ref_choices, set_kind, set_since, since,
    toggle_protected, toggle_ref, toggle_tags, uncheck_all_protected, ProtectedEntry, RefChoice,
    ScopeContext, ScopeKind,
};
use gitpoulpi_core::domain::rewrite::{Recipe, Scope};

/// The kinds that can be chosen now: the shared rule, the terminal UI's dropdown lists the same.
pub fn kinds_offered(ctx: &ScopeContext, recipe: &Recipe) -> Vec<ScopeKind> {
    shared::kinds_offered(ctx, recipe)
}

/// The kind of `scope`.
pub fn kind_of(scope: &Scope) -> Option<ScopeKind> {
    Some(ScopeKind::of(scope))
}
