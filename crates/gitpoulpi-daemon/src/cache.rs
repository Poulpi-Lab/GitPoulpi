//! A per-repo cache of the two expensive idle reads, `Log` and `Refs`.
//!
//! The TUI re-reads both on every 2 s poll; on a 5,000-commit repo the log
//! alone is 0.3-2 s of libgit2 work and 1.5 MB of JSON. Both answers are a
//! pure function of the refs plus, for `Refs`, the repo config, so each
//! entry is keyed by a *fingerprint* of `HEAD`, `packed-refs`, `config` and
//! every loose ref under `refs/`, hashed from their `(path, mtime, len)`
//! (a directory walk and one `stat` per loose ref, no reads).
//!
//! Two safety nets keep a stale answer from living long:
//! * a mutation whose scope touches refs, the log or the config calls
//!   [`ReadCache::invalidate`] (see `server.rs`), so the daemon's own
//!   writes never depend on timestamp granularity;
//! * the git "racy" rule: when any fingerprinted file changed within the
//!   last [`RACY_WINDOW`], a result is neither served from nor stored in
//!   the cache, because a second write in the same clock tick would leave
//!   the fingerprint unchanged (ref files are always the same length).
//!
//! A repo whose git dir cannot be located is never cached.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gitpoulpi_core::domain::{CommitStat, Oid, OperationKind, RepoId};
use gitpoulpi_core::paths;
use serde_json::Value;

pub mod idle;
#[cfg(test)]
mod provisional_tests;
#[cfg(test)]
mod tests;

/// Files modified more recently than this are not trusted as a cache key.
pub const RACY_WINDOW: Duration = Duration::from_secs(1);

/// How long one [`idle::state_stamp`] answers for: the reads of one poll
/// arrive together, and each would otherwise walk the refs and list the git
/// directory again. Dropped by [`ReadCache::invalidate`] and
/// [`ReadCache::forget_idle`], so a mutation's own changes are never hidden.
const STAMP_REUSE: Duration = Duration::from_millis(200);

/// Entries kept in all; the cache is cleared when it grows past this.
const MAX_ENTRIES: usize = 128;

/// The answer is kept as its serialized JSON, shared: a hit hands out the
/// same bytes without cloning a `Value` tree (1.5 MB for a 5,000-commit
/// log) and the server writes them to the wire without serializing again.
struct Entry {
    fingerprint: u64,
    json: Arc<[u8]>,
    /// `gitpoulpi_ipc::etag::of(json)`, for conditional reads.
    etag: u64,
}

/// What a conditional read produced.
pub enum Cached {
    /// The serialized answer.
    Json(Arc<[u8]>),
    /// The answer is what the client's etag names: send nothing more.
    NotModified,
}

/// Which read this is: the command plus its (compact) arguments.
pub type ReadKey = (OperationKind, String);

type Key = (RepoId, ReadKey);

pub struct ReadCache {
    entries: Mutex<HashMap<Key, Entry>>,
    racy_window: Duration,
    hits: AtomicU64,
    misses: AtomicU64,
    /// Per-commit change counts (the Log "Changes" column). Commits are
    /// immutable, so these never need invalidating; only memory is bounded.
    stats: Mutex<HashMap<(RepoId, Oid), CommitStat>>,
    /// The workspace search's per-repository indexes (`search.rs`).
    pub(crate) search: crate::search::SearchIndexes,
    /// The Logs held for the targeted Log refresh (`log_carry`). Not
    /// dropped by [`ReadCache::invalidate`]: each answer is checked against
    /// the refs themselves.
    pub(crate) log_carry: crate::log_carry::LogCarry,
    /// The last [`idle::state_stamp`] per repository root and when it was
    /// taken (see [`STAMP_REUSE`]).
    stamps: Mutex<HashMap<PathBuf, (std::time::Instant, u64)>>,
    /// The same for [`Self::tree_stamp`] (a walk of every directory of the
    /// working tree, the one cost of an idle poll that grows with the tree):
    /// the status and the submodule list of one poll share it.
    tree_stamps: Mutex<HashMap<PathBuf, (std::time::Instant, u64)>>,
    /// How many times the working tree was walked for a stamp (tests count work).
    #[cfg(test)]
    tree_walks: AtomicU64,
    stamp_reuse: Duration,
    /// The working-tree directories a status walks, per repository root
    /// (`gitpoulpi_git2_backend::status_dirs`), as of the last status read.
    status_dirs: Mutex<HashMap<PathBuf, Arc<Vec<String>>>>,
    /// The working-tree reads answered without a stamp: their next run takes
    /// one (see [`Self::get_or_compute_idle_if_none_match`]).
    unstamped: Mutex<HashSet<Key>>,
}

/// Commit stats kept in all (~40 bytes each); the map is cleared past this.
const MAX_STATS: usize = 50_000;

impl Default for ReadCache {
    fn default() -> Self {
        Self::with_racy_window(RACY_WINDOW)
    }
}

impl ReadCache {
    pub fn with_racy_window(racy_window: Duration) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            racy_window,
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            stats: Mutex::new(HashMap::new()),
            search: crate::search::SearchIndexes::default(),
            log_carry: crate::log_carry::LogCarry::default(),
            stamps: Mutex::new(HashMap::new()),
            tree_stamps: Mutex::new(HashMap::new()),
            #[cfg(test)]
            tree_walks: AtomicU64::new(0),
            // A test that turns the racy rule off sees every change at once.
            stamp_reuse: if racy_window.is_zero() {
                Duration::ZERO
            } else {
                STAMP_REUSE
            },
            status_dirs: Mutex::new(HashMap::new()),
            unstamped: Mutex::new(HashSet::new()),
        }
    }

    /// Answers served from the cache so far.
    #[cfg(test)]
    pub fn hits(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    /// Walks of the working tree made for a stamp so far.
    #[cfg(test)]
    pub fn tree_walks(&self) -> u64 {
        self.tree_walks.load(Ordering::Relaxed)
    }

    /// Cacheable reads that had to run the backend.
    #[cfg(test)]
    pub fn misses(&self) -> u64 {
        self.misses.load(Ordering::Relaxed)
    }

    /// Splits `ids` into the stats already known and the ids still to ask
    /// the backend for (de-duplicated, in first-seen order).
    pub fn stats_lookup(&self, repo: &RepoId, ids: &[Oid]) -> (Vec<(Oid, CommitStat)>, Vec<Oid>) {
        let stats = self.stats.lock().unwrap();
        let mut known = Vec::new();
        let mut missing: Vec<Oid> = Vec::new();
        for id in ids {
            match stats.get(&(repo.clone(), *id)) {
                Some(s) => known.push((*id, *s)),
                None if !missing.contains(id) => missing.push(*id),
                None => {}
            }
        }
        (known, missing)
    }

    /// Remembers freshly computed stats.
    pub fn stats_store(&self, repo: &RepoId, fresh: &[CommitStat]) {
        let mut stats = self.stats.lock().unwrap();
        if stats.len() + fresh.len() > MAX_STATS {
            stats.clear();
        }
        for s in fresh {
            stats.insert((repo.clone(), s.id), *s);
        }
    }

    /// Drops everything cached for `repo`.
    pub fn invalidate(&self, repo: &RepoId) {
        self.entries.lock().unwrap().retain(|(r, _), _| r != repo);
        self.forget_stamps(repo);
        self.search.invalidate(repo);
    }

    /// Drops the idle reads cached for `repo` ([`idle::is_idle_read`]):
    /// after any mutation, so a staging or a config edit is never answered
    /// from before it, whatever the file times say.
    pub fn forget_idle(&self, repo: &RepoId) {
        self.entries
            .lock()
            .unwrap()
            .retain(|(r, (command, _)), _| r != repo || !idle::is_idle_read(*command));
        self.forget_stamps(repo);
    }

    fn forget_stamps(&self, repo: &RepoId) {
        let root = Path::new(&repo.0);
        self.stamps.lock().unwrap().remove(root);
        self.tree_stamps.lock().unwrap().remove(root);
        self.status_dirs.lock().unwrap().remove(root);
        self.unstamped.lock().unwrap().retain(|(r, _)| r != repo);
    }

    /// [`idle::state_stamp`], reused for [`STAMP_REUSE`].
    ///
    /// The lock is held while the stamp is taken: a poll's reads run at the
    /// same moment, and the first one takes it for all of them.
    fn state_stamp(&self, root: &Path) -> Option<u64> {
        if self.stamp_reuse.is_zero() {
            return idle::state_stamp(root, self.racy_window);
        }
        let mut stamps = self.stamps.lock().unwrap();
        if let Some((at, stamp)) = stamps.get(root) {
            if at.elapsed() < self.stamp_reuse {
                return Some(*stamp);
            }
        }
        let stamp = idle::state_stamp(root, self.racy_window)?;
        stamps.insert(root.to_path_buf(), (std::time::Instant::now(), stamp));
        Some(stamp)
    }

    /// The key of an idle read of `command` on the repository at `root`.
    /// For `Status`, `fresh_dirs` lists the working tree's directories again
    /// (a miss: a directory may have appeared or become ignored) instead of
    /// walking the ones of the last read.
    fn idle_fingerprint(
        &self,
        root: &Path,
        command: OperationKind,
        fresh_dirs: bool,
    ) -> Option<u64> {
        let state = self.state_stamp(root)?;
        if !idle::reads_working_tree(command) {
            return Some(state);
        }
        let tree = self.shared_tree_stamp(root, fresh_dirs)?;
        let mut hasher = DefaultHasher::new();
        (state, tree).hash(&mut hasher);
        Some(hasher.finish())
    }

    /// [`Self::tree_stamp`], reused for [`STAMP_REUSE`] unless the directories
    /// are listed afresh. The lock is held while the walk runs: the reads of
    /// one poll arrive together, and the first one does it for all of them.
    fn shared_tree_stamp(&self, root: &Path, fresh_dirs: bool) -> Option<u64> {
        if self.stamp_reuse.is_zero() {
            return self.tree_stamp(root, fresh_dirs, 0);
        }
        let mut stamps = self.tree_stamps.lock().unwrap();
        if !fresh_dirs {
            if let Some((at, stamp)) = stamps.get(root) {
                if at.elapsed() < self.stamp_reuse {
                    return Some(*stamp);
                }
            }
        }
        let stamp = self.tree_stamp(root, fresh_dirs, 0)?;
        stamps.insert(root.to_path_buf(), (std::time::Instant::now(), stamp));
        Some(stamp)
    }

    /// The working tree's part of the stamp of `root`: its directory
    /// listings and, for each submodule that is checked out, that
    /// submodule's own stamp (its git directory and its working tree), since
    /// a submodule's edits, commits and new files change the parent's status
    /// and the submodule list without touching the parent's listings. A
    /// submodule that is not checked out is an empty folder of the parent's
    /// listing: checking it out changes that.
    fn tree_stamp(&self, root: &Path, fresh_dirs: bool, depth: usize) -> Option<u64> {
        /// Submodules inside submodules this deep are not stamped: the read runs.
        const MAX_DEPTH: usize = 4;
        if depth > MAX_DEPTH {
            return None;
        }
        #[cfg(test)]
        if depth == 0 {
            self.tree_walks.fetch_add(1, Ordering::Relaxed);
        }
        let held = if fresh_dirs {
            None
        } else {
            self.status_dirs.lock().unwrap().get(root).cloned()
        };
        let dirs = match held {
            Some(dirs) => dirs,
            None => {
                let dirs = Arc::new(gitpoulpi_git2_backend::status_dirs(root)?);
                self.status_dirs
                    .lock()
                    .unwrap()
                    .insert(root.to_path_buf(), Arc::clone(&dirs));
                dirs
            }
        };
        let mut hasher = DefaultHasher::new();
        idle::worktree_stamp(root, &dirs, self.racy_window)?.hash(&mut hasher);
        for path in idle::submodule_paths(root)? {
            let sub = root.join(&path);
            if !sub.join(".git").exists() {
                continue;
            }
            path.hash(&mut hasher);
            idle::state_stamp(&sub, self.racy_window)?.hash(&mut hasher);
            self.tree_stamp(&sub, fresh_dirs, depth + 1)?
                .hash(&mut hasher);
        }
        Some(hasher.finish())
    }

    /// [`Self::get_or_compute_if_none_match`] for an idle read
    /// ([`idle::is_idle_read`]): keyed by its stamp instead of the ref
    /// fingerprint alone.
    ///
    /// The stamp of a working tree is a walk of all its folders, and only a
    /// later poll gains from it. So a read whose answer someone waits for (the
    /// first one, the one after a mutation, the one that finds a change) runs
    /// at once and stores nothing; the next poll takes the stamp and stores.
    pub fn get_or_compute_idle_if_none_match<E>(
        &self,
        repo: &RepoId,
        key: ReadKey,
        if_none_match: Option<u64>,
        compute: impl FnOnce() -> Result<Value, E>,
    ) -> Result<Cached, E> {
        let root = Path::new(&repo.0);
        let command = key.0;
        let walks = idle::reads_working_tree(command);
        let full_key = (repo.clone(), key.clone());
        let stored = self.entries.lock().unwrap().contains_key(&full_key);
        let held = if walks && !stored {
            None
        } else {
            self.idle_fingerprint(root, command, false)
        };
        self.lookup_or_compute(
            repo,
            key,
            if_none_match,
            held,
            || {
                if !walks {
                    return held;
                }
                let stamp = if self.unstamped.lock().unwrap().remove(&full_key) {
                    self.idle_fingerprint(root, command, true)
                } else {
                    None
                };
                if stamp.is_none() {
                    self.entries.lock().unwrap().remove(&full_key);
                    self.unstamped.lock().unwrap().insert(full_key);
                }
                stamp
            },
            || {
                compute().map(|value| {
                    serde_json::to_vec(&value)
                        .unwrap_or_else(|_| b"null".to_vec())
                        .into()
                })
            },
        )
    }

    /// Returns the cached JSON for `key` when the repo's fingerprint is
    /// unchanged, else runs `compute` and caches an `Ok` result. For a
    /// client that holds the answer whose etag is `if_none_match`: when the
    /// current answer has that etag (cached or freshly computed) the bytes
    /// are not handed out again.
    pub fn get_or_compute_if_none_match<E>(
        &self,
        repo: &RepoId,
        key: ReadKey,
        if_none_match: Option<u64>,
        compute: impl FnOnce() -> Result<Value, E>,
    ) -> Result<Cached, E> {
        self.get_or_compute_json_if_none_match(repo, key, if_none_match, || {
            // A `Value` always serializes; `null` is the unreachable fallback.
            compute().map(|value| {
                serde_json::to_vec(&value)
                    .unwrap_or_else(|_| b"null".to_vec())
                    .into()
            })
        })
    }

    /// [`Self::get_or_compute_if_none_match`] for a `compute` that hands
    /// the serialized answer over itself (the targeted Log, `log_carry`,
    /// can answer with bytes it already holds).
    pub fn get_or_compute_json_if_none_match<E>(
        &self,
        repo: &RepoId,
        key: ReadKey,
        if_none_match: Option<u64>,
        compute: impl FnOnce() -> Result<Arc<[u8]>, E>,
    ) -> Result<Cached, E> {
        let fingerprint = fingerprint(Path::new(&repo.0), self.racy_window);
        self.lookup_or_compute(
            repo,
            key,
            if_none_match,
            fingerprint,
            || fingerprint,
            compute,
        )
    }

    /// The cached answer for `key` while its entry was stored under
    /// `held`, else `compute`d and stored under what `to_store` gives (taken
    /// before computing, so a change made meanwhile is a miss next time).
    /// `None` is never served from nor stored in the cache.
    fn lookup_or_compute<E>(
        &self,
        repo: &RepoId,
        key: ReadKey,
        if_none_match: Option<u64>,
        held: Option<u64>,
        to_store: impl FnOnce() -> Option<u64>,
        compute: impl FnOnce() -> Result<Arc<[u8]>, E>,
    ) -> Result<Cached, E> {
        let key = (repo.clone(), key);
        if let Some(fp) = held {
            if let Some(entry) = self.entries.lock().unwrap().get(&key) {
                if entry.fingerprint == fp {
                    self.hits.fetch_add(1, Ordering::Relaxed);
                    if if_none_match == Some(entry.etag) {
                        return Ok(Cached::NotModified);
                    }
                    return Ok(Cached::Json(Arc::clone(&entry.json)));
                }
            }
        }
        self.misses.fetch_add(1, Ordering::Relaxed);
        let fingerprint = to_store();
        let json = compute()?;
        let etag = gitpoulpi_ipc::etag::of(&json);
        if let Some(fp) = fingerprint {
            let mut entries = self.entries.lock().unwrap();
            if entries.len() >= MAX_ENTRIES {
                entries.clear();
            }
            entries.insert(
                key,
                Entry {
                    fingerprint: fp,
                    json: Arc::clone(&json),
                    etag,
                },
            );
        }
        if if_none_match == Some(etag) {
            return Ok(Cached::NotModified);
        }
        Ok(Cached::Json(json))
    }
}

/// `(git dir, common dir)` of the repo at `root`: they differ for a linked
/// worktree, where `HEAD` is per worktree and the refs are shared.
fn git_dirs(root: &Path) -> Option<(PathBuf, PathBuf)> {
    let git_dir = paths::git_dir(root).or_else(|| {
        (root.join("HEAD").is_file() && root.join("refs").is_dir()).then(|| root.to_path_buf())
    })?;
    let common = paths::common_dir(&git_dir);
    Some((git_dir, common))
}

/// The `(mtime, len)` of the reflog file of `name` (as the `Reflog` read
/// takes it: `HEAD`, `refs/...`, or a branch name), part of that read's
/// cache key. `HEAD`'s is per worktree, the others are shared. Empty when
/// there is none (reftable keeps reflogs in its tables, which the
/// fingerprint covers).
pub(crate) fn reflog_stamp(root: &Path, name: &str) -> String {
    let Some((git_dir, common)) = git_dirs(root) else {
        return String::new();
    };
    let refname = gitpoulpi_core::domain::reflog_refname(name);
    let path = if refname == "HEAD" {
        git_dir.join("logs").join("HEAD")
    } else {
        common.join("logs").join(&refname)
    };
    match stamp(&path) {
        Some((time, len)) => {
            let nanos = time
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            format!("reflog:{nanos}:{len}")
        }
        None => String::new(),
    }
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn walk_refs(dir: &Path, rel: &str, out: &mut Vec<(String, SystemTime, u64)>) -> Option<()> {
    let read = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(()),
        Err(_) => return None,
    };
    for entry in read {
        let entry = entry.ok()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".lock") {
            continue;
        }
        let rel = format!("{rel}/{name}");
        let Ok(meta) = entry.metadata() else {
            // Deleted between listing and stat: the next call sees it gone.
            continue;
        };
        if meta.is_dir() {
            walk_refs(&entry.path(), &rel, out)?;
        } else {
            out.push((rel, meta.modified().ok()?, meta.len()));
        }
    }
    Some(())
}

/// [`fingerprint`] with the standard racy window: what the search index
/// keys on.
pub(crate) fn fingerprint_of(root: &Path) -> Option<u64> {
    fingerprint(root, RACY_WINDOW)
}

/// A hash of the ref and config files of the repo at `root`, or `None`
/// when it cannot be computed or is too fresh to trust (see the module
/// docs).
fn fingerprint(root: &Path, racy_window: Duration) -> Option<u64> {
    let (git_dir, common) = git_dirs(root)?;
    let mut files: Vec<(String, SystemTime, u64)> = Vec::new();
    let (t, l) = stamp(&git_dir.join("HEAD"))?;
    files.push(("HEAD".into(), t, l));
    for (name, base) in [
        ("packed-refs", &common),
        ("config", &common),
        ("config.worktree", &git_dir),
        // The tags a fetch saw their remote delete (`TagSync::deleted_on`).
        (gitpoulpi_core::domain::DELETED_REMOTE_TAGS_FILE, &common),
    ] {
        if let Some((t, l)) = stamp(&base.join(name)) {
            files.push((name.into(), t, l));
        }
    }
    walk_refs(&common.join("refs"), "refs", &mut files)?;
    // Reftable: the refs live in these table files (see the outside journal).
    walk_refs(&common.join("reftable"), "reftable", &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let now = SystemTime::now();
    let mut hasher = DefaultHasher::new();
    for (name, time, len) in &files {
        if now
            .duration_since(*time)
            .map_or(true, |age| age < racy_window)
        {
            return None;
        }
        name.hash(&mut hasher);
        time.hash(&mut hasher);
        len.hash(&mut hasher);
    }
    Some(hasher.finish())
}
