//! The ahead/behind memo (`reads/ahead_behind.rs`) counted: a burst of counts (the conflict check's
//! base search, one per candidate branch) reads each commit once, a new commit adds one, and a
//! shallow repository is left to libgit2's walk. A binary of its own: the counters are process-wide.

use std::path::Path;

use gitpoulpi_core::domain::{Oid, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::{ahead_behind_memo_counts, ahead_behind_memo_len, Git2Backend};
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

#[test]
fn a_burst_of_counts_reads_each_commit_once() {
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
    let backend = Git2Backend::new();
    let repo = RepoRef::from_root(&root);
    let main = backend.resolve(&repo, "main").unwrap();
    let tips = branches(&root);
    assert!(tips.len() > 50, "{} branches", tips.len());

    // Every branch against main, both ways: what a base search over every branch asks.
    let counted = ahead_behind_memo_counts();
    for (k, tip) in tips.iter().enumerate() {
        let found = backend.ahead_behind(&repo, *tip, main).unwrap();
        let back = backend.ahead_behind(&repo, main, *tip).unwrap();
        assert_eq!(back, (found.1, found.0));
        if k % 7 == 0 {
            assert_eq!(found, oracle(&root, *tip, main), "branch {k}");
        }
    }
    assert_eq!(
        ahead_behind_memo_counts() - counted,
        2 * tips.len() as u64,
        "a count was left to libgit2's walk"
    );
    let all: usize = git(&root, &["rev-list", "--count", "--branches"])
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        ahead_behind_memo_len(&repo),
        all,
        "each commit the branches reach is read once"
    );

    // A commit made since: one more read, the counts right.
    git(
        &root,
        &[
            "-c",
            "user.name=Dev",
            "-c",
            "user.email=dev@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "on top",
        ],
    );
    let top = backend.resolve(&repo, "HEAD").unwrap();
    let open = tips[tips.len() - 1];
    assert_eq!(
        backend.ahead_behind(&repo, top, open).unwrap(),
        oracle(&root, top, open)
    );
    assert_eq!(ahead_behind_memo_len(&repo), all + 1);

    // A shallow clone: libgit2 reads its grafted parents, the memo does not answer.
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
