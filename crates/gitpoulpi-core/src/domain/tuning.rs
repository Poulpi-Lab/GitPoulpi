//! Repository tuning: git's commit-graph file and the file system monitor /
//! untracked cache settings (`core.fsmonitor`, `core.untrackedCache`).

use serde::{Deserialize, Serialize};

/// What one commit-graph maintenance pass
/// ([`crate::GitBackend::maintain_commit_graph`]) did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitGraphOutcome {
    /// The file already lists every branch tip: nothing was written.
    Fresh,
    /// The file was missing or stale and was written.
    Written,
    /// `core.commitGraph` is `false` for this repository: git refuses to
    /// write the file, and nothing was written.
    Disabled,
    /// Another commit-graph write holds git's lock (a `git gc`, a fetch
    /// with `fetch.writeCommitGraph`): left to it.
    Busy,
}

/// The state of the repository's commit-graph file
/// (`objects/info/commit-graph`, the single-file form both git and libgit2
/// read).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitGraphState {
    /// No single-file commit-graph (a split chain alone counts as missing:
    /// libgit2 does not read it).
    Missing,
    /// The file exists but a branch tip is not in it (new commits since).
    Stale,
    /// Every branch tip is in the file.
    Fresh,
    /// The file or the refs could not be read here (a reftable repository,
    /// an unreadable file): only a write can tell.
    Unknown,
}

/// What the repository Settings page shows about tuning: whether git can
/// run its own file system monitor, how many files the index tracks (the
/// "large repository" hint) and the commit-graph's state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoTuning {
    /// git reports `feature: fsmonitor--daemon` in `git version
    /// --build-options` (git 2.36 or later on Windows and macOS; Linux
    /// builds that include it): `core.fsmonitor = true` uses it.
    pub fsmonitor_builtin: bool,
    /// Entries in the index (`None`: no index, or one this reader cannot
    /// read).
    pub index_entries: Option<u64>,
    pub commit_graph: CommitGraphState,
}

/// From how many tracked files the Settings page suggests the file system
/// monitor and the untracked cache (see `docs/developer/perf-budgets.md`,
/// "Repository tuning": below it a plain status is already quick).
pub const LARGE_REPO_INDEX_ENTRIES: u64 = 10_000;

impl RepoTuning {
    /// The index tracks at least [`LARGE_REPO_INDEX_ENTRIES`] files.
    pub fn is_large(&self) -> bool {
        self.index_entries
            .is_some_and(|n| n >= LARGE_REPO_INDEX_ENTRIES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_large_from_the_threshold_on() {
        let t = |n| RepoTuning {
            fsmonitor_builtin: true,
            index_entries: n,
            commit_graph: CommitGraphState::Fresh,
        };
        assert!(!t(None).is_large());
        assert!(!t(Some(LARGE_REPO_INDEX_ENTRIES - 1)).is_large());
        assert!(t(Some(LARGE_REPO_INDEX_ENTRIES)).is_large());
    }
}
