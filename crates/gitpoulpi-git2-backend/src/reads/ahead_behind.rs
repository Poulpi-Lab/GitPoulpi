//! `ahead_behind` over a process-wide memo of the commit graph, so a burst of counts (the conflict
//! check's base search: one per candidate branch, 300 at most) reads each commit once.
//!
//! libgit2's `graph_ahead_behind` parses every commit between the two tips and their merge base on
//! every call, and libgit2 before 2.0 could not read today's commit-graph file (see `commit_graph.rs`): on a
//! 50,000-commit repository one count against an old branch is a full walk of the history, about
//! 0.1-0.2 s, and the base search after opening such a repository kept a core busy for a minute.
//!
//! Here each commit's parents are read once per repository and process (from the commit-graph file
//! when it holds the commit, else from the object through libgit2) into the memo the system
//! backend uses too (`gitpoulpi_core::commit_dag`, where the count is described). Objects never
//! change, so nothing in the memo goes stale; a commit made later is added when a count first
//! meets it.
//!
//! `None` (the caller runs libgit2's walk) for a shallow repository or one with grafts (libgit2
//! rewrites parents for both), an id that is not a commit, a commit whose parent is missing, or a
//! history past [`gitpoulpi_core::commit_dag::MAX_NODES`].

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use gitpoulpi_core::commit_dag::{CommitDag, DagError};
use gitpoulpi_core::domain::Oid;

use super::commit_graph::CommitGraphFile;

/// Repositories kept at once (the daemon serves a few); the oldest is dropped.
const MAX_REPOS: usize = 8;

#[derive(Default)]
struct Dag {
    dag: CommitDag,
    /// The history went past the memo's cap (`commit_dag::MAX_NODES`): libgit2 counts in this
    /// repository from now on.
    too_big: bool,
}

/// Where a commit's parents are read from: the commit-graph file (opened on the first miss of a
/// call), else the object.
struct Source<'r> {
    repo: &'r git2::Repository,
    graph: Option<Option<CommitGraphFile>>,
}

fn oid_of(raw: &[u8]) -> Option<Oid> {
    Some(Oid(raw.try_into().ok()?))
}

impl Source<'_> {
    fn parents(&mut self, oid: Oid) -> Option<Vec<Oid>> {
        let repo = self.repo;
        let graph = self.graph.get_or_insert_with(|| {
            super::graph_walk::enabled()
                .then(|| CommitGraphFile::open(&repo.commondir().join("objects")))
                .flatten()
        });
        if let Some(graph) = graph {
            if let Some(pos) = graph.find(&oid.0) {
                let entry = graph.entry(pos)?;
                return entry
                    .parents
                    .iter()
                    .map(|&p| oid_of(graph.oid(p)?))
                    .collect();
            }
        }
        let commit = self
            .repo
            .find_commit(git2::Oid::from_bytes(&oid.0).ok()?)
            .ok()?;
        commit.parent_ids().map(|p| oid_of(p.as_bytes())).collect()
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
    let (Some(tip), Some(base)) = (oid_of(tip.as_bytes()), oid_of(base.as_bytes())) else {
        return None;
    };
    let found = dag
        .dag
        .ensure(tip, |c| source.parents(c))
        .and_then(|l| Ok((l, dag.dag.ensure(base, |c| source.parents(c))?)));
    match found {
        Ok((l, r)) => {
            COUNTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Some(dag.dag.count(l, r))
        }
        Err(DagError::TooBig) => {
            // A history past the cap is not read again on every count.
            *dag = Dag {
                too_big: true,
                ..Dag::default()
            };
            None
        }
        Err(DagError::Missing) => None,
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
        d.lock().unwrap_or_else(|e| e.into_inner()).dag.len()
    })
}

/// Drops every kept history (`xtask perf` measures cold counts).
pub fn forget_all() {
    memo().lock().unwrap_or_else(|e| e.into_inner()).clear();
}
