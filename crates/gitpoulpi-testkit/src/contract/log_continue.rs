//! The Log's pages after the history moved under a held first page: a commit, an amend, a branch on a
//! held commit, a fetch and a pull that fast-forward. The git2 backend continues the walk it kept for
//! the first page (`reads/walk_extend.rs`) instead of walking again; the system backend asks git
//! each time. Both must give what git itself gives now.

use std::path::Path;
use std::process::Command;

use crate::TestRepoBuilder;
use gitpoulpi_core::domain::{LogOptions, Oid};
use gitpoulpi_core::GitBackend;

fn git_at(root: &Path, args: &[&str], date: Option<i64>) -> String {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(root);
    crate::fixture::isolate_from_user_config(&mut cmd);
    if let Some(date) = date {
        let date = format!("{date} +0000");
        cmd.env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date);
    }
    let out = cmd.output().expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// What git lists now, every branch, tag and remote branch. The history is built so that the date
/// order (libgit2's) and the topological order (`git log --topo-order`, the system backend's) agree,
/// which is asserted too: then both backends must answer exactly this.
fn expected(root: &Path) -> Vec<Oid> {
    let list = |order: &str| -> Vec<Oid> {
        git_at(
            root,
            &["rev-list", "--branches", "--tags", "--remotes", order],
            None,
        )
        .lines()
        .map(|l| Oid::from_hex(l).expect("an id"))
        .collect()
    };
    let date = list("--date-order");
    assert_eq!(date, list("--topo-order"), "the fixture orders one way");
    date
}

/// The first page, then `op`, then the pages after it and the whole Log equal to [`expected`].
pub fn check_log_pages_after_a_commit_amend_branch_and_fetch(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::new().with_initial().build();
    let root = repo.root().to_path_buf();
    let repo_ref = repo.repo_ref();
    let mut t: i64 = 1_900_000_000;
    let commit = |root: &Path, msg: &str, t: &mut i64| {
        *t += 60;
        git_at(
            root,
            &["commit", "-q", "--allow-empty", "-m", msg],
            Some(*t),
        );
    };
    for i in 0..8 {
        commit(&root, &format!("c{i}"), &mut t);
    }
    // A side branch older than everything after its fork point: both orders put it in one place.
    git_at(&root, &["branch", "side", "HEAD~5"], None);
    let side_tip = git_at(&root, &["rev-parse", "side"], None);
    let side_date: i64 = git_at(&root, &["log", "-1", "--format=%ct", "side"], None)
        .parse()
        .unwrap();
    let side = git_at(
        &root,
        &["commit-tree", "-p", &side_tip, "-m", "side", "HEAD^{tree}"],
        Some(side_date + 30),
    );
    git_at(&root, &["update-ref", "refs/heads/side", &side], None);
    git_at(
        &root,
        &["update-ref", "refs/remotes/origin/main", "main"],
        None,
    );

    let opts = |skip: u32, limit: Option<u32>| LogOptions {
        limit,
        skip,
        all_refs: true,
        ..LogOptions::default()
    };
    let ids = |o: &LogOptions| -> Vec<Oid> {
        backend
            .log(&repo_ref, o)
            .unwrap()
            .nodes
            .iter()
            .map(|n| n.id)
            .collect()
    };
    let mut step = |what: &str, op: &mut dyn FnMut(&Path, &mut i64)| {
        assert_eq!(
            ids(&opts(0, Some(4))),
            expected(&root)[..4],
            "{what}: before"
        );
        op(&root, &mut t);
        let want = expected(&root);
        assert_eq!(ids(&opts(4, Some(4))), want[4..8], "{what}: the next page");
        assert_eq!(ids(&opts(0, Some(4))), want[..4], "{what}: the first page");
        assert_eq!(ids(&opts(0, None)), want, "{what}: the whole Log");
    };
    step("a commit", &mut |root, t| commit(root, "new", t));
    step("an amend", &mut |root, t| {
        *t += 60;
        git_at(
            root,
            &["commit", "-q", "--amend", "--allow-empty", "-m", "amended"],
            Some(*t),
        );
    });
    step("a branch on a held commit", &mut |root, _| {
        git_at(root, &["branch", "topic", "HEAD~3"], None);
    });
    step("a fetch that fast-forwards", &mut |root, t| {
        let mut tip = git_at(root, &["rev-parse", "main"], None);
        for i in 0..2 {
            *t += 60;
            tip = git_at(
                root,
                &[
                    "commit-tree",
                    "-p",
                    &tip,
                    "-m",
                    &format!("up {i}"),
                    "HEAD^{tree}",
                ],
                Some(*t),
            );
        }
        git_at(
            root,
            &["update-ref", "refs/remotes/origin/main", &tip],
            None,
        );
    });
    step("a pull that fast-forwards", &mut |root, _| {
        git_at(root, &["merge", "-q", "--ff-only", "origin/main"], None);
    });
}
