//! Keeping the index's stat cache current from `status`, as `git status`
//! does.
//!
//! When a tracked file's stat data (times, inode, size) differs from what
//! the index recorded, libgit2 reads and hashes the whole file to learn
//! whether it changed. A copied checkout (`cp -a`, a restored backup) or a
//! `touch` makes that true of every file, and a plain libgit2 status never
//! records what it learned: each 2 s poll then re-read the whole working
//! tree for as long as the window stayed open.
//!
//! libgit2's own `update_index` writes the index after hashing, but takes
//! `index.lock` only to write: a `git add` by another process between its
//! read and its write would be lost. (Since 2.0 every status and diff also
//! refreshes the index unless told not to, giving up when the index changed
//! meanwhile: our reads all opt out, so nothing but this module writes.) So the refresh here takes the lock
//! first, like git: with `index.lock` held, the index is copied into the
//! lock file (its time kept, so the racy-entry rule judges as it would on
//! the real file), libgit2 runs the status with `update_index` against that
//! copy (writing it through `index.lock.lock`), and the copy replaces the
//! index only when libgit2 rewrote it. A held lock or an unwritable git
//! directory skips the refresh: the status already computed is the answer.
//!
//! The refresh is attempted only when the plain status hashed more files
//! (libgit2's perf counter) than the same-size edits it reported, so an idle
//! poll of a fresh index never takes the lock or writes a byte. A file that
//! changed is reported modified and never refreshed.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use git2::Binding as _;

/// libgit2's `git_diff_perfdata` (`git2/sys/diff.h`), not wrapped by the
/// `git2` crate.
#[repr(C)]
struct DiffPerfdata {
    version: std::os::raw::c_uint,
    stat_calls: usize,
    oid_calculations: usize,
}

const GIT_DIFF_PERFDATA_VERSION: std::os::raw::c_uint = 1;

extern "C" {
    fn git_status_get_perfdata(
        out: *mut DiffPerfdata,
        status: *const std::ffi::c_void,
    ) -> std::os::raw::c_int;
}

/// How many working-tree files this status hashed (`None` if libgit2 would
/// not say).
fn files_hashed(statuses: &git2::Statuses<'_>) -> Option<usize> {
    let mut perf = DiffPerfdata {
        version: GIT_DIFF_PERFDATA_VERSION,
        stat_calls: 0,
        oid_calculations: 0,
    };
    // SAFETY: `statuses.raw()` is a live `git_status` owned by
    // `statuses` for the duration of the call, and `perf` is a properly
    // initialised `git_diff_perfdata` of the version libgit2 checks.
    let rc =
        unsafe { git_status_get_perfdata(&mut perf, statuses.raw() as *const std::ffi::c_void) };
    (rc == 0).then_some(perf.oid_calculations)
}

/// True when the status hashed files it then found unchanged: their stat
/// data is stale, and refreshing it spares every later status the reads.
/// A changed file of the same size as the index recorded (or of a size the
/// index smudged to 0) is hashed by every status whatever we do, since that
/// is how it is found modified, so only hashes beyond those count. A size
/// change is seen without reading the file.
pub(super) fn has_stale_entries(statuses: &git2::Statuses<'_>) -> bool {
    let Some(hashed) = files_hashed(statuses) else {
        return false;
    };
    let edits_hashed = statuses
        .iter()
        .filter(|e| e.status().contains(git2::Status::WT_MODIFIED))
        .filter(|e| {
            e.index_to_workdir().is_some_and(|d| {
                let recorded = d.old_file().size();
                recorded == 0 || recorded == d.new_file().size()
            })
        })
        .count();
    hashed > edits_hashed
}

/// Removes the lock file on drop unless disarmed (it became the index).
struct HeldLock {
    path: PathBuf,
    armed: bool,
}

impl Drop for HeldLock {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn lock_path_of(index: &Path) -> PathBuf {
    let mut name = index.as_os_str().to_owned();
    name.push(".lock");
    PathBuf::from(name)
}

/// Runs `status` against a lock-protected copy of the index with libgit2's
/// `update_index`, installing the refreshed index when libgit2 rewrote it.
/// `collect` turns the status list into the caller's answer. `None` when the
/// refresh could not run (the index is locked by someone else, the git
/// directory is read-only, any I/O error): the caller keeps the answer it
/// already has, and nothing is left behind.
pub(super) fn refresh<T>(
    repo: &gitpoulpi_core::domain::RepoRef,
    index_path: &Path,
    opts: &mut git2::StatusOptions,
    collect: impl FnOnce(&git2::Statuses<'_>) -> T,
) -> Option<T> {
    let lock_path = lock_path_of(index_path);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)
        .ok()?;
    let mut lock = HeldLock {
        path: lock_path,
        armed: true,
    };
    // Read under the lock: no git writes the index until it is released.
    let bytes = std::fs::read(index_path).ok()?;
    let modified = std::fs::metadata(index_path).ok()?.modified().ok()?;
    file.write_all(&bytes).ok()?;
    file.set_modified(modified).ok()?;
    drop(file);

    let answer = {
        let git_repo = crate::repo::open(repo).ok()?;
        let mut index = git2::Index::open(&lock.path).ok()?;
        git_repo.set_index(&mut index).ok()?;
        let statuses = git_repo.statuses(Some(opts.update_index(true))).ok()?;
        collect(&statuses)
    };
    // libgit2 writes only when it refreshed an entry.
    if std::fs::read(&lock.path).ok()? != bytes {
        std::fs::rename(&lock.path, index_path).ok()?;
        lock.armed = false;
    }
    Some(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_testkit::contract::restamp_tracked_files;
    use gitpoulpi_testkit::TestRepoBuilder;

    fn hashed_by_a_plain_status(root: &Path) -> usize {
        let repo = git2::Repository::open(root).unwrap();
        let statuses = repo.statuses(None).unwrap();
        files_hashed(&statuses).unwrap()
    }

    /// The point of the refresh: after one status of a restamped
    /// repository, the next status reads no file at all.
    #[test]
    fn after_one_status_the_next_hashes_nothing() {
        let repo = TestRepoBuilder::new()
            .commit_file("a.txt", "alpha\n", "a")
            .commit_file("b.txt", "bravo\n", "b")
            .commit_file("c.txt", "charlie\n", "c")
            .build();
        restamp_tracked_files(repo.root(), |args: &[&str]| repo.git(args));
        assert_eq!(hashed_by_a_plain_status(repo.root()), 3, "precondition");

        crate::reads::status(&repo.repo_ref()).unwrap();
        assert_eq!(hashed_by_a_plain_status(repo.root()), 0);
        assert!(
            !lock_path_of(&repo.root().join(".git/index")).exists(),
            "the lock is released"
        );
    }

    /// A same-size edit is hashed by every status (that is how it is found
    /// modified) and is no reason to take the lock.
    #[test]
    fn a_modified_file_alone_is_not_stale() {
        let repo = TestRepoBuilder::new()
            .commit_file("a.txt", "alpha\n", "a")
            .build();
        std::fs::write(repo.root().join("a.txt"), "ALPHA\n").unwrap();
        restamp_tracked_files(repo.root(), |args: &[&str]| repo.git(args));
        let git_repo = git2::Repository::open(repo.root()).unwrap();
        let statuses = git_repo.statuses(None).unwrap();
        assert_eq!(files_hashed(&statuses), Some(1));
        assert!(!has_stale_entries(&statuses));
    }

    /// Only [`refresh`] writes the index: libgit2 2.0 does it from any diff
    /// unless told not to, and a write looks like a change to the watchers.
    #[test]
    fn a_diff_never_writes_the_index() {
        use gitpoulpi_core::domain::{DiffTarget, Oid};
        let repo = TestRepoBuilder::new()
            .commit_file("a.txt", "alpha\n", "a")
            .commit_file("b.txt", "bravo\n", "b")
            .build();
        std::fs::write(repo.root().join("a.txt"), "ALPHA\n").unwrap();
        restamp_tracked_files(repo.root(), |args: &[&str]| repo.git(args));
        let head = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
        let index = repo.root().join(".git/index");
        let before = std::fs::read(&index).unwrap();
        for target in [
            DiffTarget::WorkingTreeVsIndex,
            DiffTarget::IndexVsHead,
            DiffTarget::CommitVsWorkingTree(head),
        ] {
            crate::reads::diff(&repo.repo_ref(), target.clone()).unwrap();
            crate::reads::diff_files(&repo.repo_ref(), target.clone()).unwrap();
            assert!(std::fs::read(&index).unwrap() == before, "{target:?}");
        }
    }

    /// Edits that change a file's size are found without a read, so they
    /// do not hide a stale entry from the count.
    #[test]
    fn size_changing_edits_do_not_hide_a_stale_entry() {
        let repo = TestRepoBuilder::new()
            .commit_file("a.txt", "alpha\n", "a")
            .commit_file("b.txt", "bravo\n", "b")
            .commit_file("c.txt", "charlie\n", "c")
            .commit_file("d.txt", "delta\n", "d")
            .build();
        restamp_tracked_files(repo.root(), |args: &[&str]| repo.git(args));
        for name in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(repo.root().join(name), "a longer content\n").unwrap();
        }
        let git_repo = git2::Repository::open(repo.root()).unwrap();
        let statuses = git_repo.statuses(None).unwrap();
        assert_eq!(files_hashed(&statuses), Some(1), "only d.txt is read");
        assert!(has_stale_entries(&statuses));
    }
}
