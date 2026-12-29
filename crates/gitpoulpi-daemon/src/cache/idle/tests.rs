//! The idle poll's reads: answered from memory while nothing changed
//! (counted: a hit runs no backend call), read again after any change made
//! outside the daemon.

use std::time::Duration;

use serde_json::Value;

use crate::cache::ReadCache;
use crate::dispatch::dispatch_cached;
use gitpoulpi_core::domain::{OperationKind, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_ipc::Request;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

/// What the link's poll reads besides `Log` and `Refs` (`collect_refresh`).
const POLL: [OperationKind; 8] = [
    OperationKind::Status,
    OperationKind::Stashes,
    OperationKind::Remotes,
    OperationKind::SshCommand,
    OperationKind::RepoConfig,
    OperationKind::RepoTuning,
    OperationKind::ConflictEntries,
    OperationKind::OperationState,
];

pub(super) fn read(
    cache: &ReadCache,
    backend: &dyn GitBackend,
    repo: &RepoRef,
    command: OperationKind,
) -> Value {
    let request = Request {
        id: 1,
        session: "idle-cache-test".into(),
        repo: Some(repo.id.clone()),
        command,
        args: serde_json::json!({}),
    };
    dispatch_cached(cache, backend, &request)
        .response
        .result
        .unwrap_or_else(|e| panic!("{command:?} failed: {}", e.message))
}

/// File times tick coarsely on some file systems.
pub(super) fn tick() {
    std::thread::sleep(Duration::from_millis(60));
}

fn fixture() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "first")
        .unwrap()
        .commit_file("src/lib.rs", "fn a() {}\n", "second")
        .unwrap()
        .build()
}

fn paths(status: &Value) -> Vec<String> {
    let mut out: Vec<String> = status["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().replace('\\', "/"))
        .collect();
    out.sort();
    out
}

/// The reply says whether the backend ran: an idle poll answered from memory
/// asks for no trim of the allocator (`crate::memory`), however long the
/// stamp of a big tree took.
#[test]
fn a_poll_answered_from_memory_did_not_run() {
    let fixture = fixture();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    let ran = |command| {
        let request = Request {
            id: 1,
            session: "idle-cache-test".into(),
            repo: Some(fixture.repo_ref().id.clone()),
            command,
            args: serde_json::json!({}),
        };
        crate::dispatch::dispatch_cached_reply(&cache, &backend, &request).ran()
    };
    assert!(ran(OperationKind::Status), "the first read runs");
    ran(OperationKind::Status);
    assert!(!ran(OperationKind::Status), "nothing changed");
    std::fs::write(fixture.root().join("a.txt"), "two\n").unwrap();
    tick();
    assert!(ran(OperationKind::Status), "an edit is read");
}

/// A poll with nothing changed runs no backend read: every one of the poll's
/// reads is a hit, poll after poll. Falsified by keying nothing
/// (`idle_fingerprint` returning `None`): every read misses.
#[test]
fn an_idle_poll_runs_no_backend_read() {
    let fixture = fixture();
    std::fs::write(fixture.root().join("untracked.txt"), "u\n").unwrap();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();

    let poll = || -> Vec<Value> {
        POLL.iter()
            .map(|c| read(&cache, &backend, &repo, *c))
            .collect()
    };
    // The first status refreshes the index's stale stat data (as `git
    // status` does), which the poll after it reads again.
    poll();
    tick();
    let first = poll();
    let (hits, misses) = (cache.hits(), cache.misses());
    for n in 1..=3u64 {
        assert_eq!(poll(), first, "poll {n}");
        assert_eq!(
            (cache.hits(), cache.misses()),
            (hits + n * POLL.len() as u64, misses),
            "poll {n}: an unchanged repository is read from memory"
        );
    }
}

/// The status of a working tree changed by someone else is read again at the
/// next poll: an edit keeping the size, a new file in a new folder, a file in
/// a folder that was empty, a deletion, `git add`, a commit, a checkout, a
/// new exclude. Falsified by dropping the working-tree listing from the
/// status key (the edits are missed) and by dropping the git directory's
/// listing (the `git add` is missed).
#[test]
fn an_outside_change_to_the_working_tree_is_read_at_the_next_poll() {
    let fixture = fixture();
    std::fs::create_dir(fixture.root().join("empty")).unwrap();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    // Read twice: the second one stores the answer, so that each change below
    // is made over a stored one.
    let stored = |cache: &ReadCache| {
        let status = read(cache, &backend, &repo, OperationKind::Status);
        assert_eq!(read(cache, &backend, &repo, OperationKind::Status), status);
        status
    };
    let status = |cache: &ReadCache| paths(&stored(cache));
    assert!(status(&cache).is_empty());
    assert_eq!(cache.hits(), 0);
    assert!(status(&cache).is_empty(), "idle: hits");
    assert_eq!(cache.hits(), 2);

    let root = fixture.root();
    // Same size, new content.
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    tick();
    assert_eq!(status(&cache), ["a.txt"], "an edit keeping the size");

    std::fs::create_dir_all(root.join("new/deep")).unwrap();
    std::fs::write(root.join("new/deep/b.txt"), "b\n").unwrap();
    tick();
    assert_eq!(status(&cache), ["a.txt", "new/deep/b.txt"], "a new folder");

    std::fs::write(root.join("empty/c.txt"), "c\n").unwrap();
    tick();
    assert_eq!(
        status(&cache),
        ["a.txt", "empty/c.txt", "new/deep/b.txt"],
        "a file in a folder that was empty"
    );

    std::fs::remove_file(root.join("src/lib.rs")).unwrap();
    tick();
    assert_eq!(
        status(&cache),
        ["a.txt", "empty/c.txt", "new/deep/b.txt", "src/lib.rs"],
        "a deletion"
    );

    fixture.git(&["checkout", "--", "src/lib.rs"]);
    tick();
    assert_eq!(
        status(&cache),
        ["a.txt", "empty/c.txt", "new/deep/b.txt"],
        "a restored file"
    );

    // The index alone changes: no file of the working tree is touched.
    fixture.git(&["add", "a.txt"]);
    tick();
    let staged = stored(&cache);
    let a = staged["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "a.txt")
        .unwrap()
        .clone();
    assert_eq!(a["index"], "Modified", "git add: {a}");
    assert!(a["worktree"].is_null(), "git add: {a}");

    fixture.git(&["commit", "-m", "outside"]);
    tick();
    assert_eq!(
        status(&cache),
        ["empty/c.txt", "new/deep/b.txt"],
        "a commit made in a shell"
    );

    std::fs::write(root.join(".git/info/exclude"), "new/\n").unwrap();
    tick();
    assert_eq!(status(&cache), ["empty/c.txt"], "a new exclude");

    fixture.git(&["checkout", "-q", "-b", "side", "HEAD~1"]);
    tick();
    assert_eq!(
        status(&cache),
        ["empty/c.txt"],
        "a checkout (the tree differs, nothing is dirty)"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "one\n"
    );
    std::fs::write(root.join("a.txt"), "six\n").unwrap();
    tick();
    assert_eq!(
        status(&cache),
        ["a.txt", "empty/c.txt"],
        "an edit after the checkout"
    );
}

/// The stash list, the remotes, the conflicts and the operation state follow
/// what a shell did: `git stash`, dropping a stash that is not the newest
/// (git rewrites `refs/stash` too; the stash reflog is in the stamp for a tool
/// that does not), `git remote add`, a merge that stops on a conflict.
/// Falsified by dropping the git directory's listing from the stamp: the merge
/// is missed.
#[test]
fn an_outside_stash_remote_or_merge_is_read_at_the_next_poll() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    let root = fixture.root();
    let count = |cache: &ReadCache, command| {
        read(cache, &backend, &repo, command)
            .as_array()
            .map_or(0, Vec::len)
    };
    assert_eq!(count(&cache, OperationKind::Stashes), 0);
    assert_eq!(count(&cache, OperationKind::Remotes), 0);

    for text in ["x\n", "y\n"] {
        std::fs::write(root.join("a.txt"), text).unwrap();
        fixture.git(&["stash"]);
        tick();
    }
    assert_eq!(count(&cache, OperationKind::Stashes), 2, "two stashes");
    fixture.git(&["stash", "drop", "stash@{1}"]);
    tick();
    assert_eq!(
        count(&cache, OperationKind::Stashes),
        1,
        "the older one dropped"
    );

    fixture.git(&["remote", "add", "origin", "https://example.invalid/r.git"]);
    tick();
    assert_eq!(count(&cache, OperationKind::Remotes), 1, "a new remote");

    assert!(read(&cache, &backend, &repo, OperationKind::OperationState).is_null());
    fixture.git(&["stash", "drop"]);
    fixture.git(&["checkout", "-q", "-b", "other", "HEAD~1"]);
    std::fs::write(root.join("a.txt"), "theirs\n").unwrap();
    fixture.git(&["commit", "-q", "-am", "theirs"]);
    fixture.git(&["checkout", "-q", "-"]);
    std::fs::write(root.join("a.txt"), "ours\n").unwrap();
    fixture.git(&["commit", "-q", "-am", "ours"]);
    tick();
    assert_eq!(count(&cache, OperationKind::ConflictEntries), 0);
    assert!(read(&cache, &backend, &repo, OperationKind::OperationState).is_null());
    assert!(
        fixture.try_git(&["merge", "other"]).is_none(),
        "the merge stops"
    );
    tick();
    assert_eq!(
        count(&cache, OperationKind::ConflictEntries),
        1,
        "a conflict"
    );
    let state = read(&cache, &backend, &repo, OperationKind::OperationState);
    assert!(
        state.to_string().contains("Merge"),
        "a merge in progress: {state}"
    );
}

/// A mutation through the daemon drops the idle answers whatever the file
/// times say (`ReadCache::forget_idle`, called after every mutation).
#[test]
fn forget_idle_reads_again() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    for _ in 0..3 {
        read(&cache, &backend, &repo, OperationKind::Status);
    }
    assert_eq!((cache.hits(), cache.misses()), (1, 2));
    cache.forget_idle(&repo.id);
    read(&cache, &backend, &repo, OperationKind::Status);
    assert_eq!((cache.hits(), cache.misses()), (1, 3));
}

/// A status someone waits for is not kept behind a walk of the working tree
/// that only a later poll gains from: none before the first status and the
/// first one after a mutation, and only the one that finds the change after
/// an outside edit.
#[test]
fn a_status_someone_waits_for_does_not_walk_the_tree_first() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::ZERO);
    tick();
    let walks = || {
        let before = cache.tree_walks();
        read(&cache, &backend, &repo, OperationKind::Status);
        cache.tree_walks() - before
    };
    assert_eq!(walks(), 0, "the first status");
    assert_eq!(walks(), 1, "the next poll takes the stamp");
    assert_eq!(walks(), 1, "a poll checks it");
    assert_eq!(cache.hits(), 1);

    cache.forget_idle(&repo.id);
    assert_eq!(walks(), 0, "the status after a mutation");
    assert_eq!(walks(), 1);

    std::fs::write(fixture.root().join("a.txt"), "two\n").unwrap();
    tick();
    assert_eq!(walks(), 1, "the walk that finds an outside edit, no second");
    assert_eq!(walks(), 1);
    assert_eq!(cache.hits(), 1);
    walks();
    assert_eq!(cache.hits(), 2, "idle again");
}

/// A file changed within the racy window is not trusted: the stamp refuses
/// it and the read runs every time, as before.
#[test]
fn a_fresh_change_is_never_served_from_memory() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let backend = Git2Backend::new();
    let cache = ReadCache::with_racy_window(Duration::from_secs(3600));
    read(&cache, &backend, &repo, OperationKind::Status);
    read(&cache, &backend, &repo, OperationKind::Status);
    assert_eq!((cache.hits(), cache.misses()), (0, 2));
}
