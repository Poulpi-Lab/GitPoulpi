//! Which refs are shown in advance right now (`general.optimistic_display`,
//! `gitpoulpi_link::optimistic_refs`), as the terminal UI's `pending_refs`: their Log pills and Refs rows are
//! drawn as pending (italic, dimmed) until the real refs confirm them. Set by the panels that rebuild their
//! shown refs from the real ones ([`shown`]); read by the renderers.

use std::sync::Mutex;

use gitpoulpi_app::refs_tree::RefRowKind;
use gitpoulpi_core::domain::Ref;
use gitpoulpi_link::optimistic_refs::RefKey;

static PENDING: Mutex<Vec<RefKey>> = Mutex::new(Vec::new());

/// Replaces the pending set.
pub fn set(keys: Vec<RefKey>) {
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = keys;
}

/// The refs to show: `real` with the ref actions the link shows in advance applied, and the pending set
/// updated. `real` itself when nothing is pending.
pub fn shown(backend: &crate::daemon::Backend, real: &[Ref]) -> Vec<Ref> {
    match backend.with_link(|link| link.pending_refs_view(real)) {
        Some((shown, keys)) => {
            set(keys);
            shown
        }
        None => {
            set(Vec::new());
            real.to_vec()
        }
    }
}

/// Whether a ref of `kind` named `name` is pending. A remote pill carries the branch name only: any
/// remote's branch of that name counts. A combined local+remote pill is pending when either half is.
pub fn is_pending(kind: RefRowKind, name: &str, combined_remote: bool) -> bool {
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    pending.iter().any(|key| match (key, kind) {
        (RefKey::Local(n), RefRowKind::Local) => n == name,
        (RefKey::Tag(n), RefRowKind::Tag) => n == name,
        (RefKey::Remote { name: n, .. }, RefRowKind::Remote) => n == name,
        (RefKey::Remote { name: n, .. }, RefRowKind::Local) => combined_remote && n == name,
        _ => false,
    })
}

/// [`is_pending`] for a Refs row, which knows the full short name (`origin/feature` for a remote branch).
pub fn is_pending_full(kind: RefRowKind, full_name: &str) -> bool {
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    pending.iter().any(|key| match (key, kind) {
        (RefKey::Local(n), RefRowKind::Local) | (RefKey::Tag(n), RefRowKind::Tag) => n == full_name,
        (RefKey::Remote { .. }, RefRowKind::Remote) => key.label() == full_name,
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pending_key_marks_its_pill_and_row_only() {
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
        assert!(is_pending(RefRowKind::Local, "zz-pending-old", true));
        assert!(is_pending_full(RefRowKind::Remote, "origin/zz-pending-old"));
        assert!(!is_pending_full(RefRowKind::Remote, "zz-pending-old"));
        set(Vec::new());
        assert!(!is_pending(RefRowKind::Local, "zz-pending-probe", false));
    }
}
