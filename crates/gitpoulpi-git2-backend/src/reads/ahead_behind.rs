//! `ahead_behind` over a process-wide memo of the commit graph, so a burst of counts (the conflict
//! check's base search: one per candidate branch, 300 at most) reads each commit once.
//!
//! libgit2's `graph_ahead_behind` parses every commit between the two tips and their merge base on
//! every call, and libgit2 1.9 cannot read today's commit-graph file (see `commit_graph.rs`): on a
//! 50,000-commit repository one count against an old branch is a full walk of the history, about
//! 0.1-0.2 s, and the base search after opening such a repository kept a core busy for a minute.
//!
//! Here each commit's parents are read once per repository and process (from the commit-graph file
//! when it holds the commit, else from the object through libgit2) and kept with its topological
//! level (1 for a root, else one more than its highest parent). Objects never change, so nothing
//! in the memo goes stale; a commit made later is added when a count first meets it.
//!
//! The count walks the memo by decreasing level from both tips, painting what each side reaches,
//! and stops once every commit still queued is reached from both: a commit is only taken once
//! every commit above it is, so its paint is final, and nothing below a commit both sides reach
//! counts. The answer is the exact `rev-list --left-right --count tip...base` (what the system
//! backend runs), with no dependency on commit dates.
//!
//! `None` (the caller runs libgit2's walk) for a shallow repository or one with grafts (libgit2
//! rewrites parents for both), an id that is not a commit, a commit whose parent is missing, or a
//! history past [`MAX_NODES`].

use std::collections::{BinaryHeap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use super::commit_graph::CommitGraphFile;

/// Commits kept per repository; a bigger history is counted by libgit2's walk.
pub(crate) const MAX_NODES: usize = 2_000_000;
/// Repositories kept at once (the daemon serves a few); the oldest is dropped.
const MAX_REPOS: usize = 8;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const BOTH: u8 = LEFT | RIGHT;
const TAKEN: u8 = 4;

#[derive(Default)]
struct Dag {
    index: HashMap<git2::Oid, u32>,
    /// Per commit: its level and where its parents sit in `parents`.
    level: Vec<u32>,
    span: Vec<(u32, u32)>,
    parents: Vec<u32>,
    /// Walk scratch, all zero between walks.
    paint: Vec<u8>,
    /// The history went past [`MAX_NODES`]: libgit2 counts in this repository from now on.
    too_big: bool,
}

/// Where a commit's parents are read from: the commit-graph file (opened on the first miss of a
/// call), else the object.
struct Source<'r> {
    repo: &'r git2::Repository,
    graph: Option<Option<CommitGraphFile>>,
}

impl Source<'_> {
    fn parents(&mut self, oid: git2::Oid) -> Option<Vec<git2::Oid>> {
        let repo = self.repo;
        let graph = self.graph.get_or_insert_with(|| {
            super::graph_walk::enabled()
                .then(|| CommitGraphFile::open(&repo.commondir().join("objects")))
                .flatten()
        });
        if let Some(graph) = graph {
            if let Some(pos) = graph.find(oid.as_bytes()) {
                let entry = graph.entry(pos)?;
                return entry
                    .parents
                    .iter()
                    .map(|&p| git2::Oid::from_bytes(graph.oid(p)?).ok())
                    .collect();
            }
        }
        let commit = self.repo.find_commit(oid).ok()?;
        Some(commit.parent_ids().collect())
    }
}

impl Dag {
    /// The node of `oid`, reading it and every ancestor not yet kept.
    fn ensure(&mut self, source: &mut Source<'_>, oid: git2::Oid) -> Option<u32> {
        if let Some(&i) = self.index.get(&oid) {
            return Some(i);
        }
        // Depth first, a commit added once its parents are: (id, its parents once read).
        let mut stack: Vec<(git2::Oid, Option<Vec<git2::Oid>>)> = vec![(oid, None)];
        while let Some((id, read)) = stack.pop() {
            if self.index.contains_key(&id) {
                continue;
            }
            match read {
                None => {
                    let parents = source.parents(id)?;
                    let missing: Vec<git2::Oid> = parents
                        .iter()
                        .filter(|p| !self.index.contains_key(*p))
                        .copied()
                        .collect();
                    stack.push((id, Some(parents)));
                    stack.extend(missing.into_iter().map(|p| (p, None)));
                }
                Some(parents) => {
                    if self.level.len() >= MAX_NODES {
                        return None;
                    }
                    let at = self.parents.len() as u32;
                    let mut level = 1u32;
                    for p in &parents {
                        let p = *self.index.get(p)?;
                        level = level.max(self.level[p as usize] + 1);
                        self.parents.push(p);
                    }
                    let node = self.level.len() as u32;
                    self.level.push(level);
                    self.span.push((at, parents.len() as u32));
                    self.paint.push(0);
                    self.index.insert(id, node);
                }
            }
        }
        self.index.get(&oid).copied()
    }

    /// `(ahead, behind)`: the commits only `left` reaches, the commits only `right` reaches.
    fn count(&mut self, left: u32, right: u32) -> (u32, u32) {
        if left == right {
            return (0, 0);
        }
        let mut heap: BinaryHeap<(u32, u32)> = BinaryHeap::new();
        let mut touched: Vec<u32> = vec![left, right];
        self.paint[left as usize] = LEFT;
        self.paint[right as usize] = RIGHT;
        heap.push((self.level[left as usize], left));
        heap.push((self.level[right as usize], right));
        // Queued commits that only one side reaches: the walk ends when there are none.
        let mut single = 2usize;
        let (mut ahead, mut behind) = (0u32, 0u32);
        while single > 0 {
            let Some((_, c)) = heap.pop() else { break };
            let side = self.paint[c as usize] & BOTH;
            self.paint[c as usize] |= TAKEN;
            match side {
                LEFT => ahead += 1,
                RIGHT => behind += 1,
                _ => {}
            }
            if side != BOTH {
                single -= 1;
            }
            let (at, len) = self.span[c as usize];
            for k in at..at + len {
                let p = self.parents[k as usize] as usize;
                let was = self.paint[p];
                if was == 0 {
                    self.paint[p] = side;
                    touched.push(p as u32);
                    heap.push((self.level[p], p as u32));
                    if side != BOTH {
                        single += 1;
                    }
                } else if was & TAKEN == 0 {
                    // Queued: one more side reaches it.
                    let now = was | side;
                    if was != BOTH && now == BOTH {
                        single -= 1;
                    }
                    self.paint[p] = now;
                }
            }
        }
        for t in touched {
            self.paint[t as usize] = 0;
        }
        (ahead, behind)
    }
}

type Memo = Mutex<Vec<(PathBuf, Arc<Mutex<Dag>>)>>;

fn memo() -> &'static Memo {
    static MEMO: OnceLock<Memo> = OnceLock::new();
    MEMO.get_or_init(Default::default)
}

fn dag_for(repo: &git2::Repository) -> Arc<Mutex<Dag>> {
    let key = repo.commondir().to_path_buf();
    let mut all = memo().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = all.iter().position(|(k, _)| *k == key) {
        // Most recent last.
        let entry = all.remove(i);
        let dag = entry.1.clone();
        all.push(entry);
        return dag;
    }
    if all.len() >= MAX_REPOS {
        all.remove(0);
    }
    let dag = Arc::new(Mutex::new(Dag::default()));
    all.push((key, dag.clone()));
    dag
}

/// The counts of `tip` against `base` from the memo; `None` when libgit2's walk must answer (see
/// the module docs).
pub(crate) fn counts(
    repo: &git2::Repository,
    tip: git2::Oid,
    base: git2::Oid,
) -> Option<(u32, u32)> {
    if repo.is_shallow() || repo.commondir().join("info/grafts").exists() {
        return None;
    }
    let dag = dag_for(repo);
    let mut dag = dag.lock().unwrap_or_else(|e| e.into_inner());
    if dag.too_big {
        return None;
    }
    let mut source = Source { repo, graph: None };
    let found = dag
        .ensure(&mut source, tip)
        .and_then(|l| Some((l, dag.ensure(&mut source, base)?)));
    match found {
        Some((l, r)) => {
            COUNTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Some(dag.count(l, r))
        }
        None => {
            // A history past the cap is not read again on every count.
            if dag.level.len() >= MAX_NODES {
                *dag = Dag {
                    too_big: true,
                    ..Dag::default()
                };
            }
            None
        }
    }
}

static COUNTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Counts answered from the memo, not libgit2's walk (tests).
pub fn memo_counts() -> u64 {
    COUNTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Commits the memo holds for `repo` (tests: what the counts read).
pub fn memo_len(repo: &gitpoulpi_core::domain::RepoRef) -> usize {
    let Ok(repo) = crate::repo::open(repo) else {
        return 0;
    };
    let key = repo.commondir().to_path_buf();
    let all = memo().lock().unwrap_or_else(|e| e.into_inner());
    all.iter().find(|(k, _)| *k == key).map_or(0, |(_, d)| {
        d.lock().unwrap_or_else(|e| e.into_inner()).level.len()
    })
}

/// Drops every kept history (`xtask perf` measures cold counts).
pub fn forget_all() {
    memo().lock().unwrap_or_else(|e| e.into_inner()).clear();
}
