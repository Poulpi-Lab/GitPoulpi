//! `status` keeps the index's stat cache current, the way `git status` does:
//! after a copy (`cp -a`, a backup restore, a checkout tool) or a `touch`,
//! every tracked file's stat data differs from the index, so each status
//! re-reads every file to compare its content. Refreshing the stat data of
//! the entries found unchanged makes the next status a stat walk again.
//!
//! The refresh only ever changes stat data: the index's entries (mode, blob,
//! stage, path) stay exactly what they were, a genuinely changed file stays
//! changed, and a held `index.lock` or an unwritable `.git` leaves the index
//! alone without failing the status.

use std::path::Path;
use std::time::{Duration, SystemTime};

use gitpoulpi_core::domain::{FileStatus, RepoRef, StatusEntry};
use gitpoulpi_core::GitBackend;

use crate::TestRepoBuilder;

/// Gives every tracked file a modification time the index does not hold (a
/// fixed past date, so no entry is racily clean), without touching content.
pub fn restamp_tracked_files(root: &Path, git: impl Fn(&[&str]) -> String) {
    let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
    for path in git(&["ls-files", "-z"])
        .split('\0')
        .filter(|p| !p.is_empty())
    {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(root.join(path))
            .unwrap_or_else(|e| panic!("open {path}: {e}"));
        file.set_modified(when).unwrap();
    }
}

/// The paths whose index stat data no longer matches the file (what the
/// next status has to read again): `git diff-files` compares stat data only.
pub fn stat_dirty(git: impl Fn(&[&str]) -> String) -> Vec<String> {
    let mut out: Vec<String> = git(&["diff-files", "--name-only", "-z"])
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    // An unmerged path is listed once per stage.
    out.sort();
    out.dedup();
    out
}

fn sorted(mut files: Vec<StatusEntry>) -> Vec<(String, Option<FileStatus>, Option<FileStatus>)> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
        .into_iter()
        .map(|e| (e.path.to_string_lossy().into_owned(), e.index, e.worktree))
        .collect()
}

fn status_of(
    backend: &dyn GitBackend,
    repo: &RepoRef,
) -> Vec<(String, Option<FileStatus>, Option<FileStatus>)> {
    sorted(backend.status(repo).unwrap().files)
}

/// A clean repository, a staged change and a same-size unstaged edit,
/// every file restamped: one status leaves only the edited file stat-dirty,
/// the index's entries untouched, and the next status says the same.
pub fn check_status_refreshes_a_stale_stat_cache(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::new()
        .commit_file("a.txt", "alpha\n", "a")
        .commit_file("b.txt", "bravo\n", "b")
        .commit_file("dir/c.txt", "charlie\n", "c")
        .commit_file("d.txt", "delta\n", "d")
        .build();
    let r = repo.repo_ref();
    let git = |args: &[&str]| repo.git(args);
    // Staged: b's new content is in the index and the working tree.
    std::fs::write(repo.root().join("b.txt"), "bravo two\n").unwrap();
    repo.git(&["add", "b.txt"]);
    // Unstaged, same size: only the content tells it apart.
    std::fs::write(repo.root().join("d.txt"), "DELTA\n").unwrap();
    std::fs::write(repo.root().join("new.txt"), "untracked\n").unwrap();
    restamp_tracked_files(repo.root(), git);

    let entries = repo.git(&["ls-files", "--stage"]);
    assert_eq!(
        stat_dirty(git),
        ["a.txt", "b.txt", "d.txt", "dir/c.txt"],
        "precondition: every tracked file is stat-dirty"
    );

    let first = status_of(backend, &r);
    let want = vec![
        ("b.txt".into(), Some(FileStatus::Modified), None),
        ("d.txt".into(), None, Some(FileStatus::Modified)),
        ("new.txt".into(), None, Some(FileStatus::Untracked)),
    ];
    assert_eq!(first, want);
    assert_eq!(
        stat_dirty(git),
        ["d.txt"],
        "the unchanged files' stat data is refreshed, the edited file's is not"
    );
    assert_eq!(
        repo.git(&["ls-files", "--stage"]),
        entries,
        "only stat data changed"
    );
    assert_eq!(status_of(backend, &r), want, "the second status agrees");
    assert_eq!(stat_dirty(git), ["d.txt"]);
}

fn index_bytes(root: &Path) -> Vec<u8> {
    std::fs::read(root.join(".git/index")).unwrap()
}

/// Another process holds `index.lock`: the status answers as usual, the
/// index and the lock are left exactly as they were.
pub fn check_status_with_a_locked_index_leaves_it_alone(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::new()
        .commit_file("a.txt", "alpha\n", "a")
        .commit_file("b.txt", "bravo\n", "b")
        .build();
    let r = repo.repo_ref();
    let git = |args: &[&str]| repo.git(args);
    std::fs::write(repo.root().join("b.txt"), "BRAVO\n").unwrap();
    restamp_tracked_files(repo.root(), git);
    let before = index_bytes(repo.root());
    let lock = repo.root().join(".git/index.lock");
    std::fs::write(&lock, b"held by someone else").unwrap();

    let want = vec![("b.txt".into(), None, Some(FileStatus::Modified))];
    assert_eq!(status_of(backend, &r), want);
    assert_eq!(status_of(backend, &r), want);
    assert_eq!(index_bytes(repo.root()), before, "the index is not written");
    assert_eq!(
        std::fs::read(&lock).unwrap(),
        b"held by someone else",
        "the other process's lock is kept"
    );
    std::fs::remove_file(&lock).unwrap();
    // Once the lock is gone the next status refreshes.
    assert_eq!(status_of(backend, &r), want);
    assert_eq!(stat_dirty(git), ["b.txt"]);
}

/// A `.git` the user cannot write (a read-only checkout, another user's
/// repository): the status still answers and nothing is left behind.
#[cfg(unix)]
pub fn check_status_of_a_read_only_repository_still_answers(backend: &dyn GitBackend) {
    use std::os::unix::fs::PermissionsExt;

    let repo = TestRepoBuilder::new()
        .commit_file("a.txt", "alpha\n", "a")
        .commit_file("b.txt", "bravo\n", "b")
        .build();
    let r = repo.repo_ref();
    std::fs::write(repo.root().join("b.txt"), "BRAVO\n").unwrap();
    restamp_tracked_files(repo.root(), |args: &[&str]| repo.git(args));
    let before = index_bytes(repo.root());
    let git_dir = repo.root().join(".git");
    let mode = std::fs::metadata(&git_dir).unwrap().permissions().mode();
    std::fs::set_permissions(&git_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Root ignores the mode: then there is nothing to check here.
    let writable = std::fs::write(git_dir.join("probe"), b"").is_ok();

    let got = backend.status(&r).map(|w| sorted(w.files));
    let after = index_bytes(repo.root());
    let leftovers: Vec<String> = std::fs::read_dir(&git_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".lock"))
        .collect();
    std::fs::set_permissions(&git_dir, std::fs::Permissions::from_mode(mode)).unwrap();

    assert_eq!(
        got.unwrap(),
        vec![("b.txt".into(), None, Some(FileStatus::Modified))]
    );
    assert!(leftovers.is_empty(), "no lock left behind: {leftovers:?}");
    if !writable {
        assert_eq!(after, before, "the index is not written");
    }
}

/// Without unix permissions there is no read-only `.git` to build here.
#[cfg(not(unix))]
pub fn check_status_of_a_read_only_repository_still_answers(_backend: &dyn GitBackend) {}

/// A merge and a rebase stopped on a conflict: the status still reports the
/// conflict, the unmerged stages and the operation's state survive the
/// refresh, and the other files' stat data is refreshed.
pub fn check_status_refresh_keeps_conflicts_and_operations(backend: &dyn GitBackend) {
    for (op, state_file) in [("merge", "MERGE_HEAD"), ("rebase", "rebase-merge")] {
        let repo = TestRepoBuilder::new()
            .commit_file("a.txt", "alpha\n", "a")
            .commit_file("notes.txt", "one\ntwo\nthree\n", "base")
            .branch("feature")
            .commit_file("notes.txt", "one\ntwo (theirs)\nthree\n", "theirs")
            .checkout("main")
            .commit_file("notes.txt", "one\ntwo (ours)\nthree\n", "ours")
            .commit_file("b.txt", "bravo\n", "b")
            .build();
        let git = |args: &[&str]| repo.git(args);
        if op == "merge" {
            repo.try_git(&["merge", "feature"]);
        } else {
            repo.git(&["checkout", "-q", "feature"]);
            repo.try_git(&["rebase", "main"]);
        }
        assert!(
            repo.root().join(".git").join(state_file).exists(),
            "{op}: precondition, the operation stopped"
        );
        restamp_tracked_files(repo.root(), git);
        let unmerged = repo.git(&["ls-files", "--stage"]);
        assert!(
            stat_dirty(git).len() > 1,
            "{op}: precondition, files besides the conflict are stat-dirty"
        );

        let got = status_of(backend, &repo.repo_ref());
        assert!(
            got.iter().any(|(p, i, w)| p == "notes.txt"
                && *i == Some(FileStatus::Conflicted)
                && *w == Some(FileStatus::Conflicted)),
            "{op}: the conflict is reported: {got:?}"
        );
        assert_eq!(
            repo.git(&["ls-files", "--stage"]),
            unmerged,
            "{op}: the unmerged stages are kept"
        );
        assert!(
            repo.root().join(".git").join(state_file).exists(),
            "{op}: the operation is still in progress"
        );
        assert_eq!(
            stat_dirty(git),
            ["notes.txt"],
            "{op}: only the conflicted path is left (an unmerged entry has no stat data)"
        );
        assert_eq!(status_of(backend, &repo.repo_ref()), got, "{op}");
    }
}
