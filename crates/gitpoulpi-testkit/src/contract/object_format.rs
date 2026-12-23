//! Repositories whose object ids cannot be read (SHA-256) are refused whole, in the same words by both
//! backends, and left exactly as they were; the repositories GitPoulpi creates stay SHA-1 whatever git's
//! own default is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{CommitOptions, InitOptions, LogOptions, RepoRef, StageTarget};
use gitpoulpi_core::object_format::{COMPAT, SHA256};
use gitpoulpi_core::{Error, GitBackend, Result};

use crate::TestRepoBuilder;

/// Every file under `root` with its bytes: what "nothing changed" is compared on.
fn all_files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.insert(path, bytes);
            }
        }
    }
    out
}

#[track_caller]
fn assert_refused<T>(what: &str, expected: &str, result: Result<T>) {
    match result {
        Err(Error::UnsupportedObjectFormat { format }) => assert_eq!(format, expected, "{what}"),
        Err(other) => panic!("{what}: another error: {other:?}"),
        Ok(_) => panic!("{what}: answered as if the repository could be read"),
    }
}

/// Discovery, the Log, the lists that used to come back empty, and a commit.
#[track_caller]
fn assert_refused_whole(backend: &dyn GitBackend, root: &Path, format: &str) {
    let r = RepoRef::from_root(root);
    assert_refused("discover", format, backend.discover(root));
    assert_refused("log", format, backend.log(&r, &LogOptions::default()));
    assert_refused(
        "count",
        format,
        backend.count_commits(&r, &LogOptions::default()),
    );
    assert_refused("refs", format, backend.refs(&r));
    assert_refused("status", format, backend.status(&r));
    assert_refused("reflog", format, backend.reflog(&r, "HEAD", 0, 10));
    assert_refused(
        "stage",
        format,
        backend.stage(&r, &StageTarget::File("staged.txt".into())),
    );
    assert_refused(
        "commit",
        format,
        backend.commit(&r, "not made", &CommitOptions::default()),
    );
    assert_refused(
        "init over it",
        format,
        backend.init(root, &InitOptions::default()),
    );
}

/// A SHA-256 repository is refused from its root, from a folder inside it and from a linked worktree (the
/// format is in the common git directory, not in the worktree's own).
pub fn check_a_sha256_repository_is_refused_and_untouched(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::sha256()
        .commit_file("dir/a.txt", "one\n", "one")
        .commit_file("dir/a.txt", "two\n", "two")
        .write_worktree("staged.txt", b"staged\n")
        .stage("staged.txt")
        .build();
    // Kept outside the repository, so it is never one of its untracked files.
    let beside = tempfile::tempdir().unwrap();
    let linked = beside.path().join("linked");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "side",
        &linked.to_string_lossy(),
    ]);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]).trim().len(), 64);
    let before = (all_files(repo.root()), all_files(&linked));

    assert_refused_whole(backend, repo.root(), SHA256);
    assert_refused(
        "discover from inside",
        SHA256,
        backend.discover(&repo.root().join("dir")),
    );
    assert_refused_whole(backend, &linked, SHA256);

    assert_eq!(
        (all_files(repo.root()), all_files(&linked)),
        before,
        "a refusal changes nothing"
    );
}

/// A bare SHA-256 repository has no `.git` to look into: its own folder is the git directory.
pub fn check_a_bare_sha256_repository_is_refused(backend: &dyn GitBackend) {
    let source = TestRepoBuilder::sha256().with_initial().build();
    let beside = tempfile::tempdir().unwrap();
    let bare = beside.path().join("bare.git");
    source.git(&["clone", "-q", "--bare", ".", &bare.to_string_lossy()]);
    let r = RepoRef::from_root(&bare);
    assert_refused("discover", SHA256, backend.discover(&bare));
    assert_refused("log", SHA256, backend.log(&r, &LogOptions::default()));
    assert_refused("refs", SHA256, backend.refs(&r));
}

/// SHA-1 ids beside SHA-256 names of the same objects: git calls it incomplete, libgit2 does not open it.
pub fn check_a_repository_with_compat_object_names_is_refused(backend: &dyn GitBackend) {
    let repo = TestRepoBuilder::new()
        .with_initial()
        .write_worktree("staged.txt", b"staged\n")
        .stage("staged.txt")
        .build();
    let config = repo.root().join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("[core]\n\trepositoryformatversion = 1\n");
    text.push_str("[extensions]\n\tcompatObjectFormat = sha256\n");
    std::fs::write(&config, text).unwrap();
    let before = all_files(repo.root());
    assert_refused_whole(backend, repo.root(), COMPAT);
    assert_eq!(all_files(repo.root()), before, "a refusal changes nothing");
}

/// A created repository is SHA-1, plain or bare, also inside a SHA-256 one. Run a second time where git's
/// default is SHA-256 (`tests/init_object_format.rs` of the git2 backend).
pub fn check_init_creates_a_sha1_repository(backend: &dyn GitBackend) {
    let parent = tempfile::tempdir().unwrap();
    let around = TestRepoBuilder::sha256().build();
    for (path, bare) in [
        (parent.path().join("plain"), false),
        (parent.path().join("bare.git"), true),
        (around.root().join("vendor/thing"), false),
    ] {
        let opts = InitOptions {
            bare,
            ..InitOptions::default()
        };
        let made = backend.init(&path, &opts);
        let git_dir = if bare { path } else { path.join(".git") };
        let config = std::fs::read_to_string(git_dir.join("config")).unwrap();
        assert_eq!(
            gitpoulpi_core::object_format::unsupported_in(&config),
            None,
            "{config}"
        );
        // Not asserted for the bare one: system git makes it, then does not
        // find it again (`rev-parse --show-toplevel` fails in a bare repository).
        if !bare {
            assert!(backend.refs(&made.unwrap()).unwrap().is_empty());
        }
    }
}
