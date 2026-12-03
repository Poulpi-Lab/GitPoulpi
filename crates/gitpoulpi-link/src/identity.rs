//! Who each repository signs in as, when its SSH & credentials profile is not
//! all default: the line a push menu shows and the Activity Log appends to the
//! entries of fetch, pull and push, shared by every frontend.
//!
//! The daemon puts the typed [`ActiveIdentity`] in the `Status` payload (from
//! its private file and the integrations' git over HTTPS default); a frontend
//! keeps the last one per repository in an [`Identities`] when a refresh
//! lands, so its worker threads and its render pass only read a map. Nothing
//! here reads a file or runs a process.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{ActiveIdentity, IdentityVia};
use gitpoulpi_i18n::msg::repo_auth as t;

use crate::Action;

/// The identity of each repository whose profile is not all default, as the
/// last status said it.
#[derive(Debug, Clone, Default)]
pub struct Identities(HashMap<PathBuf, ActiveIdentity>);

impl Identities {
    /// Remembers the identity of `repo` as the last status said it (`None`:
    /// everything default).
    pub fn note(&mut self, repo: &Path, identity: Option<&ActiveIdentity>) {
        match identity {
            Some(id) => {
                self.0.insert(repo.to_path_buf(), id.clone());
            }
            None => {
                self.0.remove(repo);
            }
        }
    }

    /// The identity of `repo`, when its profile is not all default.
    pub fn get(&self, repo: &Path) -> Option<ActiveIdentity> {
        self.0.get(repo).cloned()
    }

    /// The line for `repo`, when there is one.
    pub fn line_for(&self, repo: &Path) -> Option<String> {
        self.0.get(repo).map(text).filter(|s| !s.is_empty())
    }
}

/// "Signs in as: github-corp (token)" (", integration default" inside the
/// brackets when no repository setting chose the account) / "SSH key:
/// work_ed25519" / both joined.
pub fn text(identity: &ActiveIdentity) -> String {
    let https = identity.https.as_ref().map(|h| match h.via {
        IdentityVia::Token if h.integration_default => t::identity_token_default(&h.name),
        IdentityVia::Token => t::identity_token(&h.name),
        IdentityVia::Username => t::identity_user(&h.name),
        IdentityVia::CredentialHelper => t::IDENTITY_HELPER.get().to_string(),
        IdentityVia::TokenCommand => t::IDENTITY_COMMAND.get().to_string(),
        IdentityVia::HelpersIgnored => t::IDENTITY_IGNORED.get().to_string(),
    });
    let ssh = identity.ssh.as_ref().map(|s| {
        if s.of_account {
            t::identity_ssh_account(&s.name)
        } else {
            t::identity_ssh(&s.name)
        }
    });
    match (https, ssh) {
        (Some(h), Some(s)) => t::identity_both(h, s),
        (Some(line), None) | (None, Some(line)) => line,
        (None, None) => String::new(),
    }
}

/// Whether `action` is a fetch, pull or push: the operations that sign in.
pub fn uses_network(action: &Action) -> bool {
    let action = match action {
        Action::AutoStashed(inner) | Action::AllowSensitive(inner) => inner,
        other => other,
    };
    matches!(
        action,
        Action::Fetch(_)
            | Action::FetchAll
            | Action::Pull(_)
            | Action::PullAllBranches(_)
            | Action::Push { .. }
            | Action::PushForReview { .. }
            | Action::PullThenPush { .. }
            | Action::FetchThenForcePush { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{HttpsIdentity, PullOptions, SshIdentity};

    fn account(integration_default: bool) -> ActiveIdentity {
        ActiveIdentity {
            https: Some(HttpsIdentity {
                via: IdentityVia::Token,
                name: "work".into(),
                integration_default,
            }),
            ..ActiveIdentity::default()
        }
    }

    #[test]
    fn the_line_says_whether_the_account_is_the_integration_default() {
        assert_eq!(text(&account(false)), "Signs in as: work (token)");
        assert_eq!(
            text(&account(true)),
            "Signs in as: work (token, integration default)"
        );
        let both = ActiveIdentity {
            ssh: Some(SshIdentity {
                name: "id_work".into(),
                of_account: false,
            }),
            ..account(false)
        };
        assert_eq!(text(&both), "Signs in as: work (token); SSH key: id_work");
        assert_eq!(text(&ActiveIdentity::default()), "");
    }

    #[test]
    fn the_memory_keeps_one_identity_per_repository() {
        let mut ids = Identities::default();
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        assert_eq!(ids.line_for(a), None);
        ids.note(a, Some(&account(true)));
        assert_eq!(
            ids.line_for(a).as_deref(),
            Some("Signs in as: work (token, integration default)")
        );
        assert_eq!(ids.line_for(b), None);
        // A profile with nothing to say gives no line.
        ids.note(b, Some(&ActiveIdentity::default()));
        assert_eq!(ids.line_for(b), None);
        assert!(ids.get(b).is_some());
        ids.note(a, None);
        assert_eq!(ids.line_for(a), None, "back to default: no line");
    }

    #[test]
    fn only_fetch_pull_and_push_sign_in() {
        assert!(uses_network(&Action::FetchAll));
        assert!(uses_network(&Action::Pull(PullOptions::default())));
        assert!(uses_network(&Action::AutoStashed(Box::new(Action::Pull(
            PullOptions::default()
        )))));
        assert!(!uses_network(&Action::StageAll));
    }
}
