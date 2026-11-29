//! The purge screen's model and wording, frontend-neutral: what a blocker row
//! says and can do, the host steps and their link, the job's phase names and
//! the journal entries' lines. The screen itself (rows, buttons, requests)
//! stays in the frontend.

use gitpoulpi_core::domain::rewrite::{
    HostKind, HostStep, PurgeBlocker, PurgeBlockerKind, PurgeEntryInfo, PurgeStep,
};
use gitpoulpi_i18n::msg::rewrite_purge as p;
use gitpoulpi_i18n::M;

/// What a blocker row can do about the blocker itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Fetch the remotes: the remote-tracking refs move to the new history.
    Fetch,
    /// Drop stash `.0` (after a confirmation).
    Drop(u32),
    /// Nothing the screen can do: the name can be copied.
    None,
}

/// The fix a blocker offers.
pub fn fix_of(blocker: &PurgeBlocker) -> Fix {
    match blocker.kind {
        PurgeBlockerKind::RemoteTracking => Fix::Fetch,
        PurgeBlockerKind::Stash => stash_index(&blocker.name).map_or(Fix::None, Fix::Drop),
        _ => Fix::None,
    }
}

/// `stash@{3}` -> 3.
fn stash_index(name: &str) -> Option<u32> {
    name.strip_prefix("stash@{")?
        .strip_suffix('}')?
        .parse()
        .ok()
}

/// What a blocker row says.
pub fn blocker_text(b: &PurgeBlocker) -> String {
    match b.kind {
        PurgeBlockerKind::Branch => p::blocker_branch(&b.name),
        PurgeBlockerKind::Tag => p::blocker_tag(&b.name),
        PurgeBlockerKind::RemoteTracking => p::blocker_remote_tracking(&b.name),
        PurgeBlockerKind::Stash => p::blocker_stash(&b.name),
        PurgeBlockerKind::Worktree => p::blocker_worktree(&b.name),
        PurgeBlockerKind::UndoPin => p::blocker_undo_pin(&b.name),
        PurgeBlockerKind::Notes => p::blocker_notes(&b.name),
        PurgeBlockerKind::Replace => p::blocker_replace(&b.name),
        PurgeBlockerKind::Other => p::blocker_other(&b.name),
    }
}

/// A host's name.
pub fn host_name(host: HostKind) -> M {
    match host {
        HostKind::GitHub => p::HOST_GITHUB,
        HostKind::GitLab => p::HOST_GITLAB,
        HostKind::AzureDevOps => p::HOST_AZURE_DEVOPS,
        HostKind::Bitbucket => p::HOST_BITBUCKET,
        HostKind::Other => p::HOST_OTHER,
    }
}

/// One step to take on a host, in the interface language.
pub fn host_step_text(step: HostStep) -> M {
    match step {
        HostStep::RotateSecret => p::HOST_ROTATE_SECRET,
        HostStep::PushRewritten => p::HOST_PUSH_REWRITTEN,
        HostStep::TellCollaborators => p::HOST_TELL_COLLABORATORS,
        HostStep::GithubSupport => p::HOST_GITHUB_SUPPORT,
        HostStep::GithubForks => p::HOST_GITHUB_FORKS,
        HostStep::GithubRecreate => p::HOST_GITHUB_RECREATE,
        HostStep::GitlabCleanup => p::HOST_GITLAB_CLEANUP,
        HostStep::GitlabExpire => p::HOST_GITLAB_EXPIRE,
        HostStep::GitlabRecreate => p::HOST_GITLAB_RECREATE,
        HostStep::AzureSupport => p::HOST_AZURE_SUPPORT,
        HostStep::AzureRecreate => p::HOST_AZURE_RECREATE,
        HostStep::BitbucketSupport => p::HOST_BITBUCKET_SUPPORT,
        HostStep::BitbucketForks => p::HOST_BITBUCKET_FORKS,
        HostStep::BitbucketRecreate => p::HOST_BITBUCKET_RECREATE,
        HostStep::ServerGc => p::HOST_SERVER_GC,
    }
}

/// The first link of a host's steps (the English text is the one that
/// names the address; every translation keeps it).
pub fn host_link(steps: &[HostStep]) -> Option<String> {
    steps.iter().find_map(|s| {
        let text = s.text();
        let at = text.find("https://")?;
        let link: String = text[at..]
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != ')')
            .collect();
        Some(link.trim_end_matches(['.', ',', ';']).to_string())
    })
}

/// The job's phase name in the interface language.
pub fn step_text(phase: &str) -> String {
    let steps = [
        (PurgeStep::Checking, p::STEP_CHECKING),
        (PurgeStep::Pins, p::STEP_PINS),
        (PurgeStep::Reflogs, p::STEP_REFLOGS),
        (PurgeStep::Collecting, p::STEP_COLLECTING),
        (PurgeStep::Verifying, p::STEP_VERIFYING),
    ];
    steps
        .iter()
        .find(|(s, _)| s.name() == phase)
        .map_or_else(|| phase.to_string(), |(_, m)| m.get().to_string())
}

/// A journal entry's line: a rewrite, or one that loses its undo along with it.
pub fn entry_line(e: &PurgeEntryInfo) -> String {
    if e.rewrite {
        p::entry_rewrite(e.id, &e.label)
    } else {
        p::entry_also(e.id, &e.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocker(kind: PurgeBlockerKind, name: &str) -> PurgeBlocker {
        PurgeBlocker {
            kind,
            name: name.into(),
            commits: 0,
        }
    }

    #[test]
    fn a_blocker_offers_the_fix_that_fits() {
        assert_eq!(
            fix_of(&blocker(PurgeBlockerKind::RemoteTracking, "x")),
            Fix::Fetch
        );
        assert_eq!(
            fix_of(&blocker(PurgeBlockerKind::Stash, "stash@{4}")),
            Fix::Drop(4)
        );
        assert_eq!(
            fix_of(&blocker(PurgeBlockerKind::Stash, "weird")),
            Fix::None
        );
        assert_eq!(fix_of(&blocker(PurgeBlockerKind::Tag, "v1")), Fix::None);
    }

    #[test]
    fn an_unknown_phase_shows_as_it_is() {
        assert_eq!(step_text("mystery"), "mystery");
    }
}
