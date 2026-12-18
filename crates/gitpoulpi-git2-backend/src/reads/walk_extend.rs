//! A kept Log walk carried over a new commit, an amend, a fast-forward or a new branch, without
//! walking the history again.
//!
//! The kept walk (`walk_cache.rs`) is keyed on the commits it starts from. A commit moves HEAD, so
//! the key changes and the next page (End, or scrolling down) walked the whole history again: about
//! 300 ms on 50,000 commits without a commit-graph file, 30 ms with one. The daemon answers the first
//! page after a commit from the Log it holds (`log_carry.rs`), so only the page after it paid.
//!
//! **Why the result is a fresh walk's.** The walk is libgit2's `TIME | TOPOLOGICAL`
//! (`graph_walk.rs` runs the same steps): every commit the starts reach, then a heap on the commit
//! date that gives a commit once all its children are out. The heap is not stable, so where two
//! commits of the same date wait in it together its layout chooses, and the layout depends on the
//! push order and on everything inserted before. Everywhere else the walk gives *the newest commit
//! whose children are all out*, whatever the layout. The walk notes the last row where its layout
//! chose (`WalkGraph::last_tie`). Then, for the new starts:
//!
//! * `new`: the commits they reach that the kept walk does not hold (read through libgit2, as the
//!   walk reads commits newer than the file); `gone`: the kept commits they no longer reach. `gone`
//!   must be exactly the first `k` rows of the kept order (a commit's children come before it, so
//!   the first rows are the only ones that can go without taking a later one's child with them).
//! * After those `k` rows, the kept walk's heap held some set `S` of commits; its newest is row `k`,
//!   alone at its date if no tie came at or after row `k`.
//! * The fresh walk holds `new` and the kept rows from `k` on. At its start, every commit it can
//!   give is a `new` one or a member of `S` (a kept commit is given once its children are out, and
//!   its kept children before row `k` are gone). If each `new` commit, when its turn comes, is
//!   strictly newer than every other `new` commit that could be given and than row `k`, the fresh
//!   walk gives all of `new` first, in that order, whatever its heap's layout; then it holds exactly
//!   `S` and, with no tie from row `k` on, gives the kept rows from `k` on.
//!
//! So the fresh order is `new` (newest first, as above) then the kept order from row `k`, with no tie
//! left. A plain commit, a cherry-pick, a fast-forward (a pull, a fetch) and an amend give that;
//! a new branch or tag on a held commit gives the same order. Anything else (a commit dated before
//! a waiting branch, a reset, a rebase, a merge of history the walk does not hold beyond
//! [`MAX_NEW`] commits, a tie at or after row `k`) is not proven, and the walk runs in full.

use std::collections::{HashMap, HashSet};

/// The most commits read to continue a kept walk; more (a fetch of a long history) walks in full.
const MAX_NEW: usize = 10_000;

/// The dates and parents of a walk's commits, by row of its order.
pub(crate) struct WalkGraph {
    times: Vec<i64>,
    /// Row `r`'s parents are `parents[parent_at[r]..parent_at[r + 1]]`, as rows.
    parent_at: Vec<u32>,
    parents: Vec<u32>,
    /// The last row given while another commit of the same date waited in the heap.
    last_tie: Option<u32>,
    /// Commit -> `serial`, its row being `serial - origin` (rows shift when a walk is continued; the
    /// serials do not, so the map is only touched for the commits that came or went). Built the first
    /// time the walk is continued: a walk that never is costs nothing.
    index: Option<HashMap<git2::Oid, i64>>,
    origin: i64,
}

impl WalkGraph {
    pub(super) fn new(
        times: Vec<i64>,
        parent_at: Vec<u32>,
        parents: Vec<u32>,
        last_tie: Option<u32>,
    ) -> WalkGraph {
        WalkGraph {
            times,
            parent_at,
            parents,
            last_tie,
            index: None,
            origin: 0,
        }
    }

    fn parents_of(&self, row: usize) -> &[u32] {
        &self.parents[self.parent_at[row] as usize..self.parent_at[row + 1] as usize]
    }
}

/// A parent of a new commit: a kept row, or another new commit.
#[derive(Clone, Copy)]
enum Parent {
    Kept(usize),
    New(usize),
}

struct NewCommit {
    id: git2::Oid,
    time: i64,
    parents: Vec<Parent>,
}

/// The walk from `pushes`, continued from the kept walk `order` (from `old_pushes`) and its
/// `graph`; `None` when it is not proven equal to a fresh walk (see the module docs).
pub(super) fn extend(
    repo: &git2::Repository,
    order: &[git2::Oid],
    mut graph: WalkGraph,
    old_pushes: &[git2::Oid],
    pushes: &[git2::Oid],
) -> Option<(Vec<git2::Oid>, WalkGraph)> {
    let n = order.len();
    if graph.times.len() != n || graph.parent_at.len() != n + 1 {
        return None;
    }
    let origin = graph.origin;
    let mut index = graph.index.take().unwrap_or_else(|| {
        order
            .iter()
            .enumerate()
            .map(|(row, id)| (*id, row as i64 + origin))
            .collect()
    });
    let row_of = |id: &git2::Oid| index.get(id).map(|s| (s - origin) as usize);

    // The commits the new starts reach that the kept walk does not hold, and the kept rows they
    // reach directly.
    let mut new: Vec<NewCommit> = Vec::new();
    let mut new_at: HashMap<git2::Oid, usize> = HashMap::new();
    let mut parent_ids: Vec<Vec<git2::Oid>> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut queue: Vec<git2::Oid> = Vec::new();
    for id in pushes {
        match row_of(id) {
            Some(row) => roots.push(row),
            None => queue.push(*id),
        }
    }
    while let Some(id) = queue.pop() {
        if new_at.contains_key(&id) {
            continue;
        }
        if new.len() >= MAX_NEW {
            return None;
        }
        let commit = repo.find_commit(id).ok()?;
        let ids: Vec<git2::Oid> = commit.parent_ids().collect();
        for parent in &ids {
            match row_of(parent) {
                Some(row) => roots.push(row),
                None => queue.push(*parent),
            }
        }
        new_at.insert(id, new.len());
        new.push(NewCommit {
            id,
            time: commit.committer().when().seconds(),
            parents: Vec::new(),
        });
        parent_ids.push(ids);
    }
    for (commit, ids) in new.iter_mut().zip(&parent_ids) {
        commit.parents = ids
            .iter()
            .map(|p| match row_of(p) {
                Some(row) => Some(Parent::Kept(row)),
                None => new_at.get(p).map(|&i| Parent::New(i)),
            })
            .collect::<Option<_>>()?;
    }

    // `k`: the first rows, gone. Every kept start still reached: nothing went.
    let reached: HashSet<usize> = roots.iter().copied().collect();
    let k = if old_pushes
        .iter()
        .all(|id| row_of(id).is_some_and(|row| reached.contains(&row)))
    {
        0
    } else {
        let mut marked = vec![false; n];
        let mut stack = roots.clone();
        let mut count = 0usize;
        while let Some(row) = stack.pop() {
            if std::mem::replace(&mut marked[row], true) {
                continue;
            }
            count += 1;
            stack.extend(graph.parents_of(row).iter().map(|&p| p as usize));
        }
        let k = marked.iter().position(|&m| m).unwrap_or(n);
        if count != n - k {
            return None;
        }
        k
    };
    if graph.last_tie.is_some_and(|t| t as usize >= k) {
        return None;
    }
    if new.is_empty() && k == n {
        return None;
    }

    // The new commits in the order the walk gives them: each one strictly the newest of what can be
    // given (the other new commits whose children are out, and row `k`, the newest kept one).
    let bound = graph.times.get(k).copied();
    let mut children = vec![0u32; new.len()];
    for commit in &new {
        for parent in &commit.parents {
            if let Parent::New(j) = parent {
                children[*j] += 1;
            }
        }
    }
    let mut ready: Vec<usize> = (0..new.len()).filter(|&i| children[i] == 0).collect();
    let mut new_order: Vec<usize> = Vec::with_capacity(new.len());
    while !ready.is_empty() {
        let (at, &best) = ready.iter().enumerate().max_by_key(|(_, &i)| new[i].time)?;
        let time = new[best].time;
        let alone = ready
            .iter()
            .filter(|&&i| i != best)
            .all(|&i| new[i].time < time);
        if !alone || bound.is_some_and(|b| time <= b) {
            return None;
        }
        ready.swap_remove(at);
        new_order.push(best);
        for parent in &new[best].parents {
            if let Parent::New(j) = parent {
                children[*j] -= 1;
                if children[*j] == 0 {
                    ready.push(*j);
                }
            }
        }
    }
    if new_order.len() != new.len() {
        return None;
    }

    // The fresh order and its graph: the new commits, then the kept rows from `k` on.
    let m = new.len();
    let mut new_row = vec![0u32; m];
    for (row, &i) in new_order.iter().enumerate() {
        new_row[i] = row as u32;
    }
    let shift = |row: usize| -> Option<u32> { row.checked_sub(k).map(|r| (r + m) as u32) };
    let mut out: Vec<git2::Oid> = Vec::with_capacity(m + n - k);
    let mut times = Vec::with_capacity(m + n - k);
    let mut parent_at = Vec::with_capacity(m + n - k + 1);
    let mut parents = Vec::with_capacity(graph.parents.len() + m);
    for &i in &new_order {
        out.push(new[i].id);
        times.push(new[i].time);
        parent_at.push(parents.len() as u32);
        for parent in &new[i].parents {
            parents.push(match *parent {
                Parent::Kept(row) => shift(row)?,
                Parent::New(j) => new_row[j],
            });
        }
    }
    out.extend_from_slice(&order[k..]);
    times.extend_from_slice(&graph.times[k..]);
    let base = parents.len() as u32;
    let from = graph.parent_at[k];
    parent_at.extend(graph.parent_at[k..n].iter().map(|&at| at - from + base));
    for &p in &graph.parents[from as usize..] {
        parents.push(shift(p as usize)?);
    }
    parent_at.push(parents.len() as u32);

    for id in &order[..k] {
        index.remove(id);
    }
    let origin = origin + k as i64 - m as i64;
    for (row, id) in out[..m].iter().enumerate() {
        index.insert(*id, origin + row as i64);
    }
    Some((
        out,
        WalkGraph {
            times,
            parent_at,
            parents,
            last_tie: None,
            index: Some(index),
            origin,
        },
    ))
}
