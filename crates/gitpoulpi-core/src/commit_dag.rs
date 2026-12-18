//! A memo of the commit graph for exact ahead/behind counts, shared by both backends.
//!
//! Each commit's parents are kept with its topological level (1 for a root, else one more than its
//! highest parent). Objects never change, so nothing in the memo goes stale; a backend adds the
//! commits it has not read yet ([`CommitDag::ensure`] reads them one by one through a callback,
//! [`CommitDag::insert_batch`] takes a batch read in one go) and the memo stays closed under
//! ancestry: a kept commit's parents are kept too.
//!
//! [`CommitDag::count`] walks the memo by decreasing level from both tips, painting what each side
//! reaches, and stops once every commit still queued is reached from both: a commit is only taken
//! once every commit above it is, so its paint is final, and nothing below a commit both sides
//! reach counts. The answer is the exact `rev-list --left-right --count tip...base`, with no
//! dependency on commit dates.
//!
//! Pure data: no I/O. Where the parents come from (libgit2, the commit-graph file, one
//! `git rev-list --parents`) and when the memo must not be used (a shallow repository, grafts,
//! replace refs) is the backend's business.

use std::collections::{BinaryHeap, HashMap};

use crate::domain::Oid;

/// Commits kept per repository; a bigger history is counted another way.
pub const MAX_NODES: usize = 2_000_000;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const BOTH: u8 = LEFT | RIGHT;
const TAKEN: u8 = 4;

/// Why commits could not be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DagError {
    /// A parent is neither kept nor given (or the callback could not read a commit).
    Missing,
    /// The history went past [`MAX_NODES`].
    TooBig,
}

#[derive(Default)]
pub struct CommitDag {
    index: HashMap<Oid, u32>,
    ids: Vec<Oid>,
    /// Per commit: its level and where its parents sit in `parents`.
    level: Vec<u32>,
    span: Vec<(u32, u32)>,
    parents: Vec<u32>,
    /// Whether a kept commit has this one as a parent (see [`CommitDag::heads`]).
    has_child: Vec<bool>,
    /// Walk scratch, all zero between walks.
    paint: Vec<u8>,
}

impl CommitDag {
    pub fn new() -> Self {
        Self::default()
    }

    /// Commits kept.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The node of a kept commit.
    pub fn node(&self, oid: &Oid) -> Option<u32> {
        self.index.get(oid).copied()
    }

    /// The kept commits no kept commit has as a parent: every kept commit is one of them or an
    /// ancestor of one, so they are what a read of newer commits excludes (`^<head>`).
    pub fn heads(&self) -> Vec<Oid> {
        self.ids
            .iter()
            .zip(&self.has_child)
            .filter(|(_, c)| !**c)
            .map(|(id, _)| *id)
            .collect()
    }

    /// Adds `oid` whose parents are all kept. The caller checked it is not kept yet.
    fn push(&mut self, oid: Oid, parents: &[Oid]) -> Result<u32, DagError> {
        if self.ids.len() >= MAX_NODES {
            return Err(DagError::TooBig);
        }
        let at = self.parents.len();
        let mut level = 1u32;
        for p in parents {
            let Some(&p) = self.index.get(p) else {
                self.parents.truncate(at);
                return Err(DagError::Missing);
            };
            level = level.max(self.level[p as usize] + 1);
            self.parents.push(p);
        }
        for k in at..self.parents.len() {
            let p = self.parents[k] as usize;
            self.has_child[p] = true;
        }
        let node = self.ids.len() as u32;
        self.ids.push(oid);
        self.level.push(level);
        self.span.push((at as u32, parents.len() as u32));
        self.has_child.push(false);
        self.paint.push(0);
        self.index.insert(oid, node);
        Ok(node)
    }

    /// The node of `oid`, reading it and every ancestor not yet kept through `read` (a commit's
    /// parents, `None` when it cannot be read).
    pub fn ensure(
        &mut self,
        oid: Oid,
        mut read: impl FnMut(Oid) -> Option<Vec<Oid>>,
    ) -> Result<u32, DagError> {
        if let Some(&i) = self.index.get(&oid) {
            return Ok(i);
        }
        // Depth first, a commit added once its parents are: (id, its parents once read).
        let mut stack: Vec<(Oid, Option<Vec<Oid>>)> = vec![(oid, None)];
        while let Some((id, parents)) = stack.pop() {
            if self.index.contains_key(&id) {
                continue;
            }
            match parents {
                None => {
                    let parents = read(id).ok_or(DagError::Missing)?;
                    let missing: Vec<Oid> = parents
                        .iter()
                        .filter(|p| !self.index.contains_key(*p))
                        .copied()
                        .collect();
                    stack.push((id, Some(parents)));
                    stack.extend(missing.into_iter().map(|p| (p, None)));
                }
                Some(parents) => {
                    self.push(id, &parents)?;
                }
            }
        }
        self.index.get(&oid).copied().ok_or(DagError::Missing)
    }

    /// Adds a batch of commits read together (`git rev-list --parents`, in any order): each one's
    /// parents are kept already or in the batch. On an error the commits added so far stay (each
    /// with all its parents), the rest are dropped.
    pub fn insert_batch(&mut self, batch: HashMap<Oid, Vec<Oid>>) -> Result<(), DagError> {
        let ids: Vec<Oid> = batch.keys().copied().collect();
        for id in ids {
            self.ensure(id, |c| batch.get(&c).cloned())?;
        }
        Ok(())
    }

    /// `(ahead, behind)`: the commits only `left` reaches, the commits only `right` reaches.
    pub fn count(&mut self, left: u32, right: u32) -> (u32, u32) {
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

/// Parses `git rev-list --parents` output: one commit per line, its id then its parents' ids.
/// `None` on a line that is not that.
pub fn parse_rev_list_parents(raw: &str) -> Option<HashMap<Oid, Vec<Oid>>> {
    let mut out = HashMap::new();
    for line in raw.lines() {
        let mut ids = line.split_ascii_whitespace();
        let Some(first) = ids.next() else { continue };
        let id = Oid::from_hex(first)?;
        let parents = ids.map(Oid::from_hex).collect::<Option<Vec<Oid>>>()?;
        out.insert(id, parents);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u32) -> Oid {
        let mut b = [0u8; 20];
        b[..4].copy_from_slice(&n.to_be_bytes());
        b[19] = 1;
        Oid(b)
    }

    /// The reference count: the commits each side reaches that the other does not.
    fn naive(graph: &HashMap<Oid, Vec<Oid>>, a: Oid, b: Oid) -> (u32, u32) {
        let reach = |from: Oid| {
            let mut seen = std::collections::HashSet::new();
            let mut stack = vec![from];
            while let Some(c) = stack.pop() {
                if seen.insert(c) {
                    stack.extend(graph[&c].iter().copied());
                }
            }
            seen
        };
        let (ra, rb) = (reach(a), reach(b));
        (
            ra.difference(&rb).count() as u32,
            rb.difference(&ra).count() as u32,
        )
    }

    fn random_history(n: u32, seed: &mut u64) -> HashMap<Oid, Vec<Oid>> {
        let mut next = move || {
            *seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (*seed >> 33) as u32
        };
        let mut graph = HashMap::new();
        for i in 0..n {
            let parents = match (i, next() % 10) {
                (0, _) | (_, 0) => vec![],
                (_, 1..=2) if i > 1 => vec![oid(next() % i), oid(next() % i)],
                _ => vec![oid(i - 1 - next() % i.min(3))],
            };
            graph.insert(oid(i), parents);
        }
        graph
    }

    #[test]
    fn counts_match_reachability_whether_read_one_by_one_or_in_batches() {
        let mut seed = 7;
        let graph = random_history(400, &mut seed);
        let mut one = CommitDag::new();
        let mut batched = CommitDag::new();
        // Two batches: the first 250 commits, then the rest (whose parents are kept or in it).
        let (old, new): (HashMap<_, _>, HashMap<_, _>) = graph
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .partition(|(k, _)| u32::from_be_bytes(k.0[..4].try_into().unwrap()) < 250);
        batched.insert_batch(old).unwrap();
        assert_eq!(batched.len(), 250);
        batched.insert_batch(new).unwrap();
        assert_eq!(batched.len(), 400);
        let mut pick = 3u64;
        for _ in 0..300 {
            pick = pick.wrapping_mul(6364136223846793005).wrapping_add(1);
            let (a, b) = (
                oid((pick >> 40) as u32 % 400),
                oid((pick >> 20) as u32 % 400),
            );
            let want = naive(&graph, a, b);
            let (la, lb) = (
                one.ensure(a, |c| graph.get(&c).cloned()).unwrap(),
                one.ensure(b, |c| graph.get(&c).cloned()).unwrap(),
            );
            assert_eq!(one.count(la, lb), want);
            let (la, lb) = (batched.node(&a).unwrap(), batched.node(&b).unwrap());
            assert_eq!(batched.count(la, lb), want);
        }
    }

    #[test]
    fn heads_are_the_commits_without_kept_children() {
        let mut dag = CommitDag::new();
        let graph: HashMap<Oid, Vec<Oid>> = [
            (oid(1), vec![]),
            (oid(2), vec![oid(1)]),
            (oid(3), vec![oid(1)]),
            (oid(4), vec![oid(2), oid(3)]),
            (oid(5), vec![oid(2)]),
        ]
        .into();
        dag.insert_batch(graph).unwrap();
        let mut heads = dag.heads();
        heads.sort_by_key(|o| o.0);
        assert_eq!(heads, vec![oid(4), oid(5)]);
    }

    #[test]
    fn a_batch_missing_a_parent_is_refused() {
        let mut dag = CommitDag::new();
        let graph: HashMap<Oid, Vec<Oid>> = [(oid(2), vec![oid(1)])].into();
        assert_eq!(dag.insert_batch(graph), Err(DagError::Missing));
        assert!(dag.is_empty());
    }

    #[test]
    fn rev_list_parents_lines_parse() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let c = "3".repeat(40);
        let raw = format!("{a} {b} {c}\n{b}\n{c}\n");
        let parsed = parse_rev_list_parents(&raw).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(
            parsed[&Oid::from_hex(&a).unwrap()],
            vec![Oid::from_hex(&b).unwrap(), Oid::from_hex(&c).unwrap()]
        );
        assert!(parse_rev_list_parents("not an id\n").is_none());
    }
}
