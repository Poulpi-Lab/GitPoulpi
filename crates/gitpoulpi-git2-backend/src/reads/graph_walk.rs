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
//! the first of a duplicate; each ref family in name order, see [`pushes`]), `limit_list` (pop the front, insert each new parent before the first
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
///
/// What an id peels to never changes (objects are immutable), so the answers are kept
/// ([`PEELED`]): [`pushes`] runs for every page of the Log (`walk_cache` keys on it), and each ref
/// otherwise cost an object read (the repository is often opened afresh, with a cold object cache).
/// Failures are not kept (a missing object can arrive with a fetch).
fn peel(repo: &git2::Repository, id: git2::Oid) -> Result<Option<git2::Oid>, git2::Error> {
    if let Some(&commit) = PEELED.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        return Ok(Some(commit));
    }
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
        Ok(commit) => {
            let mut peeled = PEELED.lock().unwrap_or_else(|e| e.into_inner());
            if peeled.len() >= PEELED_KEPT {
                peeled.clear();
            }
            peeled.insert(id, commit.id());
            Ok(Some(commit.id()))
        }
        Err(e) if ignorable(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Ids peeled to their commit by [`peel`], process-wide (an id names the same object in every
/// repository that has it).
static PEELED: std::sync::LazyLock<std::sync::Mutex<HashMap<git2::Oid, git2::Oid>>> =
    std::sync::LazyLock::new(Default::default);

/// [`PEELED`] is emptied past this many ids (about 3 MB; a few repositories' refs).
const PEELED_KEPT: usize = 65_536;

/// One ref family (`refs/heads/*`, ...): each ref resolved and peeled as libgit2's `push_glob` does
/// (`git_reference_name_to_id`, then `push_commit`), skipped when it would skip it, **in the order of
/// the ref names**. Not in the order libgit2 lists them: its listing gives the loose refs first, then
/// the packed ones, so `git pack-refs` (which `git maintenance run --auto` runs after a fetch) moved
/// a branch in the push order without changing any ref. The push order decides the order of commits
/// with equal dates, and the kept walk is keyed on it (`walk_cache.rs`): the Log's order, and whether
/// the next page continued the kept walk, moved with how the refs were stored. Sorted, the list is a
/// function of the refs alone, as system git's `--branches --tags --remotes` (each family by name).
///
/// Each ref is read once, by the listing (a direct ref's target is the one `git_reference_name_to_id`
/// would read again; only a symbolic ref is resolved by name): this runs for every page of the Log
/// (`walk_cache` keys on it), and a second lookup per ref was a second read of every loose ref file.
fn push_family(repo: &git2::Repository, glob: &str, pushes: &mut Vec<git2::Oid>) -> Option<()> {
    let mut refs: Vec<(String, Option<git2::Oid>)> = Vec::new();
    for reference in repo.references_glob(glob).ok()? {
        let reference = reference.ok()?;
        let name = reference.name().ok()?.to_string();
        refs.push((name, reference.target()));
    }
    refs.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    for (name, target) in refs {
        let id = match target.map_or_else(|| repo.refname_to_id(&name), Ok) {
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

/// The commits the Log's walk of `opts` starts from, in the order it pushes them (`prepared_walk`
/// pushes exactly these for an all-refs walk; the walk's order is a function of this list and of the
/// commits, which is what `walk_cache` keys on). `None` for every case where the walk would fail or
/// walk nothing (the caller's walk then answers as it always did).
pub(crate) fn pushes(repo: &git2::Repository, opts: &LogOptions) -> Option<Vec<git2::Oid>> {
    if opts.all_refs {
        return all_refs_pushes(repo, &opts.hidden);
    }
    let id = match &opts.start_ref {
        Some(start) => repo
            .refname_to_id(start)
            .or_else(|_| repo.revparse_single(start).map(|o| o.id()))
            .ok()?,
        None => repo.refname_to_id("HEAD").ok()?,
    };
    Some(vec![peel(repo, id).ok()??])
}

/// [`pushes`] of an all-refs walk under `hidden`: the three families (then a detached HEAD), or the
/// visible tips (`visible_tips`, which lists each family in name order too).
pub(crate) fn all_refs_pushes(
    repo: &git2::Repository,
    hidden: &gitpoulpi_core::domain::RefFilter,
) -> Option<Vec<git2::Oid>> {
    let mut pushes = Vec::new();
    if hidden.is_empty() {
        for glob in ["refs/heads/*", "refs/tags/*", "refs/remotes/*"] {
            push_family(repo, glob, &mut pushes)?;
        }
        if repo.head_detached().unwrap_or(false) {
            pushes.push(peel(repo, repo.refname_to_id("HEAD").ok()?).ok()??);
        }
    } else {
        for tip in super::visible_tips(repo, hidden).ok()? {
            pushes.push(peel(repo, git2::Oid::from_bytes(&tip.0).ok()?).ok()??);
        }
    }
    (!pushes.is_empty()).then_some(pushes)
}

/// The whole order of `prepared_walk(repo, opts)`, from the commit-graph file; `None` when it cannot
/// be answered from it exactly.
pub(super) fn order(repo: &git2::Repository, opts: &LogOptions) -> Option<Vec<git2::Oid>> {
    order_from(repo, pushes(repo, opts)?)
}

/// [`order`] of the walk that starts from `pushes` (what [`pushes`] gives).
pub(super) fn order_from(
    repo: &git2::Repository,
    pushes: Vec<git2::Oid>,
) -> Option<Vec<git2::Oid>> {
    if !enabled() || repo.is_shallow() || repo.commondir().join("info/grafts").exists() {
        return None;
    }
    let graph = CommitGraphFile::open(&repo.commondir().join("objects"))?;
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

pub(crate) fn enabled() -> bool {
    !DISABLED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Turns the reader off (`xtask perf` measures libgit2's own walk with it off; the tests compare the
/// two). Process-wide.
pub fn set_enabled(on: bool) {
    DISABLED.store(!on, std::sync::atomic::Ordering::Relaxed);
}
