//! The Log's date + topological walk, answered from git's commit-graph file when there is one.
//!
//! `prepared_walk` asks libgit2 for `TIME | TOPOLOGICAL`, which parses every commit the tips reach
//! before it gives the first one. libgit2 1.9 refuses the commit-graph file git writes today (its
//! generation-data chunk), so it inflates each commit object: 0.5-1 s over 50,000 commits, where
//! `git log` with the file takes under 100 ms. Here the same walk runs over [`CommitGraphFile`]:
//! parents and dates by position, no object read. Commits newer than the file (made since it was
//! written) are parsed through libgit2, as git does.
//!
//! **The order is libgit2's, step for step**, so a page never depends on whether the file exists or
//! is current: the tips in the order `prepared_walk` pushes them (libgit2 prepends each push and keeps
//! the first of a duplicate), `limit_list` (pop the front, insert each new parent before the first
//! older commit), then `sort_in_topological_order` with libgit2's binary heap (`util/pqueue.c`,
//! which is not stable: equal dates come out in its order, not insertion order). The tests compare it
//! with libgit2's own walk on histories full of equal dates.
//!
//! `None` (the caller runs libgit2's walk) whenever the answer could differ: no readable file, a
//! shallow repository or grafts (libgit2 rewrites parents for both), a tip or a commit it cannot
//! resolve the way libgit2 would.

use std::collections::HashMap;

use gitpoulpi_core::domain::LogOptions;

use super::commit_graph::CommitGraphFile;

/// One commit of the walk. Positions below the graph's length are the graph's own; the commits it
/// does not hold follow.
#[derive(Clone, Default)]
struct Node {
    parsed: bool,
    seen: bool,
    added: bool,
    time: i64,
    parents_at: u32,
    parents_len: u32,
    in_degree: u32,
}

struct Walk<'r> {
    repo: &'r git2::Repository,
    graph: CommitGraphFile,
    nodes: Vec<Node>,
    parents: Vec<u32>,
    extra: HashMap<git2::Oid, u32>,
    extra_ids: Vec<git2::Oid>,
}

impl<'r> Walk<'r> {
    fn node_of(&mut self, oid: git2::Oid) -> u32 {
        if let Some(pos) = self.graph.find(oid.as_bytes()) {
            return pos;
        }
        if let Some(&i) = self.extra.get(&oid) {
            return i;
        }
        let i = self.nodes.len() as u32;
        self.nodes.push(Node::default());
        self.extra.insert(oid, i);
        self.extra_ids.push(oid);
        i
    }

    fn oid(&self, node: u32) -> Option<git2::Oid> {
        if node < self.graph.len() {
            git2::Oid::from_bytes(self.graph.oid(node)?).ok()
        } else {
            self.extra_ids
                .get((node - self.graph.len()) as usize)
                .copied()
        }
    }

    /// `git_commit_list_parse`: the parents and the committer date.
    fn parse(&mut self, node: u32) -> Option<()> {
        if self.nodes[node as usize].parsed {
            return Some(());
        }
        let (time, parents) = if node < self.graph.len() {
            let entry = self.graph.entry(node)?;
            (entry.time, entry.parents)
        } else {
            let commit = self.repo.find_commit(self.oid(node)?).ok()?;
            let time = commit.committer().when().seconds();
            let ids: Vec<git2::Oid> = commit.parent_ids().collect();
            (time, ids.into_iter().map(|id| self.node_of(id)).collect())
        };
        let at = self.parents.len() as u32;
        self.parents.extend_from_slice(&parents);
        let n = &mut self.nodes[node as usize];
        n.time = time;
        n.parents_at = at;
        n.parents_len = parents.len() as u32;
        n.parsed = true;
        Some(())
    }

    fn parents_of(&self, node: u32) -> std::ops::Range<usize> {
        let n = &self.nodes[node as usize];
        n.parents_at as usize..(n.parents_at + n.parents_len) as usize
    }

    fn time(&self, node: u32) -> i64 {
        self.nodes[node as usize].time
    }

    /// `limit_list` with no hidden commit: every commit the tips reach, by date as the walk meets
    /// them.
    fn limit_list(&mut self, initial: Vec<u32>) -> Option<Vec<u32>> {
        let mut list: std::collections::VecDeque<u32> = initial.into();
        let mut out = Vec::new();
        while let Some(commit) = list.pop_front() {
            // `add_parents_to_list`.
            if !self.nodes[commit as usize].added {
                self.nodes[commit as usize].added = true;
                for i in self.parents_of(commit) {
                    let parent = self.parents[i];
                    self.parse(parent)?;
                    if !self.nodes[parent as usize].seen {
                        self.nodes[parent as usize].seen = true;
                        // `git_commit_list_insert_by_date`: before the first strictly older one.
                        let time = self.time(parent);
                        let at = list
                            .iter()
                            .position(|&c| self.time(c) < time)
                            .unwrap_or(list.len());
                        list.insert(at, parent);
                    }
                }
            }
            out.push(commit);
        }
        Some(out)
    }

    /// `sort_in_topological_order` with the time comparator.
    fn topo_sort(&mut self, list: &[u32]) -> Vec<u32> {
        for &c in list {
            self.nodes[c as usize].in_degree = 1;
        }
        for &c in list {
            for i in self.parents_of(c) {
                let p = self.parents[i] as usize;
                if self.nodes[p].in_degree > 0 {
                    self.nodes[p].in_degree += 1;
                }
            }
        }
        let mut heap = Heap::default();
        for &c in list {
            if self.nodes[c as usize].in_degree == 1 {
                heap.insert(c, &self.nodes);
            }
        }
        let mut out = Vec::with_capacity(list.len());
        while let Some(next) = heap.pop(&self.nodes) {
            for i in self.parents_of(next) {
                let p = self.parents[i];
                let degree = &mut self.nodes[p as usize].in_degree;
                if *degree == 0 {
                    continue;
                }
                *degree -= 1;
                if *degree == 1 {
                    heap.insert(p, &self.nodes);
                }
            }
            self.nodes[next as usize].in_degree = 0;
            out.push(next);
        }
        out
    }
}

/// libgit2's `git_pqueue` with `git_commit_list_time_cmp`: a binary heap, newest first, ties in the
/// heap's own order.
#[derive(Default)]
struct Heap(Vec<u32>);

impl Heap {
    /// `git_commit_list_time_cmp(a, b) > 0`: `a` is older than `b`.
    fn after(nodes: &[Node], a: u32, b: u32) -> bool {
        nodes[a as usize].time < nodes[b as usize].time
    }

    fn insert(&mut self, item: u32, nodes: &[Node]) {
        self.0.push(item);
        let mut el = self.0.len() - 1;
        while el > 0 {
            let parent_el = (el - 1) >> 1;
            let parent = self.0[parent_el];
            if !Self::after(nodes, parent, item) {
                break;
            }
            self.0[el] = parent;
            el = parent_el;
        }
        self.0[el] = item;
    }

    fn pop(&mut self, nodes: &[Node]) -> Option<u32> {
        let top = *self.0.first()?;
        let last = self.0.pop()?;
        if self.0.is_empty() {
            return Some(top);
        }
        // `pqueue_down` from the root with the last item.
        let mut el = 0;
        loop {
            let mut kid_el = (el << 1) + 1;
            let Some(&left) = self.0.get(kid_el) else {
                break;
            };
            let mut kid = left;
            if let Some(&right) = self.0.get(kid_el + 1) {
                if Self::after(nodes, kid, right) {
                    kid = right;
                    kid_el += 1;
                }
            }
            if !Self::after(nodes, last, kid) {
                break;
            }
            self.0[el] = kid;
            el = kid_el;
        }
        self.0[el] = last;
        Some(top)
    }
}

/// What libgit2's `push_commit` does with a pushed id: the commit it peels to. `Ok(None)`: an error
/// libgit2 ignores for a glob push (missing object, not a commit).
fn peel(repo: &git2::Repository, id: git2::Oid) -> Result<Option<git2::Oid>, git2::Error> {
    let ignorable = |e: &git2::Error| {
        matches!(
            e.code(),
            git2::ErrorCode::NotFound | git2::ErrorCode::InvalidSpec | git2::ErrorCode::Peel
        )
    };
    match repo
        .find_object(id, None)
        .and_then(|o| o.peel(git2::ObjectType::Commit))
    {
        Ok(commit) => Ok(Some(commit.id())),
        Err(e) if ignorable(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `push_glob`: each ref the glob lists, resolved, peeled, skipped when libgit2 would skip it.
fn push_glob(repo: &git2::Repository, glob: &str, pushes: &mut Vec<git2::Oid>) -> Option<()> {
    for reference in repo.references_glob(glob).ok()? {
        let reference = reference.ok()?;
        let name = reference.name().ok()?;
        let id = match repo.refname_to_id(name) {
            Ok(id) => id,
            Err(e)
                if matches!(
                    e.code(),
                    git2::ErrorCode::NotFound
                        | git2::ErrorCode::InvalidSpec
                        | git2::ErrorCode::Peel
                ) =>
            {
                continue
            }
            Err(_) => return None,
        };
        if let Some(commit) = peel(repo, id).ok()? {
            pushes.push(commit);
        }
    }
    Some(())
}

/// The commits `prepared_walk` pushes, in its order; `None` for every case where it would fail or
/// walk nothing (the caller's walk then answers as it always did).
fn pushes(repo: &git2::Repository, opts: &LogOptions) -> Option<Vec<git2::Oid>> {
    let mut pushes = Vec::new();
    if opts.all_refs {
        if opts.hidden.is_empty() {
            for glob in ["refs/heads/*", "refs/tags/*", "refs/remotes/*"] {
                push_glob(repo, glob, &mut pushes)?;
            }
            if repo.head_detached().unwrap_or(false) {
                pushes.push(peel(repo, repo.refname_to_id("HEAD").ok()?).ok()??);
            }
        } else {
            for tip in super::visible_tips(repo, &opts.hidden).ok()? {
                pushes.push(peel(repo, git2::Oid::from_bytes(&tip.0).ok()?).ok()??);
            }
        }
    } else {
        let id = match &opts.start_ref {
            Some(start) => repo
                .refname_to_id(start)
                .or_else(|_| repo.revparse_single(start).map(|o| o.id()))
                .ok()?,
            None => repo.refname_to_id("HEAD").ok()?,
        };
        pushes.push(peel(repo, id).ok()??);
    }
    (!pushes.is_empty()).then_some(pushes)
}

/// The whole order of `prepared_walk(repo, opts)`, from the commit-graph file; `None` when it cannot
/// be answered from it exactly.
pub(super) fn order(repo: &git2::Repository, opts: &LogOptions) -> Option<Vec<git2::Oid>> {
    if !enabled() || repo.is_shallow() || repo.commondir().join("info/grafts").exists() {
        return None;
    }
    let graph = CommitGraphFile::open(&repo.commondir().join("objects"))?;
    let pushes = pushes(repo, opts)?;
    let len = graph.len() as usize;
    let mut walk = Walk {
        repo,
        graph,
        nodes: vec![Node::default(); len],
        parents: Vec::with_capacity(len + len / 8),
        extra: HashMap::new(),
        extra_ids: Vec::new(),
    };
    // `prepare_walk`: the pushes as libgit2 keeps them (each one prepended), a duplicate counted
    // where it comes first.
    let mut initial = Vec::with_capacity(pushes.len());
    for id in pushes.into_iter().rev() {
        let node = walk.node_of(id);
        walk.parse(node)?;
        if !walk.nodes[node as usize].seen {
            walk.nodes[node as usize].seen = true;
            initial.push(node);
        }
    }
    let list = walk.limit_list(initial)?;
    let sorted = walk.topo_sort(&list);
    let order: Option<Vec<git2::Oid>> = sorted.into_iter().map(|n| walk.oid(n)).collect();
    if order.is_some() {
        WALKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    order
}

static WALKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Walks answered from the commit-graph file (tests: the file was used, not libgit2's walk).
pub fn walks() -> u64 {
    WALKS.load(std::sync::atomic::Ordering::Relaxed)
}

static DISABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn enabled() -> bool {
    !DISABLED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Turns the reader off (`xtask perf` measures libgit2's own walk with it off; the tests compare the
/// two). Process-wide.
pub fn set_enabled(on: bool) {
    DISABLED.store(!on, std::sync::atomic::Ordering::Relaxed);
}
