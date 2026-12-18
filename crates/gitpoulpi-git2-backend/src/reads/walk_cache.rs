//! The order of the last Log walks, kept so the next page of the same walk does not walk again.
//!
//! libgit2's date + topological walk parses every commit the tips reach before it gives the first one
//! (`limit_list` and the topological sort run on the whole history), and it has no `--skip`: page `n` of
//! the Log walked the whole history again to throw the first `n` pages away. libgit2 1.9 cannot read the
//! commit-graph file git writes today (its generation-data chunk is refused), so on a 50,000-commit
//! repository every page cost 0.5-1 s. The walk is the same whenever its inputs are: the same tips pushed
//! in the same order over the same (immutable) commits. So the whole order is recorded the first time
//! (iterating past the page is cheap once the walk is prepared) and a later page, or the same walk with
//! another limit, is a slice of it. The first walk itself reads git's commit-graph file when there is
//! one (`graph_walk.rs`, same order), so the file being written or not never changes a key.
//!
//! The key holds everything the walk's order depends on: the options that pick the tips, the refs it can
//! start from (branches, tags, remote branches; every ref for a walk from one start ref) in the order
//! libgit2 lists them (name and target, so a ref moving, appearing or going changes the key), `HEAD`,
//! and the files that change parents under libgit2's feet (`shallow`, `info/grafts`). A key that cannot be read is no key: the walk runs as before.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use gitpoulpi_core::domain::LogOptions;

/// How many walks are kept (one per repository a session shows, a few tabs).
const KEPT: usize = 8;

/// The ref families an all-refs walk can start from or be changed by.
const WALKED: [&[u8]; 4] = [
    b"refs/heads/",
    b"refs/tags/",
    b"refs/remotes/",
    b"refs/replace/",
];

/// What one walk's order depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Key {
    root: PathBuf,
    all_refs: bool,
    start_ref: Option<String>,
    hidden: gitpoulpi_core::domain::RefFilter,
    refs: Vec<(Vec<u8>, String)>,
    head: String,
    stamps: Vec<Option<(u64, std::time::SystemTime)>>,
}

struct Entry {
    key: Key,
    order: std::sync::Arc<Vec<git2::Oid>>,
}

static WALKS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Full walks run (tests: a page served from a kept walk runs none).
static FULL_WALKS: AtomicU64 = AtomicU64::new(0);

pub fn full_walks() -> u64 {
    FULL_WALKS.load(Ordering::Relaxed)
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

/// The key of the walk `opts` asks for on `git_repo`, or `None` (then nothing is kept or served).
pub(super) fn key(root: &Path, git_repo: &git2::Repository, opts: &LogOptions) -> Option<Key> {
    if !opts.paths.is_empty() {
        return None;
    }
    let mut refs = Vec::new();
    for reference in git_repo.references().ok()? {
        let reference = reference.ok()?;
        // The all-refs walk starts from these families only (`push_all_refs`): GitPoulpi's own
        // bookkeeping (`refs/gitpoulpi/...`: the remote-tag mirror a fetch rewrites, the undo journal a
        // mutation writes) never changes it. `refs/replace/` is kept in case libgit2 ever honours it.
        // A walk from one start ref keeps every ref: the start may name any of them.
        if opts.all_refs && !WALKED.iter().any(|f| reference.name_bytes().starts_with(f)) {
            continue;
        }
        let target = match reference.target() {
            Some(id) => id.to_string(),
            None => format!(
                "-> {}",
                String::from_utf8_lossy(reference.symbolic_target_bytes()?)
            ),
        };
        refs.push((reference.name_bytes().to_vec(), target));
    }
    let head = match git_repo.find_reference("HEAD") {
        Ok(h) => match (h.symbolic_target().ok().flatten(), h.target()) {
            (Some(name), _) => {
                let at = git_repo
                    .refname_to_id(name)
                    .map(|id| id.to_string())
                    .unwrap_or_default();
                format!("-> {name} {at}")
            }
            (None, Some(id)) => id.to_string(),
            (None, None) => String::new(),
        },
        Err(_) => String::new(),
    };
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
        refs,
        head,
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

/// Keeps `order` as the walk `key` names, replacing an older walk of the same repository.
pub(super) fn put(key: Key, order: std::sync::Arc<Vec<git2::Oid>>) {
    let mut walks = WALKS.lock().unwrap_or_else(|e| e.into_inner());
    walks.retain(|e| {
        !(e.key.root == key.root
            && e.key.all_refs == key.all_refs
            && e.key.start_ref == key.start_ref
            && e.key.hidden == key.hidden)
    });
    walks.push(Entry { key, order });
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
