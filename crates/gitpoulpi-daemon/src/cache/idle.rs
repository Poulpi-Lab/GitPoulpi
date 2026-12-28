//! The idle poll's other reads, answered from memory while nothing they
//! depend on changed.
//!
//! A window polls every 2 s. Besides `Log` and `Refs` (keyed by the ref
//! [`fingerprint`](super::fingerprint)), each poll asked for the status, the
//! stash list, the remotes, a few config values, the repository tuning, the
//! conflict entries and the operation state. Each of those opened the
//! repository (the repository's and the user's config files, `HEAD`, the pack
//! indexes) and the status read the whole index and every tree of `HEAD`:
//! about a hundred file reads and more than a megabyte per poll on this
//! repository, which a folder with on-access file scanning makes expensive.
//!
//! Now each of them is keyed by a stamp made of file times and sizes only
//! (no file is opened for its content):
//! * [`state_stamp`], for all of them: the ref fingerprint (`HEAD`,
//!   `packed-refs`, `config`, every loose ref), the git directory's own
//!   entries (`index`, `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `index.lock`...),
//!   the rebase and sequencer directories, the stash reflog (dropping
//!   `stash@{1}` leaves `refs/stash` alone), `info/` (excludes, sparse
//!   checkout), the commit-graph file, and the user's git config and
//!   ignore files;
//! * for `Status`, also [`worktree_stamp`]: every non-ignored directory of
//!   the working tree is listed and each file's time and size hashed (a
//!   directory listing gives them without opening the file), plus the files
//!   the push indicator's label comes from (`config.toml`, the private
//!   repository-auth file).
//!
//! An edit, a new or deleted file, a commit, a checkout, a stash, a merge
//! stopping on conflicts, made by anyone, changes one of these, and the next
//! poll reads again: as soon as today. Like the ref fingerprint, a stamp is
//! not trusted while any file in it changed within the racy window. A
//! submodule that is checked out is stamped the same way (its git directory
//! and its working tree, `ReadCache::tree_stamp`), since its own changes are
//! not in the parent's listing; the submodule list is keyed like the status.
//!
//! Not covered (shown at the next change of anything above): edits to the
//! system-wide git config and to files a config `include` names.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gitpoulpi_core::domain::OperationKind;

#[cfg(test)]
mod submodule_tests;
#[cfg(test)]
mod tests;

/// The reads answered from memory while their stamp holds.
pub fn is_idle_read(command: OperationKind) -> bool {
    matches!(
        command,
        OperationKind::Status
            | OperationKind::Stashes
            | OperationKind::Submodules
            | OperationKind::Remotes
            | OperationKind::SshCommand
            | OperationKind::RepoConfig
            | OperationKind::RepoTuning
            | OperationKind::ConflictEntries
            | OperationKind::OperationState
    )
}

/// The reads that also depend on the working tree (and on the checked-out
/// submodules'): the status and the submodule list, which is each
/// submodule's own status.
pub fn reads_working_tree(command: OperationKind) -> bool {
    matches!(command, OperationKind::Status | OperationKind::Submodules)
}

/// The paths the repository's submodule list names; empty without the list.
/// `None` when the list is there but cannot be read, or writes a path in a way
/// this simple reader does not follow (an escape, a comment, an open quote):
/// a submodule left out of the stamp would hide its changes, so the read runs.
pub fn submodule_paths(root: &Path) -> Option<Vec<String>> {
    let text = match std::fs::read_to_string(root.join(".gitmodules")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let mut paths = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        // A key may follow its section's header on the same line.
        let key = key.rsplit(']').next().unwrap_or(key).trim();
        if !key.eq_ignore_ascii_case("path") {
            continue;
        }
        let value = value.trim();
        let path = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value);
        if path.is_empty() || path.contains(['\\', '"', '#', ';']) {
            return None;
        }
        paths.push(path.to_string());
    }
    Some(paths)
}

/// Hashes file stamps, refusing (`None`) one that is too fresh to trust.
struct Stamper {
    hasher: DefaultHasher,
    now: SystemTime,
    racy_window: Duration,
}

impl Stamper {
    fn new(racy_window: Duration) -> Self {
        Self {
            hasher: DefaultHasher::new(),
            now: SystemTime::now(),
            racy_window,
        }
    }

    fn time(&mut self, time: SystemTime) -> Option<()> {
        let trusted = self
            .now
            .duration_since(time)
            .is_ok_and(|age| age >= self.racy_window);
        trusted.then(|| time.hash(&mut self.hasher))
    }

    /// A file's time and size, or that it is missing.
    fn file(&mut self, path: &Path) -> Option<()> {
        path.hash(&mut self.hasher);
        match std::fs::metadata(path) {
            Ok(meta) => {
                meta.len().hash(&mut self.hasher);
                self.time(meta.modified().ok()?)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                0xdead_u32.hash(&mut self.hasher);
                Some(())
            }
            Err(_) => None,
        }
    }

    /// A directory's entries: each file's name, time and size, each
    /// subdirectory's name only (one that matters is listed itself). A
    /// missing directory counts as such.
    fn listing(&mut self, dir: &Path) -> Option<()> {
        dir.hash(&mut self.hasher);
        let read = match std::fs::read_dir(dir) {
            Ok(read) => read,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                0xdead_u32.hash(&mut self.hasher);
                return Some(());
            }
            Err(_) => return None,
        };
        let mut entries: Vec<(std::ffi::OsString, Option<(u64, SystemTime)>)> = Vec::new();
        for entry in read {
            let entry = entry.ok()?;
            let name = entry.file_name();
            // Deleted between listing and stat: the next poll sees it gone,
            // and this one must not be trusted.
            // A folder is known from the listing itself (no `stat`): only its
            // name counts here, and about one entry in ten is one.
            let stamp = if entry.file_type().ok()?.is_dir() {
                None
            } else {
                let meta = entry.metadata().ok()?;
                Some((meta.len(), meta.modified().ok()?))
            };
            entries.push((name, stamp));
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, stamp) in entries {
            name.hash(&mut self.hasher);
            match stamp {
                Some((len, time)) => {
                    len.hash(&mut self.hasher);
                    self.time(time)?;
                }
                None => 1u8.hash(&mut self.hasher),
            }
        }
        Some(())
    }

    fn finish(self) -> u64 {
        self.hasher.finish()
    }
}

/// The user's git config and ignore files (not the system-wide ones).
fn user_git_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for var in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"] {
        if let Some(path) = std::env::var_os(var).filter(|p| !p.is_empty()) {
            files.push(PathBuf::from(path));
        }
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    if let Some(home) = &home {
        files.push(home.join(".gitconfig"));
    }
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")));
    if let Some(xdg) = xdg {
        for name in ["config", "ignore", "attributes"] {
            files.push(xdg.join("git").join(name));
        }
    }
    files
}

/// The stamp every idle read is keyed by (see the module docs). `None` when
/// the git directory cannot be found or something in it is too fresh.
pub fn state_stamp(root: &Path, racy_window: Duration) -> Option<u64> {
    let refs = super::fingerprint(root, racy_window)?;
    let (git_dir, common) = super::git_dirs(root)?;
    let mut s = Stamper::new(racy_window);
    refs.hash(&mut s.hasher);
    s.listing(&git_dir)?;
    for state in ["rebase-merge", "rebase-apply", "sequencer"] {
        let dir = git_dir.join(state);
        if dir.is_dir() {
            s.listing(&dir)?;
        }
    }
    s.file(&common.join("logs").join("refs").join("stash"))?;
    s.listing(&common.join("info"))?;
    s.file(&common.join("objects").join("info").join("commit-graph"))?;
    if common != git_dir {
        // A linked worktree: the shared config and refs storage.
        s.listing(&common)?;
    }
    for file in user_git_files() {
        s.file(&file)?;
    }
    Some(s.finish())
}

/// The listing of every directory in `dirs` (relative to `root`, from
/// `gitpoulpi_git2_backend::status_dirs`), and the files the status
/// answer's push-indicator label is read from.
pub fn worktree_stamp(root: &Path, dirs: &[String], racy_window: Duration) -> Option<u64> {
    let mut s = Stamper::new(racy_window);
    for rel in dirs {
        if rel.is_empty() {
            s.listing(root)?;
        } else {
            s.listing(&root.join(rel))?;
        }
    }
    if let Some(paths) = gitpoulpi_config::ConfigPaths::discover() {
        s.file(&paths.config_file())?;
        s.file(&gitpoulpi_session::RepoAuthStore::file_in(&paths))?;
    }
    Some(s.finish())
}
