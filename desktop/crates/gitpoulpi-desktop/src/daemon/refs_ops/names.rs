//! The name rules of a new branch or tag, a rename and an upstream.

use gitpoulpi_core::domain::{Ref, RefKind};
use gitpoulpi_i18n::msg;

pub use gitpoulpi_app::ref_rules::{validate_new_ref, NewRef};

/// [`validate_new_ref`] for a rename: the branch's own old name is not taken by itself.
pub fn validate_rename(old: &str, raw: &str, refs: &[Ref]) -> Result<String, String> {
    validate_new_ref(
        NewRef::Branch,
        raw,
        &gitpoulpi_app::ref_rules::refs_without_branch(refs, old),
    )
}

/// The upstream typed in the Set upstream form: empty unsets it, otherwise it must be a remote-tracking
/// branch the repository has (`origin/main`).
pub fn validate_upstream(raw: &str, refs: &[Ref]) -> Result<Option<String>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let known = refs.iter().any(|r| match &r.kind {
        RefKind::RemoteBranch { remote, name } => format!("{remote}/{name}") == raw,
        _ => false,
    });
    if known {
        Ok(Some(raw.to_string()))
    } else {
        Err(msg::git_actions::no_remote_branch(raw))
    }
}
