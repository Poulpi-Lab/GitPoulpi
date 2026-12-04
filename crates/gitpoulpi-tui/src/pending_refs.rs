//! Which refs are shown in advance right now (`general.optimistic_display`,
//! `gitpoulpi_link::optimistic_refs`): their pills and sidebar rows are drawn
//! as pending (italic, dimmed) until the real refs confirm them. Set by the
//! window that rebuilds its shown refs (`reapply_pending_refs`); read by the
//! renderers, which have no window at hand.

use std::sync::Mutex;

use gitpoulpi_app::refs_tree::RefRowKind;
use gitpoulpi_link::optimistic_refs::RefKey;

static PENDING: Mutex<Vec<RefKey>> = Mutex::new(Vec::new());

/// Replaces the pending set.
pub(crate) fn set(keys: Vec<RefKey>) {
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = keys;
}

/// Whether a ref of `kind` named `name` is pending. A remote pill carries
/// the branch name only: any remote's branch of that name counts. A
/// combined local+remote pill is pending when either half is.
pub(crate) fn is_pending(kind: RefRowKind, name: &str, combined_remote: bool) -> bool {
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if pending.is_empty() {
        return false;
    }
    pending.iter().any(|key| match (key, kind) {
        (RefKey::Local(n), RefRowKind::Local) => n == name,
        (RefKey::Tag(n), RefRowKind::Tag) => n == name,
        (RefKey::Remote { name: n, .. }, RefRowKind::Remote) => n == name,
        (RefKey::Remote { name: n, .. }, RefRowKind::Local) => combined_remote && n == name,
        _ => false,
    })
}

/// [`is_pending`] for a Refs sidebar row, which knows the full short name
/// (`origin/feature` for a remote branch).
pub(crate) fn is_pending_full(kind: RefRowKind, full_name: &str) -> bool {
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    pending.iter().any(|key| match (key, kind) {
        (RefKey::Local(n), RefRowKind::Local) | (RefKey::Tag(n), RefRowKind::Tag) => n == full_name,
        (RefKey::Remote { .. }, RefRowKind::Remote) => key.label() == full_name,
        _ => false,
    })
}

/// The style a pending pill or row adds to its own.
pub(crate) fn style(base: ratatui::style::Style) -> ratatui::style::Style {
    base.add_modifier(ratatui::style::Modifier::ITALIC | ratatui::style::Modifier::DIM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_key_marks_its_pill_only() {
        set(vec![
            RefKey::Local("zz-pending-probe".into()),
            RefKey::Remote {
                remote: "origin".into(),
                name: "zz-pending-old".into(),
            },
        ]);
        assert!(is_pending(RefRowKind::Local, "zz-pending-probe", false));
        assert!(!is_pending(RefRowKind::Local, "zz-pending-other", false));
        assert!(!is_pending(RefRowKind::Tag, "zz-pending-probe", false));
        assert!(is_pending(RefRowKind::Remote, "zz-pending-old", false));
        assert!(
            is_pending(RefRowKind::Local, "zz-pending-old", true),
            "combined pill"
        );
        set(Vec::new());
        assert!(!is_pending(RefRowKind::Local, "zz-pending-probe", false));
    }
}
