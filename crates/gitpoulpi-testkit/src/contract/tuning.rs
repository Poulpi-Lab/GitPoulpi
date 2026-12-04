use crate::TestRepoBuilder;
use gitpoulpi_core::domain::{CommitGraphOutcome, CommitGraphState};
use gitpoulpi_core::GitBackend;

fn graph_bytes(root: &std::path::Path) -> Option<Vec<u8>> {
    std::fs::read(root.join(".git/objects/info/commit-graph")).ok()
}

/// `maintain_commit_graph` writes the single-file commit-graph once when it
/// is missing, leaves a fresh one untouched, writes it again once a branch
/// moves past it (a commit, a new branch on a new commit), and
/// `repo_tuning` reports the state in between.
pub fn check_commit_graph_is_written_once_and_kept_current(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::new()
        .commit("c1")
        .commit("c2")
        .commit("c3")
        .build();
    let r = repo.repo_ref();
    let state = |b: &dyn GitBackend| b.repo_tuning(&r).unwrap().commit_graph;
    assert_eq!(state(backend), CommitGraphState::Missing);
    assert_eq!(
        backend.maintain_commit_graph(&r).unwrap(),
        CommitGraphOutcome::Written
    );
    let written = graph_bytes(repo.root()).expect("the commit-graph file is written");
    assert_eq!(state(backend), CommitGraphState::Fresh);

    // Fresh: not written again, byte for byte the same file.
    assert_eq!(
        backend.maintain_commit_graph(&r).unwrap(),
        CommitGraphOutcome::Fresh
    );
    assert_eq!(graph_bytes(repo.root()).as_ref(), Some(&written));
    // A branch on a commit already in the file changes nothing.
    repo.git(&["branch", "side", "HEAD~1"]);
    assert_eq!(state(backend), CommitGraphState::Fresh);

    // A new commit: stale until the next pass writes it again.
    repo.git(&["commit", "-q", "--allow-empty", "-m", "c4"]);
    assert_eq!(state(backend), CommitGraphState::Stale);
    assert_eq!(
        backend.maintain_commit_graph(&r).unwrap(),
        CommitGraphOutcome::Written
    );
    assert_ne!(graph_bytes(repo.root()).as_ref(), Some(&written));
    assert_eq!(state(backend), CommitGraphState::Fresh);

    // A packed branch on a new commit counts the same as a loose one.
    repo.git(&["checkout", "-q", "-b", "packed"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "c5"]);
    repo.git(&["pack-refs", "--all"]);
    assert_eq!(state(backend), CommitGraphState::Stale);
    assert_eq!(
        backend.maintain_commit_graph(&r).unwrap(),
        CommitGraphOutcome::Written
    );
    assert_eq!(state(backend), CommitGraphState::Fresh);

    // A loose ref shadows the packed value of the same name: rewound past a
    // commit nothing reaches any more (so never in the file), the branch is
    // current once written, not stale for ever.
    repo.git(&["commit", "-q", "--allow-empty", "-m", "c6"]);
    repo.git(&["pack-refs", "--all"]);
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    repo.git(&["reflog", "expire", "--expire=now", "--all"]);
    backend.maintain_commit_graph(&r).unwrap();
    assert_eq!(state(backend), CommitGraphState::Fresh);
    assert_eq!(
        backend.maintain_commit_graph(&r).unwrap(),
        CommitGraphOutcome::Fresh
    );
}

/// `core.commitGraph = false` is respected: nothing is written and the pass
/// says why; another writer's lock is left alone; an unborn repository has
/// nothing to write.
pub fn check_commit_graph_respects_core_commit_graph_and_locks(backend: &dyn GitBackend) {
    let off = TestRepoBuilder::new()
        .commit("c1")
        .config("core.commitGraph", "false")
        .build();
    assert_eq!(
        backend.maintain_commit_graph(&off.repo_ref()).unwrap(),
        CommitGraphOutcome::Disabled
    );
    assert_eq!(graph_bytes(off.root()), None);

    let locked = TestRepoBuilder::new().commit("c1").build();
    let info = locked.root().join(".git/objects/info");
    std::fs::create_dir_all(&info).unwrap();
    std::fs::write(info.join("commit-graph.lock"), b"").unwrap();
    assert_eq!(
        backend.maintain_commit_graph(&locked.repo_ref()).unwrap(),
        CommitGraphOutcome::Busy
    );
    assert_eq!(graph_bytes(locked.root()), None);

    let unborn = TestRepoBuilder::new().build();
    assert_eq!(
        backend.maintain_commit_graph(&unborn.repo_ref()).unwrap(),
        CommitGraphOutcome::Fresh
    );
}

/// `repo_tuning` counts the index's entries.
pub fn check_repo_tuning_counts_the_index(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::new()
        .commit_file("a.txt", "a\n", "a")
        .commit_file("dir/b.txt", "b\n", "b")
        .commit_file("dir/c.txt", "c\n", "c")
        .build();
    let tuning = backend.repo_tuning(&repo.repo_ref()).unwrap();
    assert_eq!(tuning.index_entries, Some(3));
    assert!(!tuning.is_large());
}
