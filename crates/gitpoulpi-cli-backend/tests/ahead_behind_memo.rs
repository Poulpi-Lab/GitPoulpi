//! The system backend's ahead/behind memo (`src/ahead_behind.rs`) counted: a burst of counts (the
//! conflict check's base search, one per candidate branch) is one `git rev-list --parents`, a new
//! commit is one more read of that commit only, and a shallow clone or a replace ref leaves the
//! counts to a `rev-list` per pair. A binary of its own: the counters are process-wide.

use std::path::Path;

use gitpoulpi_cli_backend::{
    ahead_behind_memo_counts, ahead_behind_memo_len, ahead_behind_memo_read_commits,
    ahead_behind_memo_reads, total_spawn_count, SystemGitBackend,
};
use gitpoulpi_core::domain::{Oid, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_testkit::{isolate_process_env, BigHistory};

fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// `rev-list --left-right --count a...b`, the oracle.
fn oracle(root: &Path, a: Oid, b: Oid) -> (u32, u32) {
    let raw = git(
        root,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("{}...{}", a.to_hex(), b.to_hex()),
        ],
    );
    let mut n = raw.split_whitespace().map(|n| n.parse().unwrap());
    (n.next().unwrap(), n.next().unwrap())
}

fn branches(root: &Path) -> Vec<Oid> {
    git(
        root,
        &["for-each-ref", "--format=%(objectname)", "refs/heads"],
    )
    .lines()
    .map(|l| Oid::from_hex(l.trim()).unwrap())
    .collect()
}

fn commit_on_top(root: &Path, message: &str) {
    git(
        root,
        &[
            "-c",
            "user.name=Dev",
            "-c",
            "user.email=dev@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            message,
        ],
    );
}

#[test]
fn a_burst_of_counts_is_one_read_and_a_new_commit_one_more() {
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let root = dir.path().join("big");
    BigHistory {
        files: 30,
        commits: 3000,
        open_every: 100,
    }
    .build_in(&root)
    .unwrap();
    let backend = SystemGitBackend::new();
    let repo = RepoRef::from_root(&root);
    let main = backend.resolve(&repo, "main").unwrap();
    let tips = branches(&root);
    assert!(tips.len() > 50, "{} branches", tips.len());

    // Every branch against main, both ways: what a base search over every branch asks.
    let (reads, counted, spawned) = (
        ahead_behind_memo_reads(),
        ahead_behind_memo_counts(),
        total_spawn_count(),
    );
    let mut found = Vec::new();
    for tip in &tips {
        let ahead_behind = backend.ahead_behind(&repo, *tip, main).unwrap();
        let back = backend.ahead_behind(&repo, main, *tip).unwrap();
        assert_eq!(back, (ahead_behind.1, ahead_behind.0));
        found.push(ahead_behind);
    }
    assert_eq!(
        ahead_behind_memo_reads() - reads,
        1,
        "the history is read once"
    );
    assert_eq!(total_spawn_count() - spawned, 1, "one git process in all");
    assert_eq!(
        ahead_behind_memo_counts() - counted,
        2 * tips.len() as u64,
        "a count was left to a rev-list per pair"
    );
    for (k, tip) in tips.iter().enumerate().step_by(7) {
        assert_eq!(found[k], oracle(&root, *tip, main), "branch {k}");
    }
    let all: usize = git(&root, &["rev-list", "--count", "--all"])
        .trim()
        .parse()
        .unwrap();
    assert_eq!(ahead_behind_memo_len(&repo), all, "every commit read once");

    // A commit made since: one more read, of that commit only, and the counts right.
    commit_on_top(&root, "on top");
    let top = backend.resolve(&repo, "HEAD").unwrap();
    let open = tips[tips.len() - 1];
    let (reads, printed) = (ahead_behind_memo_reads(), ahead_behind_memo_read_commits());
    assert_eq!(
        backend.ahead_behind(&repo, top, open).unwrap(),
        oracle(&root, top, open)
    );
    assert_eq!(
        backend.ahead_behind(&repo, open, top).unwrap(),
        oracle(&root, open, top)
    );
    assert_eq!(ahead_behind_memo_reads() - reads, 1, "an incremental read");
    assert_eq!(
        ahead_behind_memo_read_commits() - printed,
        1,
        "git printed only the new commit"
    );
    assert_eq!(ahead_behind_memo_len(&repo), all + 1, "only the new commit");

    // A branch moved by a commit elsewhere: still one read, only what is new.
    git(&root, &["checkout", "-q", "-b", "side", "main~40"]);
    commit_on_top(&root, "side 1");
    commit_on_top(&root, "side 2");
    let side = backend.resolve(&repo, "side").unwrap();
    let (reads, printed) = (ahead_behind_memo_reads(), ahead_behind_memo_read_commits());
    assert_eq!(
        backend.ahead_behind(&repo, side, top).unwrap(),
        oracle(&root, side, top)
    );
    assert_eq!(ahead_behind_memo_reads() - reads, 1);
    assert_eq!(ahead_behind_memo_read_commits() - printed, 2);
    assert_eq!(ahead_behind_memo_len(&repo), all + 3);

    // A replace ref rewrites a parent for git: the memo steps aside.
    let counted = ahead_behind_memo_counts();
    let base = backend.resolve(&repo, "main~10").unwrap();
    let graft_onto = backend.resolve(&repo, "main~300").unwrap();
    git(
        &root,
        &["replace", "--graft", &base.to_hex(), &graft_onto.to_hex()],
    );
    assert_eq!(
        backend.ahead_behind(&repo, top, open).unwrap(),
        oracle(&root, top, open)
    );
    assert_eq!(ahead_behind_memo_counts(), counted, "replace ref: per pair");
    git(&root, &["pack-refs", "--all"]);
    assert!(!root
        .join(".git/refs/replace")
        .read_dir()
        .unwrap()
        .any(|e| e.unwrap().path().is_file()));
    assert_eq!(
        backend.ahead_behind(&repo, top, open).unwrap(),
        oracle(&root, top, open)
    );
    assert_eq!(
        ahead_behind_memo_counts(),
        counted,
        "packed replace ref: per pair"
    );
    git(&root, &["replace", "-d", &base.to_hex()]);
    assert_eq!(
        backend.ahead_behind(&repo, top, open).unwrap(),
        oracle(&root, top, open)
    );
    assert_eq!(ahead_behind_memo_counts(), counted + 1, "the memo again");

    // A shallow clone: git reads its cut parents, the memo does not answer.
    let shallow = dir.path().join("shallow");
    // `--depth` needs a URL (a plain path clones locally, whole); `file:///C:/...` on Windows.
    let url = format!(
        "file:///{}",
        root.display()
            .to_string()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    git(
        dir.path(),
        &[
            "clone",
            "-q",
            "--depth",
            "20",
            "--no-single-branch",
            &url,
            &shallow.to_string_lossy(),
        ],
    );
    let shallow_repo = RepoRef::from_root(&shallow);
    let counted = ahead_behind_memo_counts();
    let a = backend.resolve(&shallow_repo, "origin/main").unwrap();
    let b = backend.resolve(&shallow_repo, "origin/main~5").unwrap();
    assert_eq!(backend.ahead_behind(&shallow_repo, a, b).unwrap(), (5, 0));
    assert_eq!(ahead_behind_memo_counts(), counted);
    assert_eq!(ahead_behind_memo_len(&shallow_repo), 0);
}
