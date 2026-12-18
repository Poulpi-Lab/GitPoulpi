//! `ahead_behind` over a process-wide memo of the commit graph read through the installed git, so
//! a burst of counts (the conflict check's base search: one per candidate branch, 300 at most)
//! costs one `git` process instead of one each.
//!
//! One `git rev-list` per count costs a spawn (50-70 ms each on Windows under on-access scanning)
//! plus git's own walk: on a 50,000-commit repository the base search took 4 s with git's
//! commit-graph file and 47 s without. Here the first count reads the parents of every commit the
//! refs reach, once: `git rev-list --parents --all --stdin` (the two asked ids on stdin too, for a
//! commit no ref names). The memo is the one the libgit2 backend keeps
//! (`gitpoulpi_core::commit_dag`, where the count is described), so the counts are the exact
//! `rev-list --left-right --count tip...base`.
//!
//! Objects never change, so nothing kept goes stale. A count that meets a commit the memo does not
//! hold (a commit made since, a fetch) reads only what is new: the same command with every kept
//! head excluded (`^<id>` on stdin), so git stops where the kept history starts. A head pruned
//! since is skipped (`--ignore-missing`); a read that fails anyway starts over with a full read.
//!
//! `None` (the caller spawns `rev-list --left-right --count` as before) when git rewrites parents
//! and the memo would disagree with it: a shallow repository, `info/grafts`, replace refs (loose
//! or packed; with reftable, asked once per read). Also for an id that is not a commit, a read
//! git refused (retried after [`RETRY`]), a repository whose git directory is not reachable from
//! here, and a history past [`gitpoulpi_core::commit_dag::MAX_NODES`].

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use gitpoulpi_core::commit_dag::{parse_rev_list_parents, CommitDag, DagError, MAX_NODES};
use gitpoulpi_core::domain::{Oid, RepoRef};

use crate::process::{run, run_bytes_with_stdin};

/// Repositories kept at once (the daemon serves a few); the oldest is dropped.
const MAX_REPOS: usize = 8;

/// How long after a failed read the memo is not tried again in that repository.
const RETRY: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Entry {
    dag: CommitDag,
    /// The history went past [`MAX_NODES`]: per-pair `rev-list` from now on.
    too_big: bool,
    failed_at: Option<Instant>,
    /// `packed-refs` as last looked at: `(length, modified, holds a replace ref)`.
    packed: Option<(u64, SystemTime, bool)>,
}

type Memo = Mutex<Vec<(PathBuf, Arc<Mutex<Entry>>)>>;

fn memo() -> &'static Memo {
    static MEMO: OnceLock<Memo> = OnceLock::new();
    MEMO.get_or_init(Default::default)
}

fn entry_for(common: &Path, create: bool) -> Option<Arc<Mutex<Entry>>> {
    let mut all = memo().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = all.iter().position(|(k, _)| k == common) {
        // Most recent last.
        let entry = all.remove(i);
        let found = entry.1.clone();
        all.push(entry);
        return Some(found);
    }
    if !create {
        return None;
    }
    if all.len() >= MAX_REPOS {
        all.remove(0);
    }
    let entry = Arc::new(Mutex::new(Entry::default()));
    all.push((common.to_path_buf(), entry.clone()));
    Some(entry)
}

fn common_dir(repo: &RepoRef) -> Option<PathBuf> {
    let dir = gitpoulpi_core::paths::git_dir(&repo.root)?;
    Some(gitpoulpi_core::paths::common_dir(&dir))
}

/// Whether git rewrites some commit's parents in this repository (shallow, grafts, loose or
/// packed replace refs): what the memo cannot follow.
fn parents_rewritten(common: &Path, packed: &mut Option<(u64, SystemTime, bool)>) -> bool {
    if common.join("shallow").exists() || common.join("info/grafts").exists() {
        return true;
    }
    if std::fs::read_dir(common.join("refs/replace")).is_ok_and(|mut d| d.next().is_some()) {
        return true;
    }
    let file = common.join("packed-refs");
    let Ok(meta) = std::fs::metadata(&file) else {
        *packed = None;
        return false;
    };
    let stamp = (
        meta.len(),
        meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
    );
    if let Some((len, at, holds)) = *packed {
        if (len, at) == stamp {
            return holds;
        }
    }
    let holds = std::fs::read(&file)
        .map(|raw| raw.windows(14).any(|w| w == b" refs/replace/"))
        .unwrap_or(true);
    *packed = Some((stamp.0, stamp.1, holds));
    holds
}

/// With reftable there are no ref files to look at: asks git (one spawn, only when reading).
fn reftable_replace_refs(root: &Path) -> bool {
    gitpoulpi_core::paths::uses_reftable(root)
        && run(
            root,
            &[
                "for-each-ref",
                "--count=1",
                "--format=%(refname)",
                "refs/replace/",
            ],
        )
        .map_or(true, |out| !out.trim().is_empty())
}

static READS: AtomicU64 = AtomicU64::new(0);
static COUNTS: AtomicU64 = AtomicU64::new(0);
static READ_COMMITS: AtomicU64 = AtomicU64::new(0);

/// Adds what `rev-list` prints for `wanted` (and every ref) to the memo; with `incremental`,
/// excluding what the memo holds. `Err` when git refused or the output did not fit the memo.
fn read(root: &Path, entry: &mut Entry, wanted: &[Oid], incremental: bool) -> Result<(), ()> {
    let mut stdin = String::new();
    for id in wanted {
        stdin.push_str(id.hex().as_str());
        stdin.push('\n');
    }
    if incremental {
        for head in entry.dag.heads() {
            stdin.push('^');
            stdin.push_str(head.hex().as_str());
            stdin.push('\n');
        }
    }
    READS.fetch_add(1, Ordering::Relaxed);
    let raw = run_bytes_with_stdin(
        root,
        &[
            "rev-list",
            "--parents",
            "--all",
            "--ignore-missing",
            "--stdin",
        ],
        stdin.as_bytes(),
    )
    .map_err(|_| ())?;
    let raw = String::from_utf8(raw).map_err(|_| ())?;
    let batch = parse_rev_list_parents(&raw).ok_or(())?;
    READ_COMMITS.fetch_add(batch.len() as u64, Ordering::Relaxed);
    if entry.dag.len() + batch.len() > MAX_NODES {
        *entry = Entry {
            too_big: true,
            ..Entry::default()
        };
        return Err(());
    }
    match entry.dag.insert_batch(batch) {
        Ok(()) => Ok(()),
        Err(DagError::TooBig) => {
            *entry = Entry {
                too_big: true,
                ..Entry::default()
            };
            Err(())
        }
        Err(DagError::Missing) => Err(()),
    }
}

/// The counts of `tip` against `base` from the memo; `None` when the caller must spawn
/// `rev-list --left-right --count` (see the module docs).
pub(crate) fn counts(repo: &RepoRef, tip: Oid, base: Oid) -> Option<(u32, u32)> {
    let common = common_dir(repo)?;
    let entry = entry_for(&common, true)?;
    let mut entry = entry.lock().unwrap_or_else(|e| e.into_inner());
    if entry.too_big || parents_rewritten(&common, &mut entry.packed) {
        return None;
    }
    let mut missing: Vec<Oid> = Vec::new();
    for id in [tip, base] {
        if entry.dag.node(&id).is_none() && !missing.contains(&id) {
            missing.push(id);
        }
    }
    if !missing.is_empty() {
        if entry.failed_at.is_some_and(|t| t.elapsed() < RETRY) {
            return None;
        }
        if reftable_replace_refs(&repo.root) {
            return None;
        }
        let incremental = !entry.dag.is_empty();
        let mut done = read(&repo.root, &mut entry, &missing, incremental);
        if done.is_err() && incremental && !entry.too_big {
            // A kept head git cannot exclude, or output that does not fit: start over.
            entry.dag = CommitDag::new();
            done = read(&repo.root, &mut entry, &missing, false);
        }
        match done {
            Ok(()) => entry.failed_at = None,
            Err(()) => {
                if !entry.too_big {
                    entry.dag = CommitDag::new();
                    entry.failed_at = Some(Instant::now());
                }
                return None;
            }
        }
    }
    // Still missing after a read: not a commit (git said nothing about it); rev-list answers.
    let (l, r) = (entry.dag.node(&tip)?, entry.dag.node(&base)?);
    COUNTS.fetch_add(1, Ordering::Relaxed);
    Some(entry.dag.count(l, r))
}

/// `git rev-list --parents` reads the memo made (tests: a burst of counts is one read).
pub fn memo_reads() -> u64 {
    READS.load(Ordering::Relaxed)
}

/// Commits those reads printed (tests: an incremental read prints only what is new).
pub fn memo_read_commits() -> u64 {
    READ_COMMITS.load(Ordering::Relaxed)
}

/// Counts answered from the memo, not a per-pair `rev-list` (tests).
pub fn memo_counts() -> u64 {
    COUNTS.load(Ordering::Relaxed)
}

/// Commits the memo holds for `repo` (tests: what the reads added).
pub fn memo_len(repo: &RepoRef) -> usize {
    common_dir(repo)
        .and_then(|c| entry_for(&c, false))
        .map_or(0, |e| e.lock().unwrap_or_else(|e| e.into_inner()).dag.len())
}

/// Drops every kept history (`xtask perf` measures cold counts).
pub fn forget_all() {
    memo().lock().unwrap_or_else(|e| e.into_inner()).clear();
}
