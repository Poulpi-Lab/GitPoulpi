//! The repository's own sequences (`.gitpoulpi/sequences.toml`) as a frontend
//! follows them: what the active repository's file holds, whether the user
//! trusted exactly that, and the notice asking when not.
//!
//! The file can come from other people, so it is read through
//! `gitpoulpi_session::inspect_repo_sequences`: the sequences and the hash
//! they were judged by come from one read. Only a trusted file is offered
//! (palette rows, shortcuts, runs); an untrusted or changed one only raises
//! the notice, whose review lists every step before anything is trusted. The
//! trust record is `RepoState::trusted_sequences`, written here and nowhere an
//! agent can reach.
//!
//! [`RepoSequenceWatch`] holds no global state: a frontend owns one (the
//! terminal keeps one per process), calls [`RepoSequenceWatch::sync`] once a
//! frame with its repository's root (two file stamps, a re-read only when one
//! moved) and tells its own registry after a re-read.

use gitpoulpi_config::sequences::SequenceDef;
use gitpoulpi_session::{inspect_repo_sequences, RepoSequences, RepoState, SequencesTrust};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

type Stamp = [Option<(SystemTime, u64)>; 2];

/// What the watch knows about the active repository's file.
struct Entry {
    root: PathBuf,
    stamp: Stamp,
    seen: RepoSequences,
    /// The hash the user chose to ignore for this session.
    ignored: Option<String>,
}

/// What the notice says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// How many sequences the file defines.
    pub count: usize,
    /// Trusted once and changed since.
    pub changed: bool,
}

/// Where a repository's state file lives (the trust record is in it).
pub type StateFile = fn(&Path) -> PathBuf;

/// The active repository's sequences file, as a frontend last read it.
pub struct RepoSequenceWatch {
    state_file: StateFile,
    repo: Option<Entry>,
}

fn stamp_of(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn read(root: &Path, state_file: StateFile) -> RepoSequences {
    let state = RepoState::load(&state_file(root)).unwrap_or_default();
    inspect_repo_sequences(root, &state)
}

/// The trusted sequences of `root` read from disk right now (what a run
/// starts from: what runs is what is trusted at that moment).
pub fn fresh_trusted(root: &Path, state_file: StateFile) -> Vec<SequenceDef> {
    read(root, state_file).trusted().to_vec()
}

/// Whether the user's own edit of the file may count as trusted: it was
/// trusted, or there was nothing to trust, before they wrote. A file other
/// people wrote and nobody trusted stays untrusted whatever the user adds to
/// it.
pub fn trusted_before_edit(root: &Path, state_file: StateFile) -> bool {
    matches!(
        read(root, state_file).trust,
        SequencesTrust::Trusted | SequencesTrust::None
    )
}

impl RepoSequenceWatch {
    pub const fn new(state_file: StateFile) -> Self {
        RepoSequenceWatch {
            state_file,
            repo: None,
        }
    }

    fn stamps(&self, root: &Path) -> Stamp {
        [
            stamp_of(&gitpoulpi_config::sequences::repo_file(root)),
            stamp_of(&(self.state_file)(root)),
        ]
    }

    /// Once a frame: follows `root` and its file. Cheap (two `stat`s) unless
    /// something moved. `true` when it re-read (the registry must follow).
    pub fn sync(&mut self, root: &Path) -> bool {
        let now = self.stamps(root);
        let moved = self
            .repo
            .as_ref()
            .is_none_or(|e| e.root != root || e.stamp != now);
        if moved {
            self.load(root);
        }
        moved
    }

    /// Re-reads the file for `root` now. An "ignore" holds only while the file
    /// stays what it was when the user ignored it.
    pub fn load(&mut self, root: &Path) {
        let seen = read(root, self.state_file);
        let stamp = self.stamps(root);
        let ignored = self
            .repo
            .take()
            .filter(|e| e.root == root)
            .and_then(|e| e.ignored)
            .filter(|h| *h == seen.hash);
        self.repo = Some(Entry {
            root: root.to_path_buf(),
            stamp,
            seen,
            ignored,
        });
    }

    /// The repository sequences that may be offered: the file's, when trusted.
    pub fn trusted_defs(&self) -> Vec<SequenceDef> {
        self.repo
            .as_ref()
            .map(|e| e.seen.trusted().to_vec())
            .unwrap_or_default()
    }

    /// The question to ask, when there is one for the active repository.
    pub fn notice(&self) -> Option<Notice> {
        let e = self.repo.as_ref()?;
        if !e.seen.needs_answer() || e.ignored.as_deref() == Some(e.seen.hash.as_str()) {
            return None;
        }
        Some(Self::notice_of(e))
    }

    /// The file waits for an answer (ignored or not): what the palette
    /// commands need.
    pub fn pending(&self) -> Option<Notice> {
        let e = self.repo.as_ref()?;
        e.seen.needs_answer().then(|| Self::notice_of(e))
    }

    fn notice_of(e: &Entry) -> Notice {
        Notice {
            count: e.seen.defs.len(),
            changed: e.seen.trust == SequencesTrust::Changed,
        }
    }

    /// The file's sequences, for the review (trusted or not).
    pub fn reviewed(&self) -> Vec<SequenceDef> {
        self.repo
            .as_ref()
            .map(|e| e.seen.defs.clone())
            .unwrap_or_default()
    }

    /// The active repository's root, when the watch follows one.
    pub fn root(&self) -> Option<PathBuf> {
        self.repo.as_ref().map(|e| e.root.clone())
    }

    /// Hides the notice until the file changes.
    pub fn ignore(&mut self) {
        if let Some(e) = self.repo.as_mut() {
            e.ignored = Some(e.seen.hash.clone());
        }
    }

    /// Trusts the file as it is on disk now: the hash recorded is the one of
    /// the sequences just read, so what was reviewed is what is trusted.
    /// Returns the number of sequences trusted, or why it could not be saved.
    pub fn trust(&mut self) -> Result<usize, String> {
        let root = self.root().ok_or_else(|| "no repository".to_string())?;
        self.trust_at(&root)
    }

    /// [`trust`](Self::trust) for `root`.
    pub fn trust_at(&mut self, root: &Path) -> Result<usize, String> {
        let seen = read(root, self.state_file);
        if seen.defs.is_empty() {
            return Ok(0);
        }
        let path = (self.state_file)(root);
        let mut state = RepoState::load(&path).unwrap_or_default();
        state.trust_sequences(
            &seen.hash,
            seen.defs.iter().map(|d| d.id.clone()).collect(),
            gitpoulpi_session::now_seconds(),
        );
        state.save(&path).map_err(|e| e.to_string())?;
        self.load(root);
        Ok(seen.defs.len())
    }

    /// After the user wrote the file in Settings: trusts it again when it was
    /// trusted before the edit ([`trusted_before_edit`]).
    pub fn retrust_after_edit(&mut self, root: &Path, was_trusted: bool) {
        if was_trusted {
            let _ = self.trust_at(root);
        } else {
            self.load(root);
        }
    }

    /// The state file of `root`.
    pub fn state_file_of(&self, root: &Path) -> PathBuf {
        (self.state_file)(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_file(root: &Path) -> PathBuf {
        RepoState::path_for(root, ".gitpoulpi")
    }

    fn write(root: &Path, text: &str) {
        let file = gitpoulpi_config::sequences::repo_file(root);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    const ONE: &str = "[[sequences]]\nid = \"ship\"\nname = \"Ship it\"\n[[sequences.steps]]\nrun = \"stage_all\"\n";

    fn watch() -> RepoSequenceWatch {
        RepoSequenceWatch::new(state_file)
    }

    #[test]
    fn nothing_is_offered_until_trusted_and_the_notice_counts_them() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ONE);
        let mut w = watch();
        w.load(dir.path());
        assert!(w.trusted_defs().is_empty(), "never offered untrusted");
        assert_eq!(
            w.notice(),
            Some(Notice {
                count: 1,
                changed: false
            })
        );
        assert_eq!(w.trust(), Ok(1));
        assert_eq!(w.trusted_defs().len(), 1);
        assert_eq!(w.notice(), None);
    }

    #[test]
    fn a_change_asks_again_and_ignore_lasts_until_the_next_change() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ONE);
        let mut w = watch();
        w.load(dir.path());
        w.trust().unwrap();
        write(dir.path(), &ONE.replace("stage_all", "push"));
        w.load(dir.path());
        assert!(w.trusted_defs().is_empty());
        assert_eq!(w.notice().map(|n| n.changed), Some(true));
        w.ignore();
        assert_eq!(w.notice(), None, "ignored");
        assert!(w.pending().is_some(), "still pending for the palette");
        write(dir.path(), &ONE.replace("stage_all", "fetch"));
        w.load(dir.path());
        assert!(w.notice().is_some(), "a newer change asks again");
    }

    #[test]
    fn an_own_edit_keeps_a_trusted_file_trusted_but_not_a_foreign_one() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ONE);
        let mut w = watch();
        w.load(dir.path());
        let was = trusted_before_edit(dir.path(), state_file);
        assert!(!was, "foreign and untrusted");
        write(dir.path(), &ONE.replace("Ship it", "Ship"));
        w.retrust_after_edit(dir.path(), was);
        assert!(w.trusted_defs().is_empty());
        w.trust().unwrap();
        let was = trusted_before_edit(dir.path(), state_file);
        assert!(was);
        write(dir.path(), &ONE.replace("stage_all", "push"));
        w.retrust_after_edit(dir.path(), was);
        assert_eq!(
            w.trusted_defs().len(),
            1,
            "the user's own edit stays trusted"
        );
        assert_eq!(fresh_trusted(dir.path(), state_file).len(), 1);
    }

    #[test]
    fn sync_rereads_only_when_a_stamp_moved() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ONE);
        let mut w = watch();
        assert!(w.sync(dir.path()), "first sight loads");
        assert!(!w.sync(dir.path()), "nothing moved");
        write(dir.path(), &format!("{ONE}\n# more\n"));
        assert!(w.sync(dir.path()), "the file changed");
    }
}
