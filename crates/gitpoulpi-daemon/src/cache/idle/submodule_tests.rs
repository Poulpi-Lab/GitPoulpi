//! The idle poll of a repository with submodules (see `tests.rs` for the rest).

use std::time::Duration;

use serde_json::Value;

use super::tests::{read, tick};
use crate::cache::ReadCache;
use gitpoulpi_core::domain::{OperationKind, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

fn fixture() -> FixtureRepo {
    gitpoulpi_testkit::allow_file_submodules();
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "first")
        .unwrap()
        .with_submodule("libs/lib")
        .unwrap()
        .build()
}

fn list(cache: &ReadCache, backend: &dyn GitBackend, repo: &RepoRef) -> Value {
    read(cache, backend, repo, OperationKind::Submodules)
}

/// A repository with a submodule is idle like any other: its status and its
/// submodule list are read from memory poll after poll (before, the list was
/// never kept and the status was read every time). Falsified by returning
/// `None` for a repository with submodules again (every read misses), and by
/// leaving `Submodules` out of `is_idle_read` (the list misses).
#[test]
fn an_idle_poll_of_a_repository_with_submodules_runs_no_backend_read() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    let commands = [
        OperationKind::Status,
        OperationKind::Submodules,
        OperationKind::Stashes,
    ];
    let poll = || -> Vec<Value> {
        commands
            .iter()
            .map(|c| read(&cache, &backend, &repo, *c))
            .collect()
    };
    poll();
    tick();
    let first = poll();
    let (hits, misses) = (cache.hits(), cache.misses());
    for n in 1..=3u64 {
        assert_eq!(poll(), first, "poll {n}");
        assert_eq!(
            (cache.hits(), cache.misses()),
            (hits + n * commands.len() as u64, misses),
            "poll {n}: an unchanged repository with a submodule is read from memory"
        );
    }
}

/// What happens inside a checked-out submodule is read again at the next
/// poll: an edit, a new file, a commit made in it, and a change of the
/// parent's own tree. Falsified by stamping only the parent's listings (the
/// submodule's changes are missed).
#[test]
fn an_outside_change_inside_a_submodule_is_read_at_the_next_poll() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    let sub = fixture.root().join("libs/lib");
    let status = |cache: &ReadCache| read(cache, &backend, &repo, OperationKind::Status);
    // What the two reads answer together: the list names the submodule's head,
    // the status what is dirty in it.
    // Read twice: the second time stores them, so that each change below is
    // made over stored answers.
    let state = |cache: &ReadCache| {
        let answers = (list(cache, &backend, &repo), status(cache));
        assert_eq!((list(cache, &backend, &repo), status(cache)), answers);
        answers
    };
    state(&cache);
    let clean = state(&cache);
    assert_eq!(state(&cache), clean);

    // Same size, new content.
    std::fs::write(sub.join("lib.txt"), "libraty\n").unwrap();
    tick();
    let edited = state(&cache);
    assert_ne!(edited, clean, "an edit inside the submodule");
    assert_ne!(
        edited.1, clean.1,
        "the parent's status shows the dirty submodule"
    );

    let git_in_sub = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(&sub)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    git_in_sub(&["checkout", "--", "lib.txt"]);
    tick();
    assert_eq!(state(&cache), clean, "clean again");

    std::fs::write(sub.join("new.txt"), "n\n").unwrap();
    tick();
    let untracked = state(&cache);
    assert_ne!(untracked.1, clean.1, "a new file inside the submodule");
    std::fs::remove_file(sub.join("new.txt")).unwrap();
    tick();
    assert_eq!(state(&cache), clean);

    // A commit made in the submodule: its head moves from what the parent records.
    std::fs::write(sub.join("lib.txt"), "second\n").unwrap();
    git_in_sub(&["commit", "-qam", "second"]);
    tick();
    let moved = state(&cache);
    assert_ne!(
        moved.0, clean.0,
        "a commit inside the submodule moves its head"
    );

    // The parent's own tree still counts.
    std::fs::write(fixture.root().join("a.txt"), "two\n").unwrap();
    tick();
    assert!(status(&cache).to_string().contains("a.txt"));
}

/// A submodule that is not checked out is an empty folder: checking it out
/// shows at the next poll.
#[test]
fn checking_out_a_submodule_is_read_at_the_next_poll() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    fixture.git(&["submodule", "deinit", "-f", "libs/lib"]);
    tick();
    let before = list(&cache, &backend, &repo);
    assert_eq!(list(&cache, &backend, &repo), before);
    fixture.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "update",
        "--init",
    ]);
    tick();
    assert_ne!(
        list(&cache, &backend, &repo),
        before,
        "the submodule is back"
    );
}

/// The status and the submodule list of one poll walk the working tree once
/// between them, not once each (the walk is the cost of an idle poll that
/// grows with the tree). Falsified by calling `tree_stamp` directly from
/// `idle_fingerprint`: two walks a poll.
#[test]
fn the_status_and_the_submodule_list_of_a_poll_share_one_walk() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    // The racy rule on (the reuse is off without it), files old enough to trust.
    let cache = ReadCache::with_racy_window(Duration::from_millis(30));
    std::thread::sleep(Duration::from_millis(100));
    let poll = || {
        read(&cache, &backend, &repo, OperationKind::Status);
        read(&cache, &backend, &repo, OperationKind::Submodules);
    };
    poll();
    std::thread::sleep(Duration::from_millis(250));
    poll();
    std::thread::sleep(Duration::from_millis(250));
    let (hits, walks) = (cache.hits(), cache.tree_walks());
    poll();
    assert_eq!(cache.hits(), hits + 2, "both answered from memory");
    assert_eq!(cache.tree_walks(), walks + 1, "one walk for the two reads");
}

/// A list this reader does not follow is never taken for "no submodule": the
/// stamp is refused and the reads run.
#[test]
fn a_submodule_list_that_is_not_plain_refuses_the_stamp() {
    let dir = tempfile::tempdir().unwrap();
    let paths = |text: &[u8]| {
        std::fs::write(dir.path().join(".gitmodules"), text).unwrap();
        super::submodule_paths(dir.path())
    };
    let one = |path: &str| Some(vec![path.to_string()]);
    assert_eq!(
        paths(b"[submodule \"a\"]\n\tpath = libs/a\n"),
        one("libs/a")
    );
    assert_eq!(
        paths(b"[submodule \"a\"]\r\n\tPath=libs/a\r\n"),
        one("libs/a")
    );
    assert_eq!(
        paths(b"[submodule \"a\"] path = \"my lib\"\n"),
        one("my lib")
    );
    assert_eq!(paths(b"path = libs/a # note\n"), None);
    assert_eq!(paths(b"path = \"libs/\\303\\251\"\n"), None);
    assert_eq!(paths(b"path = libs/\xff\n"), None, "not UTF-8");
    std::fs::remove_file(dir.path().join(".gitmodules")).unwrap();
    assert_eq!(super::submodule_paths(dir.path()), Some(Vec::new()));
}
