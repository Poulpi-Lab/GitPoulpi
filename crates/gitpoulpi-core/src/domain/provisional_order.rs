//! The order of a provisional Log page (`LogOptions::provisional`).
//!
//! A walk by commit date streams (no generation numbers, no whole-history sort), but a date is only a
//! hint: a commit made on a clock that was behind, or a ref that points at a parent, makes the walk
//! give a parent before a child it also reaches. The lane model of the graph needs every loaded parent
//! below its loaded children, so the streamed page is put in order here.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use super::{CommitNode, Oid};

/// `nodes` with every loaded parent after every loaded child of it, keeping the walk's order wherever
/// that allows: the commit emitted next is the earliest of the walk's own order among those whose
/// loaded children are all emitted. A parent that is not in `nodes` (past the page) constrains nothing.
/// The same commits come out, each once; an id met twice keeps its first place.
pub fn provisional_order(nodes: Vec<CommitNode>) -> Vec<CommitNode> {
    let mut seen = HashSet::with_capacity(nodes.len());
    let nodes: Vec<CommitNode> = nodes.into_iter().filter(|n| seen.insert(n.id)).collect();
    let at: HashMap<Oid, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    let loaded_parents = |node: &CommitNode| -> Vec<usize> {
        let mut parents: Vec<usize> = node
            .parents
            .iter()
            .filter_map(|p| at.get(p))
            .copied()
            .collect();
        parents.sort_unstable();
        parents.dedup();
        parents
    };
    // How many loaded commits still have to come out before `i` (its loaded children).
    let mut waiting = vec![0usize; nodes.len()];
    for node in &nodes {
        for p in loaded_parents(node) {
            waiting[p] += 1;
        }
    }
    let mut ready: BinaryHeap<Reverse<usize>> = (0..nodes.len())
        .filter(|&i| waiting[i] == 0)
        .map(Reverse)
        .collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(Reverse(i)) = ready.pop() {
        order.push(i);
        for p in loaded_parents(&nodes[i]) {
            waiting[p] -= 1;
            if waiting[p] == 0 {
                ready.push(Reverse(p));
            }
        }
    }
    let mut slots: Vec<Option<CommitNode>> = nodes.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> Oid {
        let mut raw = [0u8; 20];
        raw[0] = n;
        Oid(raw)
    }

    fn node(n: u8, parents: &[u8]) -> CommitNode {
        CommitNode {
            id: id(n),
            parents: parents.iter().map(|p| id(*p)).collect(),
            summary: n.to_string(),
            message: n.to_string(),
            author_name: String::new(),
            author_email: String::new(),
            timestamp: 0,
            refs: Vec::new(),
        }
    }

    fn ids(nodes: &[CommitNode]) -> Vec<u8> {
        nodes.iter().map(|n| n.id.0[0]).collect()
    }

    #[test]
    fn an_order_that_already_has_children_first_is_kept() {
        let page = vec![node(1, &[2]), node(3, &[2]), node(2, &[4]), node(5, &[])];
        assert_eq!(ids(&provisional_order(page)), vec![1, 3, 2, 5]);
    }

    #[test]
    fn a_parent_the_walk_gave_before_its_child_goes_below_it() {
        // 3 is the tip, 2 its parent, 1 the root; the walk gave 2, 1, 3 (clock skew).
        let page = vec![node(2, &[1]), node(1, &[]), node(3, &[2])];
        assert_eq!(ids(&provisional_order(page)), vec![3, 2, 1]);
    }

    #[test]
    fn what_can_stay_where_the_walk_put_it_stays() {
        // 9 is unrelated to the skewed chain and keeps its place ahead of it.
        let page = vec![node(2, &[1]), node(9, &[]), node(1, &[]), node(3, &[2])];
        assert_eq!(ids(&provisional_order(page)), vec![9, 3, 2, 1]);
    }

    #[test]
    fn a_parent_outside_the_page_constrains_nothing() {
        let page = vec![node(1, &[77]), node(2, &[1])];
        assert_eq!(ids(&provisional_order(page)), vec![2, 1]);
    }

    #[test]
    fn a_merge_with_both_parents_loaded_is_above_both() {
        let page = vec![node(2, &[4]), node(3, &[4]), node(4, &[]), node(1, &[2, 3])];
        assert_eq!(ids(&provisional_order(page)), vec![1, 2, 3, 4]);
    }

    #[test]
    fn a_commit_met_twice_is_kept_once() {
        let page = vec![node(1, &[2]), node(2, &[]), node(1, &[2])];
        assert_eq!(ids(&provisional_order(page)), vec![1, 2]);
    }

    #[test]
    fn random_pages_come_out_complete_and_children_first() {
        // A tiny deterministic generator: shuffled random DAGs must come out valid and complete.
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..200 {
            let n = 2 + (next() % 40) as u8;
            // Commit `i` has parents among the larger numbers, so number 0 is a tip.
            let mut page: Vec<CommitNode> = (0..n)
                .map(|i| {
                    let mut parents = Vec::new();
                    for _ in 0..(next() % 3) {
                        if i + 1 < n {
                            let p = i + 1 + (next() % u64::from(n - i - 1)) as u8;
                            if !parents.contains(&p) {
                                parents.push(p);
                            }
                        }
                    }
                    node(i, &parents)
                })
                .collect();
            for i in (1..page.len()).rev() {
                page.swap(i, (next() % (i as u64 + 1)) as usize);
            }
            let out = provisional_order(page.clone());
            assert_eq!(out.len(), page.len());
            let place: HashMap<Oid, usize> =
                out.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
            assert_eq!(place.len(), page.len(), "every commit once");
            for c in &out {
                for p in &c.parents {
                    if let Some(at) = place.get(p) {
                        assert!(place[&c.id] < *at, "{:?} before its parent {:?}", c.id, p);
                    }
                }
            }
        }
    }
}
