//! The targeted Log refresh: answer a `Log` read from the Log already held,
//! when it can be proven equal to what a full walk would answer now.
//!
//! The read cache (`cache.rs`) drops every answer when a ref moves, so the
//! refresh after a commit or a branch delete used to walk the whole history
//! again (about 50 ms for 5,000 commits, more where starting a process is
//! slow). Here the last full answer of each all-refs Log is kept with the
//! commits its walk started from. A later read takes the starts again (in
//! this process, no git program; `gitpoulpi_git2_backend::walk_inputs`) and:
//!
//! * the same starts in the same order: the held answer, as it is (a walk is
//!   a function of its starts and of commit objects, which never change);
//! * [`derive`] proves the walk is unchanged (a merged branch deleted, a tag
//!   added on an old commit, a branch fast-forwarded onto a commit another
//!   ref already showed): the held answer;
//! * [`derive`] proves the new walk is the held one with a chain of new
//!   commits in front (a commit, a cherry-pick, a commit made in a shell):
//!   those commits are read alone (`log` from the newest, as many as the
//!   chain has) and put in front;
//! * anything else: the full walk, kept for the next time.
//!
//! The proof follows how each implementation orders a topological walk (see
//! [`derive`]); a case it cannot prove is a full read. Guard: the oracle in
//! `log_carry/tests.rs` replays random action sequences on fixture
//! repositories, both backends, and compares every answer with a full walk.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gitpoulpi_core::domain::{CommitGraph, CommitNode, LogOptions, Oid, RepoId, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::walk_inputs::{self, CommitFacts, WalkOrder, WalkStarts};

#[cfg(test)]
mod tests;

/// The longest chain of new commits put in front of a held Log; a longer
/// one (a pull of a long history) is a full read.
const MAX_CHAIN: usize = 64;

/// Held answers in all; cleared past this (each is a whole Log).
const MAX_HELD: usize = 8;

struct Held {
    engine: WalkOrder,
    limit: usize,
    starts: WalkStarts,
    graph: Arc<CommitGraph>,
    json: Arc<[u8]>,
}

/// How a read was answered (counted, and said in a traced answer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The held answer, unchanged.
    Same,
    /// The held answer with this many new commits in front.
    Prepended(usize),
    /// A full walk.
    Full,
}

#[derive(Default)]
pub struct LogCarry {
    held: Mutex<HashMap<(RepoId, String), Arc<Held>>>,
    same: AtomicU64,
    prepended: AtomicU64,
    full: AtomicU64,
}

impl LogCarry {
    /// `(same, prepended, full)` answers so far.
    #[cfg(test)]
    pub fn counts(&self) -> (u64, u64, u64) {
        (
            self.same.load(Ordering::Relaxed),
            self.prepended.load(Ordering::Relaxed),
            self.full.load(Ordering::Relaxed),
        )
    }

    fn note(&self, answer: Answer) {
        let counter = match answer {
            Answer::Same => &self.same,
            Answer::Prepended(_) => &self.prepended,
            Answer::Full => &self.full,
        };
        counter.fetch_add(1, Ordering::Relaxed);
        LAST.with(|c| c.set(Some(answer)));
    }

    fn keep(&self, key: (RepoId, String), held: Held) {
        let mut map = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() >= MAX_HELD && !map.contains_key(&key) {
            map.clear();
        }
        map.insert(key, Arc::new(held));
    }

    /// The serialized answer to a `Log` read of `opts` in `repo`, targeted
    /// when that can be proven equal to a full walk. `key` names the read
    /// (its arguments, encoding and `.mailmap` stamp: what the read cache
    /// keys on).
    pub fn answer(
        &self,
        backend: &dyn GitBackend,
        repo: &RepoRef,
        opts: &LogOptions,
        key: String,
    ) -> gitpoulpi_core::Result<Arc<[u8]>> {
        let eligible = opts.all_refs && opts.skip == 0 && opts.paths.is_empty() && switched_on();
        let engine = match backend.log_engine(repo) {
            "git2" => Some(WalkOrder::Libgit2),
            "system" => Some(WalkOrder::SystemGit),
            _ => None,
        };
        let (Some(engine), true, Some(limit)) = (engine, eligible, opts.limit) else {
            self.note(Answer::Full);
            return backend.log(repo, opts).map(|g| to_json(&g));
        };
        let limit = limit as usize;
        let key = (repo.id.clone(), key);
        let now = walk_inputs::walk_starts(repo, &opts.hidden, engine);
        let held = self
            .held
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
            .cloned();
        if let (Some(now), Some(held)) = (&now, held) {
            if held.engine == engine && held.limit == limit && held.starts.aux == now.aux {
                if held.starts.starts == now.starts {
                    self.note(Answer::Same);
                    return Ok(Arc::clone(&held.json));
                }
                let mut facts = |ids: &[Oid]| walk_inputs::commit_facts(repo, ids);
                match derive(
                    &held.graph.nodes,
                    limit,
                    &held.starts.starts,
                    &now.starts,
                    engine,
                    &mut facts,
                ) {
                    Some(Derived::Same) => {
                        let json = Arc::clone(&held.json);
                        self.keep(
                            key,
                            Held {
                                engine,
                                limit,
                                starts: now.clone(),
                                graph: Arc::clone(&held.graph),
                                json: Arc::clone(&json),
                            },
                        );
                        self.note(Answer::Same);
                        return Ok(json);
                    }
                    Some(Derived::Prepend(chain)) => {
                        if let Some(graph) =
                            prepend(backend, repo, opts, &held.graph, &chain, limit)
                        {
                            let json = to_json(&graph);
                            self.keep(
                                key,
                                Held {
                                    engine,
                                    limit,
                                    starts: now.clone(),
                                    graph: Arc::new(graph),
                                    json: Arc::clone(&json),
                                },
                            );
                            self.note(Answer::Prepended(chain.len()));
                            return Ok(json);
                        }
                    }
                    None => {}
                }
            }
        }
        self.note(Answer::Full);
        let graph = backend.log(repo, opts)?;
        let json = to_json(&graph);
        // Kept only when the starts did not move during the walk: the
        // answer is then known to be the walk of exactly these starts.
        let after = walk_inputs::walk_starts(repo, &opts.hidden, engine);
        if let (Some(before), Some(after)) = (now, after) {
            if before == after {
                self.keep(
                    key,
                    Held {
                        engine,
                        limit,
                        starts: after,
                        graph: Arc::new(graph),
                        json: Arc::clone(&json),
                    },
                );
            }
        }
        Ok(json)
    }
}

/// `GITPOULPI_LOG_CARRY=0` turns the targeted Log off (every read is a
/// full walk): for measuring it, and a way out should it ever misbehave.
fn switched_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("GITPOULPI_LOG_CARRY").map_or(true, |v| v != "0"))
}

thread_local! {
    static LAST: std::cell::Cell<Option<Answer>> = const { std::cell::Cell::new(None) };
}

/// How the last `Log` read on this thread was answered (for a traced
/// answer), cleared.
pub fn take_last() -> Option<Answer> {
    LAST.with(std::cell::Cell::take)
}

/// The answer's bytes exactly as the full read writes them: through a
/// `Value`, whose maps order their keys, so the etag a client computes from
/// what it parsed (`etag::of_value`) is the etag of these bytes. Written
/// straight from a mirror with the fields in that order (a `Value` of 5,000
/// commits costs more than the rest of a targeted answer); a node with
/// decorations (never, from a backend) takes the `Value` path.
fn to_json(graph: &CommitGraph) -> Arc<[u8]> {
    #[derive(serde::Serialize)]
    struct Sorted<'a> {
        nodes: Vec<SortedNode<'a>>,
    }
    #[derive(serde::Serialize)]
    struct SortedNode<'a> {
        author_email: &'a str,
        author_name: &'a str,
        id: &'a Oid,
        message: &'a str,
        parents: &'a [Oid],
        refs: [u8; 0],
        summary: &'a str,
        timestamp: i64,
    }
    let bytes = if graph.nodes.iter().all(|n| n.refs.is_empty()) {
        serde_json::to_vec(&Sorted {
            nodes: graph
                .nodes
                .iter()
                .map(|n| SortedNode {
                    author_email: &n.author_email,
                    author_name: &n.author_name,
                    id: &n.id,
                    message: &n.message,
                    parents: &n.parents,
                    refs: [],
                    summary: &n.summary,
                    timestamp: n.timestamp,
                })
                .collect(),
        })
    } else {
        serde_json::to_value(graph).and_then(|value| serde_json::to_vec(&value))
    };
    bytes.unwrap_or_else(|_| b"null".to_vec()).into()
}

/// The held graph with the chain's commits (newest first) in front, read
/// through the backend (`commit_nodes`: those commits only, no walk) so they
/// are formatted exactly as a full walk would.
fn prepend(
    backend: &dyn GitBackend,
    repo: &RepoRef,
    opts: &LogOptions,
    held: &CommitGraph,
    chain: &[Oid],
    limit: usize,
) -> Option<CommitGraph> {
    let fresh = backend.commit_nodes(repo, chain, opts.use_mailmap).ok()?;
    let ids: Vec<Oid> = fresh.iter().map(|n| n.id).collect();
    if ids != chain {
        return None;
    }
    let mut nodes = fresh;
    nodes.extend(held.nodes.iter().cloned());
    nodes.truncate(limit);
    Some(CommitGraph { nodes })
}

/// What [`derive`] proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Derived {
    /// The walk answers exactly what it answered before.
    Same,
    /// The walk answers these new commits (newest first), then what it
    /// answered before.
    Prepend(Vec<Oid>),
}

/// Whether the walk of `new` starts (as its implementation receives them)
/// answers the held `graph` (the first `limit` commits of the walk of `old`)
/// or the held graph behind a chain of new commits. `facts` reads commits'
/// committer times and parents. `None`: not proven, read it in full.
///
/// Both implementations order the walk the same way in outline: the walk
/// reaches a set of commits; the *tips* (commits no other walked commit has
/// as a parent) are queued; a commit is output when taken from the queue,
/// and a parent is queued once its last child is output. They differ in the
/// queue:
///
/// * `git log --topo-order` (system git): a stack. Tips are pushed in the
///   order of the start list sorted by committer date (newest first, ties in
///   start order); after that no date is looked at.
/// * libgit2 (`TIME | TOPOLOGICAL`): a binary heap on committer time, not
///   stable, filled with the tips in start order.
///
/// So the answer depends only on the walked set, each commit's parents, the
/// tips in start order and the commit times. The cases proven:
///
/// **Same walk.** Every start that went away has a child in the walk (it is
/// no tip and stays reached), every start that appeared is a walked commit
/// with a child, and the tips in start order are the same. Then every input
/// above is unchanged.
///
/// **New chain in front.** Exactly one new start `c` that is no walked
/// commit, reaching through single parents a commit `p` that is the first
/// commit of the held graph (so `p` was the first tip taken). The chain's
/// commits are new to the walk (a walked commit's ancestors are walked after
/// it, so none of them can lead into the held prefix). Then:
///
/// * if `p` was the only tip, `c` is the only tip: both queues hold one
///   commit at the start, `c` then each chain commit then `p` is taken, and
///   from there the run is the old one;
/// * otherwise the tips must be the old ones with `c` in `p`'s place, and
///   `c` strictly newer than every other start: both queues then take `c`
///   first. A stack then takes the chain and `p` (each pushed on top as its
///   only child is output) and continues as before. A heap is only proven
///   for at most three tips, with `p` and every chain commit strictly newer
///   than the other tips: inserting and then taking a commit newer than
///   everything in a heap of at most two leaves that heap exactly as it was
///   (libgit2 swaps on a strict comparison only), so the run continues as
///   before.
///
/// Tips beyond the held prefix are not known: a start outside the held
/// graph that no held commit has as a parent counts as a possible tip.
pub fn derive(
    graph: &[CommitNode],
    limit: usize,
    old: &[Oid],
    new: &[Oid],
    engine: WalkOrder,
    facts: &mut dyn FnMut(&[Oid]) -> Option<Vec<CommitFacts>>,
) -> Option<Derived> {
    let first = graph.first()?.id;
    // A prefix shorter than the limit is the whole walk.
    let _complete = graph.len() < limit;
    let held: HashSet<Oid> = graph.iter().map(|n| n.id).collect();
    // A commit some held commit has as a parent: walked, and no tip.
    let non_tip: HashSet<Oid> = graph
        .iter()
        .flat_map(|n| n.parents.iter().copied())
        .collect();
    let old_set: HashSet<Oid> = old.iter().copied().collect();
    let new_set: HashSet<Oid> = new.iter().copied().collect();
    let tips = |list: &[Oid]| -> Vec<Oid> {
        list.iter()
            .copied()
            .filter(|id| !non_tip.contains(id))
            .collect()
    };
    let mut fresh: Vec<Oid> = Vec::new();
    for id in new.iter().filter(|id| !old_set.contains(id)) {
        if non_tip.contains(id) {
            continue; // a walked commit that stays no tip
        }
        if held.contains(id) {
            // A held commit with no child is a tip, so it was a start.
            return None;
        }
        fresh.push(*id);
    }
    let removed: Vec<Oid> = old
        .iter()
        .copied()
        .filter(|id| !new_set.contains(id))
        .collect();
    match fresh.as_slice() {
        [] => {
            if removed.iter().any(|id| !non_tip.contains(id)) {
                return None;
            }
            (tips(old) == tips(new)).then_some(Derived::Same)
        }
        [c] => {
            let c = *c;
            let mut chain = Vec::new();
            let mut cur = c;
            while !held.contains(&cur) {
                if chain.len() >= MAX_CHAIN {
                    return None;
                }
                let fact = facts(&[cur])?.pop()?;
                let [parent] = fact.parents.as_slice() else {
                    return None;
                };
                chain.push(cur);
                cur = *parent;
            }
            let p = cur;
            if p != first || !old_set.contains(&p) {
                return None;
            }
            if removed.iter().any(|id| *id != p && !non_tip.contains(id)) {
                return None;
            }
            let old_tips = tips(old);
            let new_tips: Vec<Oid> = tips(new).into_iter().filter(|id| *id != p).collect();
            let expected: Vec<Oid> = old_tips
                .iter()
                .map(|id| if *id == p { c } else { *id })
                .collect();
            if new_tips != expected {
                return None;
            }
            if old_tips == [p] {
                return Some(Derived::Prepend(chain));
            }
            let others: Vec<Oid> = old_tips.iter().copied().filter(|id| *id != p).collect();
            // Every other start, not only the known tips: a superset.
            let rivals: Vec<Oid> = new
                .iter()
                .copied()
                .filter(|id| *id != c && *id != p)
                .collect();
            let rival_times: Vec<i64> = facts(&rivals)?
                .into_iter()
                .map(|f| f.committer_time)
                .collect();
            let newest_rival = rival_times.into_iter().max();
            let time_of = |facts: &mut dyn FnMut(&[Oid]) -> Option<Vec<CommitFacts>>, id: Oid| {
                facts(&[id])
                    .and_then(|mut f| f.pop())
                    .map(|f| f.committer_time)
            };
            let newer = |t: i64| newest_rival.is_none_or(|r| t > r);
            if !newer(time_of(facts, c)?) {
                return None;
            }
            match engine {
                WalkOrder::SystemGit => Some(Derived::Prepend(chain)),
                WalkOrder::Libgit2 => {
                    if others.len() > 2 {
                        return None;
                    }
                    for id in chain.iter().copied().chain([p]) {
                        if !newer(time_of(facts, id)?) {
                            return None;
                        }
                    }
                    Some(Derived::Prepend(chain))
                }
            }
        }
        _ => None,
    }
}

/// Commit facts out of a map, for the tests of [`derive`].
#[cfg(test)]
pub(crate) fn facts_from(
    map: &HashMap<Oid, CommitFacts>,
) -> impl FnMut(&[Oid]) -> Option<Vec<CommitFacts>> + '_ {
    move |ids: &[Oid]| ids.iter().map(|id| map.get(id).cloned()).collect()
}
