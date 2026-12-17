//! The kept Log walk (`reads/walk_cache.rs`) counted: the same walk asked again (another page, another
//! limit) walks nothing, and a moved tip walks once. A binary of its own: the walk counter is process-wide.

use std::path::Path;

use gitpoulpi_core::domain::{LogOptions, Oid, RefFilter, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::{log_full_walks, Git2Backend};
use gitpoulpi_testkit::{isolate_process_env, BigHistory};

/// The walk the backend ran before the kept order, done here from scratch every time: libgit2's date +
/// topological walk from every branch, tag and remote branch (and a detached HEAD), `skip` dropped.
fn fresh_page(root: &Path, opts: &LogOptions) -> Vec<Oid> {
    let repo = git2::Repository::open(root).unwrap();
    let mut walk = repo.revwalk().unwrap();
    if opts.all_refs {
        let _ = walk.push_glob("refs/heads/*");
        let _ = walk.push_glob("refs/tags/*");
        let _ = walk.push_glob("refs/remotes/*");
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

#[test]
fn the_same_walk_asked_again_walks_nothing() {
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    BigHistory {
        files: 30,
        commits: 3000,
        open_every: 500,
    }
    .build_in(dir.path())
    .unwrap();
    let root = dir.path();
    let backend = Git2Backend::new();
    let first = backend_page(&backend, root, &opts(true, 0, 500));
    assert_eq!(first, fresh_page(root, &opts(true, 0, 500)));
    let walks = log_full_walks();
    // The next pages, and the first page with another limit (a refresh as deep as the list scrolled).
    for (skip, limit) in [(500, 500), (1000, 500), (2500, 1000), (0, 2000)] {
        let o = opts(true, skip, limit);
        assert_eq!(backend_page(&backend, root, &o), fresh_page(root, &o));
    }
    assert_eq!(
        log_full_walks(),
        walks,
        "a page of a kept walk walked again"
    );
    // GitPoulpi's own refs (the remote-tag mirror a fetch writes, the undo journal) start no walk.
    std::process::Command::new("git")
        .args(["update-ref", "refs/gitpoulpi/undo/1/0", "HEAD~3"])
        .current_dir(root)
        .output()
        .unwrap();
    let o = opts(true, 1500, 500);
    assert_eq!(backend_page(&backend, root, &o), fresh_page(root, &o));
    assert_eq!(log_full_walks(), walks, "a bookkeeping ref walked again");
    // A new commit moves a tip: walked again, once.
    std::process::Command::new("git")
        .args(["commit", "-q", "--allow-empty", "-m", "new"])
        .current_dir(root)
        .output()
        .unwrap();
    let o = opts(true, 0, 500);
    assert_eq!(backend_page(&backend, root, &o), fresh_page(root, &o));
    assert_eq!(log_full_walks(), walks + 1);
}
