//! The kept Log walk (`reads/walk_cache.rs`): a page served from a kept order is exactly the page a fresh
//! walk gives, before and after the refs move, get packed, HEAD detaches or a commit lands.

use std::path::Path;

use gitpoulpi_core::domain::{LogOptions, Oid, RefFilter, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};

/// The walk the backend runs without the kept order, done here from scratch every time: libgit2's
/// date + topological walk from every branch, tag and remote branch (and a detached HEAD), `skip` dropped.
fn fresh_page(root: &Path, opts: &LogOptions) -> Vec<Oid> {
    let repo = git2::Repository::open(root).unwrap();
    let mut walk = repo.revwalk().unwrap();
    if opts.all_refs {
        // Each family in name order, as the backend pushes it (never libgit2's listing order, which
        // puts the loose refs first).
        for glob in ["refs/heads/*", "refs/tags/*", "refs/remotes/*"] {
            let mut names: Vec<String> = repo
                .references_glob(glob)
                .unwrap()
                .map(|r| r.unwrap().name().unwrap().to_string())
                .collect();
            names.sort();
            for name in names {
                // A tag of a tree or a blob starts nothing, as with `push_glob`.
                let _ = walk.push_ref(&name);
            }
        }
        if repo.head_detached().unwrap_or(false) {
            walk.push_head().unwrap();
        }
    } else {
        walk.push_head().unwrap();
    }
    walk.set_sorting(git2::Sort::TIME | git2::Sort::TOPOLOGICAL)
        .unwrap();
    walk.skip(opts.skip as usize)
        .take(opts.limit.map_or(usize::MAX, |l| l as usize))
        .map(|id| Oid::from_hex(&id.unwrap().to_string()).unwrap())
        .collect()
}

fn opts(all_refs: bool, skip: u32, limit: u32) -> LogOptions {
    LogOptions {
        limit: Some(limit),
        skip,
        start_ref: None,
        all_refs,
        paths: Vec::new(),
        use_mailmap: false,
        hidden: RefFilter::default(),
        provisional: false,
    }
}

fn backend_page(backend: &Git2Backend, root: &Path, o: &LogOptions) -> Vec<Oid> {
    let repo = RepoRef::from_root(root);
    backend
        .log(&repo, o)
        .unwrap()
        .nodes
        .into_iter()
        .map(|n| n.id)
        .collect()
}

/// Every page of a few page sizes, both walk kinds, compared with a fresh walk.
fn assert_pages_match(backend: &Git2Backend, root: &Path, what: &str) {
    for all in [true, false] {
        for size in [7u32, 50, 1000] {
            let mut skip = 0;
            loop {
                let o = opts(all, skip, size);
                let want = fresh_page(root, &o);
                assert_eq!(
                    backend_page(backend, root, &o),
                    want,
                    "{what}: all_refs {all}, skip {skip}, limit {size}"
                );
                if want.len() < size as usize {
                    break;
                }
                skip += size;
            }
        }
    }
}

/// Same-second commits (the fixtures' fixed date) on several branches, merges among them.
fn tie_heavy() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    for b in 0..6 {
        repo.git(&["checkout", "-q", "-b", &format!("b{b}"), &main]);
        for c in 0..5 {
            std::fs::write(repo.root().join(format!("b{b}-{c}.txt")), "x\n").unwrap();
            repo.git(&["add", "-A"]);
            repo.git(&["commit", "-q", "-m", &format!("b{b} c{c}")]);
        }
        if b % 2 == 0 {
            repo.git(&["checkout", "-q", &main]);
            repo.git(&[
                "merge",
                "-q",
                "--no-ff",
                "-m",
                &format!("merge b{b}"),
                &format!("b{b}"),
            ]);
        }
    }
    repo.git(&["checkout", "-q", &main]);
    repo.git(&["tag", "t1", "b1"]);
    repo
}

#[test]
fn a_kept_walk_serves_the_pages_a_fresh_walk_gives_as_the_refs_move() {
    let repo = tie_heavy();
    let root = repo.root();
    let backend = Git2Backend::new();
    assert_pages_match(&backend, root, "first walk");

    repo.git(&["branch", "late", "b3~2"]);
    assert_pages_match(&backend, root, "a branch made");
    repo.git(&["branch", "-D", "b5"]);
    assert_pages_match(&backend, root, "a branch deleted");
    repo.git(&["branch", "-f", "b4", "b1"]);
    assert_pages_match(&backend, root, "a branch moved");
    repo.git(&["pack-refs", "--all"]);
    assert_pages_match(&backend, root, "the refs packed");
    repo.git(&["update-ref", "refs/heads/b2", "b0"]);
    assert_pages_match(&backend, root, "a packed branch made loose again");
    repo.git(&["checkout", "-q", "--detach", "b3~1"]);
    std::fs::write(root.join("detached.txt"), "d\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "on a detached HEAD"]);
    assert_pages_match(&backend, root, "a commit on a detached HEAD");
    repo.git(&["tag", "-d", "t1"]);
    assert_pages_match(&backend, root, "a tag deleted");
}
