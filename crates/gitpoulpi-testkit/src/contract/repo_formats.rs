//! What a repository's own files change about its reads: a history cut short (`shallow`) beside a
//! commit-graph file that still holds the commits below the cut, and refs kept in reftables. Each is a
//! place where a library reading the files itself can part from git without failing.

use gitpoulpi_core::domain::{LogOptions, Oid, RepoRef};
use gitpoulpi_core::GitBackend;

use crate::TestRepoBuilder;

fn ids(raw: &str) -> Vec<Oid> {
    raw.lines()
        .map(|l| Oid::from_hex(l.trim()).expect("an id"))
        .collect()
}

fn log_ids(backend: &dyn GitBackend, repo: &RepoRef, all_refs: bool) -> Vec<Oid> {
    let opts = LogOptions {
        all_refs,
        ..LogOptions::default()
    };
    let graph = backend.log(repo, &opts).unwrap();
    graph.nodes.iter().map(|n| n.id).collect()
}

/// A repository made shallow after its commit-graph file was written (`git fetch --depth`): git
/// stops reading the file, whose parents run past the cut. The Log, the counts and the merge base
/// stop at the cut too.
pub fn check_a_shallow_history_ignores_its_commit_graph(backend: &dyn GitBackend) {
    let mut builder = TestRepoBuilder::new();
    for i in 0..8 {
        builder = builder.commit_file("a.txt", &format!("{i}\n"), &format!("c{i}"));
    }
    let repo = builder.build();
    let r = repo.repo_ref();
    let fork = repo.git(&["rev-parse", "HEAD~6"]);
    let side = repo.git(&[
        "commit-tree",
        "-p",
        fork.trim(),
        "-m",
        "side",
        "HEAD^{tree}",
    ]);
    repo.git(&["update-ref", "refs/heads/side", side.trim()]);
    repo.git(&["commit-graph", "write", "--reachable"]);
    let side = Oid::from_hex(side.trim()).unwrap();
    let main = ids(&repo.git(&["rev-parse", "HEAD"]))[0];
    assert_eq!(log_ids(backend, &r, false).len(), 8, "before the cut");
    assert_eq!(backend.ahead_behind(&r, main, side).unwrap(), (6, 1));

    // The cut, as a fetch with a depth records it: main and side each keep one parentless commit, so
    // they no longer share any.
    let cut = repo.git(&["rev-parse", "HEAD~2"]);
    let mut roots = [cut.trim().to_string(), side.to_hex()];
    roots.sort();
    std::fs::write(
        repo.root().join(".git/shallow"),
        format!("{}\n{}\n", roots[0], roots[1]),
    )
    .unwrap();
    assert!(repo.root().join(".git/objects/info/commit-graph").is_file());

    let head = ids(&repo.git(&["rev-list", "HEAD"]));
    assert_eq!(head.len(), 3, "git stops at the cut");
    assert_eq!(log_ids(backend, &r, false), head);
    let mut all = log_ids(backend, &r, true);
    let mut want = ids(&repo.git(&["rev-list", "--branches"]));
    all.sort_by_key(|id| id.0);
    want.sort_by_key(|id| id.0);
    assert_eq!(all, want);
    let opts = LogOptions {
        all_refs: true,
        ..LogOptions::default()
    };
    assert_eq!(backend.count_commits(&r, &opts).unwrap(), 4);

    assert_eq!(backend.merge_base(&r, main, side).unwrap(), None);
    assert_eq!(backend.ahead_behind(&r, main, side).unwrap(), (3, 1));
}

/// A repository whose refs live in reftables answers and changes like any other.
pub fn check_a_reftable_repository_reads_and_moves_refs(backend: &dyn GitBackend) {
    let Some(builder) = TestRepoBuilder::reftable() else {
        return;
    };
    let repo = builder
        .commit_file("a.txt", "one\n", "one")
        .commit_file("a.txt", "two\n", "two")
        .build();
    let r = repo.repo_ref();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo.git(&["tag", "v1"]);

    let found = backend.discover(repo.root()).unwrap();
    assert_eq!(found.head_branch.as_deref(), Some("main"));
    let listed = format!("{:?}", backend.refs(&r).unwrap());
    for name in ["main", "side", "v1"] {
        assert!(listed.contains(&format!("\"{name}\"")), "{name}: {listed}");
    }
    assert_eq!(
        log_ids(backend, &r, true),
        ids(&repo.git(&["rev-list", "--branches"]))
    );

    let at = Oid::from_hex(repo.git(&["rev-parse", "HEAD~1"]).trim()).unwrap();
    backend.branch_create(&r, "made", at).unwrap();
    assert_eq!(repo.git(&["rev-parse", "made"]).trim(), at.to_hex());
    std::fs::write(repo.root().join("a.txt"), "three\n").unwrap();
    repo.git(&["add", "a.txt"]);
    let made = backend.commit(&r, "three", &Default::default()).unwrap();
    assert_eq!(repo.git(&["rev-parse", "main"]).trim(), made.to_hex());
    assert!(backend.status(&r).unwrap().files.is_empty());
    repo.git(&["fsck", "--strict"]);
}
