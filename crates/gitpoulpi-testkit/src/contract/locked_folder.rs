//! A working-tree update that empties a folder the system will not let go of
//! (on Windows another program holds it: an IDE, a terminal's current
//! directory, the file manager) completes like system git does: the folder is
//! left in place, empty, and the operation reports it as a warning. libgit2's
//! own checkout fails the whole operation instead, so the git2 backend sends
//! these updates to the system git.

use super::rev;
use crate::{FixtureRepo, TestRepoBuilder};
use gitpoulpi_core::domain::{CheckoutTarget, FastForwardOutcome, Oid, ResetMode};
use gitpoulpi_core::warnings::{self, OpWarning};
use gitpoulpi_core::GitBackend;
use std::path::Path;

/// `main`: `legacy/a.txt` and `src/b.txt`. `next` (one commit ahead): no
/// `legacy/` at all, `src/b.txt` changed and `src/c.txt` added.
pub fn locked_folder_fixture() -> (FixtureRepo, Oid) {
    let repo = TestRepoBuilder::new()
        .with_initial()
        .commit_file("legacy/a.txt", "old\n", "add legacy")
        .commit_file("src/b.txt", "one\n", "add src")
        .branch("next")
        .commit_removal("legacy/a.txt", "drop legacy")
        .commit_file("src/b.txt", "two\n", "change src")
        .commit_file("src/c.txt", "new\n", "add c")
        .checkout("main")
        .build();
    let next = rev(&repo, "next");
    (repo, next)
}

/// Makes removing the folder `legacy` fail while the files in it can still
/// be deleted. Dropped, it lets go.
pub struct Held {
    #[cfg(unix)]
    root: std::path::PathBuf,
    #[cfg(windows)]
    _handle: std::fs::File,
}

impl Held {
    pub fn new(root: &Path) -> Held {
        Held::dir(&root.join("legacy"))
    }

    /// Holds the folder `dir` itself: its files can be deleted, the folder cannot
    /// be removed (nor renamed).
    #[cfg(unix)]
    pub fn dir(dir: &Path) -> Held {
        use std::os::unix::fs::PermissionsExt;
        // Taking a directory entry away needs write permission on its
        // parent: with the parent read-only, `rmdir <dir>` fails with
        // EACCES while the files in it can still be unlinked.
        let root = dir.parent().unwrap();
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o555)).unwrap();
        Held {
            root: root.to_path_buf(),
        }
    }

    #[cfg(windows)]
    pub fn dir(dir: &Path) -> Held {
        use std::os::windows::fs::OpenOptionsExt;
        // A directory handle that shares reads and writes but not deletion,
        // as a terminal whose current directory it is does.
        let handle = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1 | 2)
            .custom_flags(0x0200_0000) // FILE_FLAG_BACKUP_SEMANTICS
            .open(dir)
            .unwrap();
        Held { _handle: handle }
    }
}

#[cfg(unix)]
impl Drop for Held {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.root, std::fs::Permissions::from_mode(0o755));
    }
}

/// Everything the three operations must leave behind.
fn assert_updated_with_folder_left(repo: &FixtureRepo, backend: &dyn GitBackend, next: Oid) {
    assert_eq!(rev(repo, "HEAD"), next, "HEAD moved");
    let root = repo.root();
    assert!(!root.join("legacy/a.txt").exists(), "the file is gone");
    assert!(
        std::fs::read_dir(root.join("legacy"))
            .expect("the folder is left in place")
            .next()
            .is_none(),
        "left empty"
    );
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
    assert_eq!(read("src/b.txt").replace('\r', ""), "two\n");
    assert_eq!(read("src/c.txt").replace('\r', ""), "new\n");
    assert!(
        backend.status(&repo.repo_ref()).unwrap().files.is_empty(),
        "nothing left staged or modified"
    );
    assert_eq!(
        warnings::take(root),
        vec![OpWarning::FolderLeftInPlace {
            path: "legacy".into()
        }],
        "the folder is reported"
    );
}

pub fn check_fast_forward_leaves_a_folder_it_cannot_remove(backend: &dyn GitBackend) {
    let (repo, next) = locked_folder_fixture();
    let repo_ref = repo.repo_ref();
    let main = rev(&repo, "main");
    warnings::take(repo.root());
    let held = Held::new(repo.root());
    let outcome = backend.fast_forward(&repo_ref, "main", next);
    drop(held);
    assert_eq!(
        outcome.unwrap(),
        FastForwardOutcome::FastForwarded {
            from: main,
            to: next
        }
    );
    assert_eq!(repo.git(&["symbolic-ref", "--short", "HEAD"]), "main");
    assert_updated_with_folder_left(&repo, backend, next);
}

pub fn check_checkout_leaves_a_folder_it_cannot_remove(backend: &dyn GitBackend) {
    let (repo, next) = locked_folder_fixture();
    let repo_ref = repo.repo_ref();
    warnings::take(repo.root());
    let held = Held::new(repo.root());
    let done = backend.checkout(&repo_ref, &CheckoutTarget::Branch("next".into()));
    drop(held);
    done.unwrap();
    assert_eq!(repo.git(&["symbolic-ref", "--short", "HEAD"]), "next");
    assert_updated_with_folder_left(&repo, backend, next);
}

pub fn check_reset_hard_leaves_a_folder_it_cannot_remove(backend: &dyn GitBackend) {
    let (repo, next) = locked_folder_fixture();
    let repo_ref = repo.repo_ref();
    warnings::take(repo.root());
    let held = Held::new(repo.root());
    let done = backend.reset(&repo_ref, next, ResetMode::Hard);
    drop(held);
    done.unwrap();
    assert_updated_with_folder_left(&repo, backend, next);
}

/// A worktree whose folder a program holds (open in another tab, a terminal's
/// current folder): the removal is refused before anything is saved or deleted,
/// a hold that ends within a moment is waited out, and a folder git emptied but
/// could not delete is finished by removing the same path again.
pub fn check_worktree_remove_of_a_held_folder(backend: &dyn GitBackend) {
    use gitpoulpi_core::domain::{WorktreeAddOptions, WorktreeRemoveOptions, WorktreeStart};
    let (repo, _next) = locked_folder_fixture();
    let repo_ref = repo.repo_ref();
    // Each worktree in a folder of its own: holding one holds nothing else.
    let base = repo.root().parent().unwrap().to_path_buf();
    let add = |name: &str| {
        let path = base.join(name).join("wt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        backend
            .worktree_add(
                &repo_ref,
                &path,
                &WorktreeAddOptions {
                    start: WorktreeStart::Commit(rev(&repo, "main")),
                    new_branch: Some(format!("{name}-b")),
                },
            )
            .unwrap();
        path
    };
    let listed = |name: &str| {
        let wanted = format!("{name}/wt");
        backend.worktrees(&repo_ref).unwrap().iter().any(|w| {
            w.path
                .to_string_lossy()
                .replace('\\', "/")
                .ends_with(&wanted)
        })
    };

    // Held for good: refused, nothing saved, nothing deleted.
    let busy = add("busy");
    std::fs::write(busy.join("src/b.txt"), "edited\n").unwrap();
    let save = WorktreeRemoveOptions {
        stash: Some("save".into()),
        ..Default::default()
    };
    let held = Held::dir(&busy);
    let refused = backend.worktree_remove(&repo_ref, &busy, &save);
    drop(held);
    assert!(
        matches!(refused, Err(gitpoulpi_core::Error::WorktreeInUse { .. })),
        "{refused:?}"
    );
    assert!(listed("busy"), "still a worktree");
    assert_eq!(
        std::fs::read_to_string(busy.join("src/b.txt")).unwrap(),
        "edited\n",
        "the change stays where it was"
    );
    assert!(backend.stashes(&repo_ref).unwrap().is_empty(), "no stash");

    // Held for a moment (a refresh in another tab): waited out, removed.
    let held = Held::dir(&busy);
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(held);
    });
    let removed = backend.worktree_remove(&repo_ref, &busy, &save);
    release.join().unwrap();
    assert!(removed.unwrap().stashed);
    assert!(!busy.exists(), "the folder is gone");
    assert!(!listed("busy"));

    // A folder that is not a worktree, and was never left by a removal, is
    // refused and never deleted.
    let stranger = base.join("stranger");
    std::fs::create_dir_all(&stranger).unwrap();
    assert!(backend
        .worktree_remove(&repo_ref, &stranger, &Default::default())
        .is_err());
    assert!(stranger.exists());

    // Git unregisters the worktree but cannot empty the folder (Unix: a
    // read-only folder inside; on Windows only a hold that starts after the
    // check gets there): the error says so, and removing the same path again
    // once it is free deletes the rest.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let left = add("left");
        let inner = left.join("legacy");
        std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o555)).unwrap();
        let first = backend.worktree_remove(&repo_ref, &left, &Default::default());
        std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(
            matches!(first, Err(gitpoulpi_core::Error::WorktreeFolderLeft { .. })),
            "{first:?}"
        );
        assert!(left.exists(), "the folder is left");
        assert!(!listed("left"), "git let it go");
        let again = backend.worktree_remove(&repo_ref, &left, &Default::default());
        assert!(again.is_ok(), "{again:?}");
        assert!(!left.exists(), "the rest is deleted");
        // Done: the path is a stranger again.
        assert!(backend
            .worktree_remove(&repo_ref, &left, &Default::default())
            .is_err());
    }
}
