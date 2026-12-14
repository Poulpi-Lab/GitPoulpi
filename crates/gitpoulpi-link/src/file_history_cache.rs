//! The File History's pages, kept: opening the same file's history again is answered without a walk.
//!
//! A page is keyed by the repository, the file, the commit the walk starts from (HEAD's commit for a
//! working-tree file) and the page's `skip`. What a walk from a given commit answers never changes, but
//! the authors shown follow `.mailmap` and a moved ref is when the user expects a fresh read, so the
//! repository's pages are dropped whenever a refresh sees HEAD, the refs or the Log change
//! ([`forget_repo`], called by the link's refresher). Bounded by entries and by bytes, like
//! `commit_files_cache`: one enormous history does not pin memory, it is simply not kept.
//!
//! [`FileHistoryCache`] is the pure LRU; the functions below are the process-wide one that the link's
//! file reads (the terminal UI) and the desktop's File History both use.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use gitpoulpi_core::domain::{FileHistoryPage, Oid};

/// Pages kept at most (a few dozen files, each with its first page and a page or two more).
pub const CACHE_ENTRIES: usize = 96;

/// Roughly how many bytes of history the cache holds at most.
pub const CACHE_BYTES: usize = 8 * 1024 * 1024;

/// One page's key: the repository's root, the file, the walk's starting commit, the page's `skip`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub repo: PathBuf,
    pub path: PathBuf,
    pub start: Oid,
    pub skip: u32,
}

/// A rough byte count of a page: the strings dominate.
fn weight(page: &FileHistoryPage) -> usize {
    page.entries
        .iter()
        .map(|e| {
            160 + e.author_name.len()
                + e.author_email.len()
                + e.summary.len()
                + e.path.as_os_str().len()
                + 20 * e.parents.len()
        })
        .sum::<usize>()
        + 32
}

/// A least-recently-used cache of File History pages, bounded by entries and bytes.
#[derive(Debug)]
pub struct FileHistoryCache {
    /// Most recently used last.
    order: VecDeque<Key>,
    entries: HashMap<Key, (FileHistoryPage, usize)>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl Default for FileHistoryCache {
    fn default() -> Self {
        Self::with_limits(CACHE_ENTRIES, CACHE_BYTES)
    }
}

impl FileHistoryCache {
    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            order: VecDeque::new(),
            entries: HashMap::new(),
            bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    /// The page held for `key`, marked recently used.
    pub fn get(&mut self, key: &Key) -> Option<FileHistoryPage> {
        let page = self.entries.get(key)?.0.clone();
        if let Some(at) = self.order.iter().position(|k| k == key) {
            let k = self.order.remove(at).expect("position is in range");
            self.order.push_back(k);
        }
        Some(page)
    }

    /// Keeps `page` for `key`; a page heavier than the whole budget is not kept.
    pub fn insert(&mut self, key: Key, page: FileHistoryPage) {
        self.remove(&key);
        let weight = weight(&page);
        if weight > self.max_bytes || self.max_entries == 0 {
            return;
        }
        self.bytes += weight;
        self.entries.insert(key.clone(), (page, weight));
        self.order.push_back(key);
        while self.order.len() > self.max_entries || self.bytes > self.max_bytes {
            let Some(oldest) = self.order.front().cloned() else {
                break;
            };
            self.remove(&oldest);
        }
    }

    /// Drops every page of the repository at `repo`.
    pub fn forget_repo(&mut self, repo: &Path) {
        let gone: Vec<Key> = self
            .order
            .iter()
            .filter(|k| k.repo == repo)
            .cloned()
            .collect();
        for key in gone {
            self.remove(&key);
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    fn remove(&mut self, key: &Key) {
        if let Some((_, weight)) = self.entries.remove(key) {
            self.bytes -= weight;
            self.order.retain(|k| k != key);
        }
    }
}

static SHARED: Mutex<Option<FileHistoryCache>> = Mutex::new(None);

/// The pages that had to be read (not served from the cache), in this process.
static READS: AtomicU64 = AtomicU64::new(0);

fn with<R>(f: impl FnOnce(&mut FileHistoryCache) -> R) -> R {
    let mut held = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    f(held.get_or_insert_with(FileHistoryCache::default))
}

/// The page held for `key` in the process-wide cache.
pub fn get(key: &Key) -> Option<FileHistoryPage> {
    with(|c| c.get(key))
}

/// Keeps `page` in the process-wide cache.
pub fn put(key: Key, page: FileHistoryPage) {
    with(|c| c.insert(key, page));
}

/// Drops the repository's pages from the process-wide cache (HEAD, the refs or the Log moved).
pub fn forget_repo(repo: &Path) {
    with(|c| c.forget_repo(repo));
}

/// Counts one page read that missed the cache.
pub fn count_read() {
    READS.fetch_add(1, Ordering::Relaxed);
}

/// How many File History pages were read past the cache so far, in this process.
pub fn reads() -> u64 {
    READS.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{FileChangeKind, FileHistoryEntry};

    fn key(repo: &str, path: &str, skip: u32) -> Key {
        Key {
            repo: repo.into(),
            path: path.into(),
            start: Oid([1; 20]),
            skip,
        }
    }

    fn page(entries: usize, summary_len: usize) -> FileHistoryPage {
        FileHistoryPage {
            entries: (0..entries)
                .map(|i| FileHistoryEntry {
                    commit: Oid([i as u8; 20]),
                    parents: vec![],
                    author_name: "a".into(),
                    author_email: "a@x".into(),
                    timestamp: 0,
                    committer_timestamp: 0,
                    summary: "s".repeat(summary_len),
                    path: "f.txt".into(),
                    change: FileChangeKind::Modified,
                    added: Some(1),
                    removed: Some(0),
                })
                .collect(),
            more: false,
        }
    }

    #[test]
    fn a_page_kept_is_served_again_and_the_oldest_goes_past_the_entry_cap() {
        let mut c = FileHistoryCache::with_limits(2, usize::MAX);
        c.insert(key("/r", "a", 0), page(3, 4));
        c.insert(key("/r", "b", 0), page(3, 4));
        assert_eq!(c.get(&key("/r", "a", 0)).map(|p| p.entries.len()), Some(3));
        // `a` was used last: `b` is the oldest and goes.
        c.insert(key("/r", "c", 0), page(1, 4));
        assert!(c.get(&key("/r", "b", 0)).is_none());
        assert!(c.get(&key("/r", "a", 0)).is_some());
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn the_byte_cap_holds_and_a_page_over_it_is_not_kept() {
        let one = weight(&page(10, 100));
        let mut c = FileHistoryCache::with_limits(100, one * 2);
        c.insert(key("/r", "a", 0), page(10, 100));
        c.insert(key("/r", "b", 0), page(10, 100));
        c.insert(key("/r", "c", 0), page(10, 100));
        assert!(c.bytes() <= one * 2);
        assert_eq!(c.len(), 2);
        assert!(c.get(&key("/r", "a", 0)).is_none());
        c.insert(key("/r", "huge", 0), page(100, 1000));
        assert!(c.get(&key("/r", "huge", 0)).is_none());
    }

    #[test]
    fn forgetting_a_repository_keeps_the_others() {
        let mut c = FileHistoryCache::default();
        c.insert(key("/r", "a", 0), page(1, 1));
        c.insert(key("/r", "a", 25), page(1, 1));
        c.insert(key("/other", "a", 0), page(1, 1));
        c.forget_repo(Path::new("/r"));
        assert_eq!(c.len(), 1);
        assert!(c.get(&key("/other", "a", 0)).is_some());
        assert_eq!(c.bytes(), weight(&page(1, 1)));
    }
}
