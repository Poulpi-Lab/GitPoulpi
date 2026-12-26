//! `LogOptions::provisional`: the quick first page a client shows while the exact one is still being
//! walked. Both backends must give a page whose commits are real, whose loaded parents all come below
//! their loaded children, and the exact page for every read that is not an all-refs first page.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use crate::{FixtureRepo, TestRepoBuilder};
use gitpoulpi_core::domain::{CommitNode, LogOptions, Oid, RefFilter, RepoRef};
use gitpoulpi_core::GitBackend;

fn git_dated(root: &Path, args: &[&str], date: i64) -> String {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(root);
    crate::fixture::isolate_from_user_config(&mut cmd);
    let date = format!("{} +0000", 1_700_000_000 + date);
    cmd.env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date);
    let out = cmd.output().expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A commit with `parents` and `date`, nothing pointing at it.
fn commit_at(repo: &FixtureRepo, msg: &str, parents: &[&str], date: i64) -> String {
    let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let mut args = vec!["commit-tree", &tree, "-m", msg];
    for p in parents {
        args.push("-p");
        args.push(p);
    }
    git_dated(repo.root(), &args, date)
}

/// A history whose dates disagree with its shape. `M` (merge of `C` and `S`, 4000) is `main`; `C` (100)
/// is a child of `P` (3000), which a branch `p` points at too; `S` (2000) and `P` both descend from
/// `R` (1000). A walk by date meets `P` and `R` before `C`, their descendant.
fn skewed() -> FixtureRepo {
    let repo = TestRepoBuilder::new().with_initial().build();
    let r = commit_at(&repo, "R", &[], 1000);
    let p = commit_at(&repo, "P", &[&r], 3000);
    let c = commit_at(&repo, "C", &[&p], 100);
    let s = commit_at(&repo, "S", &[&r], 2000);
    let m = commit_at(&repo, "M", &[&c, &s], 4000);
    repo.git(&["update-ref", "refs/heads/main", &m]);
    repo.git(&["update-ref", "refs/heads/p", &p]);
    repo.git(&["update-ref", "refs/heads/side", &s]);
    repo
}

fn opts(limit: u32) -> LogOptions {
    LogOptions {
        all_refs: true,
        limit: Some(limit),
        ..LogOptions::default()
    }
}

fn provisional(limit: u32) -> LogOptions {
    LogOptions {
        provisional: true,
        ..opts(limit)
    }
}

fn read(backend: &dyn GitBackend, repo: &RepoRef, opts: &LogOptions) -> Vec<CommitNode> {
    backend.log(repo, opts).unwrap().nodes
}

fn ids(nodes: &[CommitNode]) -> Vec<Oid> {
    nodes.iter().map(|n| n.id).collect()
}

/// Every commit once, and every loaded parent below every loaded child.
fn assert_children_first(nodes: &[CommitNode]) {
    let place: HashMap<Oid, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    assert_eq!(place.len(), nodes.len(), "a commit twice in the page");
    for node in nodes {
        for parent in &node.parents {
            if let Some(at) = place.get(parent) {
                assert!(
                    place[&node.id] < *at,
                    "{} comes after its parent {}",
                    node.summary,
                    nodes[*at].summary
                );
            }
        }
    }
}

/// The page holds the commits of the exact one with the same fields, parents below children, even where
/// the dates say otherwise.
pub fn check_log_provisional_page_keeps_parents_below_children(backend: &dyn GitBackend) {
    let repo = skewed();
    let r = repo.repo_ref();
    let exact = read(backend, &r, &opts(100));
    let quick = read(backend, &r, &provisional(100));
    assert_eq!(quick.len(), exact.len());
    assert_children_first(&quick);
    // The same commits with the same fields, whatever the order.
    let by_id: HashMap<Oid, &CommitNode> = exact.iter().map(|n| (n.id, n)).collect();
    for node in &quick {
        let want = by_id.get(&node.id).expect("a commit the exact page has");
        assert_eq!(node.parents, want.parents);
        assert_eq!(node.summary, want.summary);
        assert_eq!(node.message, want.message);
        assert_eq!(node.author_name, want.author_name);
        assert_eq!(node.author_email, want.author_email);
        assert_eq!(node.timestamp, want.timestamp);
    }
    // The tip is first: nothing is above it.
    assert_eq!(quick[0].summary, "M");
}

/// A page shorter than the history: real, distinct commits of it, the newest ones, still in order.
pub fn check_log_provisional_short_page_is_a_valid_part_of_history(backend: &dyn GitBackend) {
    let repo = skewed();
    let r = repo.repo_ref();
    let exact: Vec<Oid> = ids(&read(backend, &r, &opts(100)));
    let quick = read(backend, &r, &provisional(3));
    assert_eq!(quick.len(), 3);
    assert_children_first(&quick);
    for node in &quick {
        assert!(exact.contains(&node.id));
    }
    assert_eq!(quick[0].summary, "M");
}

/// Several refs on one commit count it once: a page with enough history behind it is a full page. A short
/// one reads as the end of history (the status line then calls its length the total).
pub fn check_log_provisional_page_is_full_when_refs_share_a_tip(backend: &dyn GitBackend) {
    let repo = skewed();
    let main = repo.git(&["rev-parse", "main"]);
    for name in ["same-1", "same-2"] {
        repo.git(&["update-ref", &format!("refs/heads/{name}"), &main]);
    }
    let page = read(backend, &repo.repo_ref(), &provisional(4));
    assert_eq!(page.len(), 4, "a shared tip was counted more than once");
}

/// Only the first page of an all-refs walk is quick: any other read is the exact page.
pub fn check_log_provisional_is_exact_when_it_cannot_be_quick(backend: &dyn GitBackend) {
    let repo = skewed();
    let r = repo.repo_ref();
    let same = |a: LogOptions, b: LogOptions| {
        assert_eq!(
            ids(&read(backend, &r, &a)),
            ids(&read(backend, &r, &b)),
            "{a:?}"
        );
    };
    // A later page.
    same(
        LogOptions {
            skip: 2,
            ..provisional(2)
        },
        LogOptions { skip: 2, ..opts(2) },
    );
    // One branch's walk.
    same(
        LogOptions {
            all_refs: false,
            start_ref: Some("p".into()),
            limit: Some(100),
            provisional: true,
            ..LogOptions::default()
        },
        LogOptions {
            all_refs: false,
            start_ref: Some("p".into()),
            limit: Some(100),
            ..LogOptions::default()
        },
    );
    // A path filter.
    same(
        LogOptions {
            paths: vec!["initial".into()],
            ..provisional(100)
        },
        LogOptions {
            paths: vec!["initial".into()],
            ..opts(100)
        },
    );
}

/// The hidden refs leave the same commits out of a quick page.
pub fn check_log_provisional_honours_hidden_refs(backend: &dyn GitBackend) {
    let repo = skewed();
    let r = repo.repo_ref();
    let hidden = RefFilter {
        names: vec!["side".to_string()],
        ..RefFilter::default()
    };
    let exact = read(
        backend,
        &r,
        &LogOptions {
            hidden: hidden.clone(),
            ..opts(100)
        },
    );
    let quick = read(
        backend,
        &r,
        &LogOptions {
            hidden,
            ..provisional(100)
        },
    );
    assert_children_first(&quick);
    let mut a = ids(&exact);
    let mut b = ids(&quick);
    a.sort_by_key(|o| o.0);
    b.sort_by_key(|o| o.0);
    assert_eq!(a, b);
}

/// Two lines of two commits each, forked from `R` and merged by `M`, their dates interleaved: a walk by
/// date gives `M b2 a2 b1 a1 R`, the exact order keeps each line together (`M a2 a1 b2 b1 R`). The
/// shallow and grafted checks need this, since on a linear history both orders are the same and the
/// check could not fail.
fn interleaved() -> FixtureRepo {
    let repo = TestRepoBuilder::new().with_initial().build();
    let r = commit_at(&repo, "R", &[], 1000);
    let a1 = commit_at(&repo, "a1", &[&r], 1010);
    let b1 = commit_at(&repo, "b1", &[&r], 1011);
    let a2 = commit_at(&repo, "a2", &[&a1], 1012);
    let b2 = commit_at(&repo, "b2", &[&b1], 1013);
    let m = commit_at(&repo, "M", &[&a2, &b2], 2000);
    repo.git(&["update-ref", "refs/heads/main", &m]);
    repo
}

/// A shallow clone has a boundary a walk by date does not know: its page is the exact one.
pub fn check_log_provisional_of_a_shallow_clone_is_the_exact_page(backend: &dyn GitBackend) {
    let source = interleaved();
    let whole = RepoRef::from_root(source.root());
    // Where the exact order is git's `--topo-order` (system git) the date walk differs from it on this
    // history, so a shallow clone that still got the date walk would fail below. libgit2's exact order
    // is itself a date order, the same as the quick page here: the check can only fail for system git.
    if backend.name() == "system" {
        assert_ne!(
            ids(&read(backend, &whole, &provisional(100))),
            ids(&read(backend, &whole, &opts(100))),
            "the fixture's date walk differs from the exact order"
        );
    }
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("shallow");
    let mut cmd = Command::new("git");
    cmd.args(["clone", "-q", "--depth=3", "--no-local"])
        .arg(format!("file://{}", source.root().display()))
        .arg(&dest);
    crate::fixture::isolate_from_user_config(&mut cmd);
    assert!(cmd.status().unwrap().success());
    let r = RepoRef::from_root(&dest);
    let exact = read(backend, &r, &opts(100));
    assert!(dest.join(".git/shallow").exists(), "the clone is shallow");
    assert!(exact.len() >= 5, "the clone holds both lines");
    assert_eq!(ids(&read(backend, &r, &provisional(100))), ids(&exact));
}

/// Grafts rewrite parents the way a shallow boundary does: the page is the exact one.
pub fn check_log_provisional_with_grafts_is_the_exact_page(backend: &dyn GitBackend) {
    let source = interleaved();
    // `a1` becomes a root: its line no longer reaches `R`.
    let a1 = source.git(&["rev-parse", "main^1^"]);
    std::fs::write(source.root().join(".git/info/grafts"), format!("{a1}\n")).unwrap();
    let r = RepoRef::from_root(source.root());
    let exact = read(backend, &r, &opts(100));
    assert_eq!(ids(&read(backend, &r, &provisional(100))), ids(&exact));
}
