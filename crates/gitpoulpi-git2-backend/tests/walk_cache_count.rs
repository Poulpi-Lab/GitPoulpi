//! The kept Log walk (`reads/walk_cache.rs`) counted: the same walk asked again (another page, another
//! limit) walks nothing, and a moved tip walks once. A binary of its own, whose tests take turns: the walk
//! counter is process-wide.

use std::path::Path;

use gitpoulpi_core::domain::{LogOptions, Oid, RefFilter, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::{log_continued_walks, log_full_walks, Git2Backend};
use gitpoulpi_testkit::{isolate_process_env, BigHistory};

/// The counter and the kept walks are the process's: a test holds this from its first walk to its last count.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

#[test]
fn the_same_walk_asked_again_walks_nothing() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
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
    // A new commit moves a tip: the kept walk is continued (`walk_extend.rs`), not walked again.
    std::process::Command::new("git")
        .args(["commit", "-q", "--allow-empty", "-m", "new"])
        .current_dir(root)
        .output()
        .unwrap();
    let continued = log_continued_walks();
    for (skip, limit) in [(0, 500), (500, 500)] {
        let o = opts(true, skip, limit);
        assert_eq!(backend_page(&backend, root, &o), fresh_page(root, &o));
    }
    assert_eq!(
        log_full_walks(),
        walks,
        "the page after a commit walked again"
    );
    assert_eq!(log_continued_walks(), continued + 1);
    // A commit dated before its parent is not proven: walked again, once.
    std::process::Command::new("git")
        .args(["commit", "-q", "--allow-empty", "-m", "old"])
        .env("GIT_COMMITTER_DATE", "1500000000 +0000")
        .current_dir(root)
        .output()
        .unwrap();
    let o = opts(true, 500, 500);
    assert_eq!(backend_page(&backend, root, &o), fresh_page(root, &o));
    assert_eq!(log_full_walks(), walks + 1);
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_COMMITTER_DATE", "1700000000 +0000")
        .env("GIT_AUTHOR_DATE", "1700000000 +0000")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The repository a Log opens after a clone: refs packed by the clone, the checked-out branch and the
/// remote HEAD loose, then the fetch GitPoulpi runs on opening, whose `git maintenance run --auto` runs
/// `git pack-refs --all --auto` and packs the loose branches. No ref changed, so the next page must be
/// a slice of the walk the first page kept. Before, the kept walk was keyed on libgit2's ref listing
/// (loose refs first, then packed ones): packing reordered it, the key missed and End walked the whole
/// history again (about 410 ms on 50,000 commits). Branches made with equal dates on several commits
/// make the order of their tips matter, so the pages are also compared with a walk from scratch.
#[test]
fn packing_the_refs_keeps_the_walk() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let src = dir.path().join("src");
    BigHistory {
        files: 10,
        commits: 1200,
        open_every: 200,
    }
    .build_in(&src)
    .unwrap();
    let root = dir.path().join("work");
    let out = std::process::Command::new("git")
        .args(["clone", "-q", "--shared"])
        .arg(&src)
        .arg(&root)
        .output()
        .unwrap();
    assert!(out.status.success());
    let root = root.as_path();
    git(root, &["config", "user.name", "Dev"]);
    git(root, &["config", "user.email", "dev@example.com"]);
    // Branches whose tips share one date, some packed and some loose: libgit2 lists the loose ones
    // (`mid`, `zeta`) before the packed ones (`alpha`, `beta`, `main`) until everything is packed.
    for (name, base) in [
        ("alpha", "HEAD~90"),
        ("beta", "HEAD~60"),
        ("zeta", "HEAD~40"),
        ("mid", "HEAD~7"),
    ] {
        git(root, &["checkout", "-q", "-b", name, base]);
        git(root, &["commit", "-q", "--allow-empty", "-m", name]);
        if name == "beta" {
            git(root, &["pack-refs", "--all"]);
        }
    }
    git(root, &["checkout", "-q", "main"]);
    let backend = Git2Backend::new();
    let first = backend_page(&backend, root, &opts(true, 0, 300));
    assert_eq!(first, fresh_page(root, &opts(true, 0, 300)));
    let walks = log_full_walks();

    git(root, &["pack-refs", "--all"]);
    assert!(
        !root.join(".git/refs/heads/main").exists(),
        "the branches are packed now"
    );
    for (skip, limit) in [(300, 300), (600, 300), (0, 900)] {
        let o = opts(true, skip, limit);
        assert_eq!(backend_page(&backend, root, &o), fresh_page(root, &o));
    }
    assert_eq!(
        log_full_walks(),
        walks,
        "a page after the refs were packed walked the whole history again"
    );
    // The order itself does not depend on how the refs are stored: walked from scratch, the packed
    // repository gives the first page it gave with loose refs.
    gitpoulpi_git2_backend::forget_kept_log_walks();
    assert_eq!(backend_page(&backend, root, &opts(true, 0, 300)), first);
}
