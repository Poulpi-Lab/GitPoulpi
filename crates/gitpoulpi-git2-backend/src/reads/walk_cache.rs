//! The order of the last Log walks, kept so the next page of the same walk does not walk again.
//!
//! libgit2's date + topological walk parses every commit the tips reach before it gives the first one
//! (`limit_list` and the topological sort run on the whole history), and it has no `--skip`: page `n` of
//! the Log walked the whole history again to throw the first `n` pages away. libgit2 before 2.0 could not read
//! the commit-graph file git writes (its generation-data chunk was refused), so on a 50,000-commit
//! repository every page cost 0.5-1 s. The walk is the same whenever its inputs are: the same tips pushed
//! in the same order over the same (immutable) commits. So the whole order is recorded the first time
//! (iterating past the page is cheap once the walk is prepared) and a later page, or the same walk with
//! another limit, is a slice of it. The first walk itself reads git's commit-graph file when there is
//! one (`graph_walk.rs`, same order), so the file being written or not never changes a key.
//!
//! The key holds everything the walk's order depends on: the commits it starts from, in the order it
//! pushes them (`graph_walk::pushes`: each ref family in name order, then a detached HEAD; the start of
//! a walk from one ref or from `HEAD`), the options that pick them, the replacement refs (in case libgit2
//! ever honours them) and the files that change parents under libgit2's feet (`shallow`, `info/grafts`).
//! Not the refs as libgit2 lists them: that listing gives the loose refs before the packed ones, so the
//! `git pack-refs` that `git maintenance run --auto` runs after a fetch (the fetch GitPoulpi runs when a
//! repository opens) reordered it with no ref changed, and the next page walked the whole history again.
//! Nor the ref names: a branch made, renamed or deleted on a commit another ref already starts the walk
//! from changes nothing. A key that cannot be read is no key: the walk runs as before.
//!
//! A walk that starts elsewhere (a commit moved HEAD) misses the key, but the kept walk of the same
//! kind is continued when that is proven to give a fresh walk's order (`walk_extend.rs`: a commit, an
//! amend, a fast-forward, a new branch), so the page after a commit does not walk again either.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use gitpoulpi_core::domain::LogOptions;

use super::walk_extend::WalkGraph;

/// How many walks are kept (one per repository a session shows, a few tabs).
const KEPT: usize = 8;

/// What one walk's order depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Key {
    root: PathBuf,
    all_refs: bool,
    start_ref: Option<String>,
    hidden: gitpoulpi_core::domain::RefFilter,
    pushes: Vec<git2::Oid>,
    replace: Vec<(Vec<u8>, Option<git2::Oid>)>,
    stamps: Vec<Option<(u64, std::time::SystemTime)>>,
}

struct Entry {
    key: Key,
    order: std::sync::Arc<Vec<git2::Oid>>,
    /// What continuing the walk needs (`walk_extend.rs`); `None` when libgit2 walked.
    graph: Option<WalkGraph>,
}

static WALKS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Full walks run (tests: a page served from a kept walk runs none).
static FULL_WALKS: AtomicU64 = AtomicU64::new(0);

pub fn full_walks() -> u64 {
    FULL_WALKS.load(Ordering::Relaxed)
}

/// Kept walks continued to new starts (`walk_extend.rs`) instead of a full walk.
static CONTINUED: AtomicU64 = AtomicU64::new(0);

pub fn continued_walks() -> u64 {
    CONTINUED.load(Ordering::Relaxed)
}

pub(super) fn note_continued() {
    CONTINUED.fetch_add(1, Ordering::Relaxed);
}

/// Drops every kept walk (`xtask perf`: a cold read must walk).
pub fn forget_all() {
    WALKS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub(super) fn note_full_walk() {
    FULL_WALKS.fetch_add(1, Ordering::Relaxed);
}

fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// Whether the walk `opts` asks for can be kept (a path filter is answered by system git).
pub(super) fn cacheable(opts: &LogOptions) -> bool {
    opts.paths.is_empty()
}

/// The key of the walk `opts` asks for on `git_repo`, which starts from `pushes`
/// (`graph_walk::pushes`), or `None` (then nothing is kept or served).
pub(super) fn key(
    root: &Path,
    git_repo: &git2::Repository,
    opts: &LogOptions,
    pushes: &[git2::Oid],
) -> Option<Key> {
    if !cacheable(opts) {
        return None;
    }
    let mut replace = Vec::new();
    for reference in git_repo.references_glob("refs/replace/*").ok()? {
        let reference = reference.ok()?;
        replace.push((reference.name_bytes().to_vec(), reference.target()));
    }
    replace.sort();
    let common = git_repo.commondir();
    let stamps = vec![
        stamp(&git_repo.path().join("shallow")),
        stamp(&common.join("shallow")),
        stamp(&common.join("info").join("grafts")),
    ];
    Some(Key {
        root: root.to_path_buf(),
        all_refs: opts.all_refs,
        start_ref: opts.start_ref.clone(),
        hidden: opts.hidden.clone(),
        pushes: pushes.to_vec(),
        replace,
        stamps,
    })
}

/// The kept order of the walk `key` names.
pub(super) fn get(key: &Key) -> Option<std::sync::Arc<Vec<git2::Oid>>> {
    let mut walks = WALKS.lock().unwrap_or_else(|e| e.into_inner());
    let at = walks.iter().position(|e| &e.key == key)?;
    // Most recently used last.
    let entry = walks.remove(at);
    let order = entry.order.clone();
    walks.push(entry);
    Some(order)
}

impl Key {
    /// The same walk but for where it starts (`pushes`).
    fn same_kind(&self, other: &Key) -> bool {
        self.root == other.root
            && self.all_refs == other.all_refs
            && self.start_ref == other.start_ref
            && self.hidden == other.hidden
    }

    pub(super) fn pushes(&self) -> &[git2::Oid] {
        &self.pushes
    }
}

/// Takes out the kept walk of the kind `key` names that started elsewhere, with its graph, to be
/// continued (`walk_extend.rs`); `None` when there is none, or nothing but its starts may differ
/// (another replacement ref, a `shallow` or `info/grafts` file that changed) or libgit2 walked it.
pub(super) fn take_other_start(
    key: &Key,
) -> Option<(Key, std::sync::Arc<Vec<git2::Oid>>, WalkGraph)> {
    let mut walks = WALKS.lock().unwrap_or_else(|e| e.into_inner());
    let at = walks.iter().position(|e| {
        e.key.same_kind(key)
            && e.key.replace == key.replace
            && e.key.stamps == key.stamps
            && e.graph.is_some()
    })?;
    let entry = walks.remove(at);
    Some((entry.key, entry.order, entry.graph?))
}

/// Keeps `order` (and its `graph`) as the walk `key` names, replacing an older walk of the same kind.
pub(super) fn put(key: Key, order: std::sync::Arc<Vec<git2::Oid>>, graph: Option<WalkGraph>) {
    let mut walks = WALKS.lock().unwrap_or_else(|e| e.into_inner());
    walks.retain(|e| !e.key.same_kind(&key));
    walks.push(Entry { key, order, graph });
    let extra = walks.len().saturating_sub(KEPT);
    walks.drain(..extra);
}

/// The commits of `order` a page asks for: `skip` dropped, then at most `limit`.
pub(super) fn page(order: &[git2::Oid], skip: u32, limit: Option<u32>) -> &[git2::Oid] {
    let start = (skip as usize).min(order.len());
    let end = match limit {
        Some(l) => start.saturating_add(l as usize).min(order.len()),
        None => order.len(),
    };
    &order[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_the_slice_the_walk_would_give() {
        let order: Vec<git2::Oid> = (0u8..10)
            .map(|i| git2::Oid::from_bytes(&[i; 20]).unwrap())
            .collect();
        assert_eq!(page(&order, 0, Some(3)), &order[..3]);
        assert_eq!(page(&order, 8, Some(5)), &order[8..]);
        assert_eq!(page(&order, 12, Some(5)), &[] as &[git2::Oid]);
        assert_eq!(page(&order, 4, None), &order[4..]);
        assert_eq!(page(&order, 0, Some(0)), &[] as &[git2::Oid]);
    }
}
