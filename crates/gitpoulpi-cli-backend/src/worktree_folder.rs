//! The folder side of removing a worktree: what `git worktree remove` cannot
//! promise on Windows.
//!
//! Windows refuses to delete a folder that a program holds (its current folder,
//! or a handle opened without delete sharing). `git worktree remove` deletes the
//! files, fails on the folder ("failed to delete '<dir>': Permission denied") and
//! unregisters the worktree anyway, so a plain retry is refused ("not a worktree")
//! while the folder stays. Seen with the worktree open in another desktop tab: the
//! tab's own refresh had the folder for a moment, and a moment later nothing held it.
//!
//! So, around git's removal:
//! - [`ensure_not_in_use`] first: a rename of the folder (and back) fails where the
//!   delete would, so a folder a program keeps is refused before anything is saved or
//!   deleted ([`Error::WorktreeInUse`]). A short hold is waited out.
//! - [`finish`] after git unregistered it: what is left is deleted again, waiting out
//!   a short hold; still there, the path is recorded and [`Error::WorktreeFolderLeft`]
//!   says so.
//! - [`retry_leftover`]: removing a recorded path again deletes what is left. Only a
//!   recorded path: a folder that is merely not a worktree is never deleted.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_core::{Error, Result};

/// Pauses between the attempts on a held folder (about 2 s in all): long enough for
/// a refresh's `git status` or a scanner to let go, short enough for a dialog.
const HELD_WAITS_MS: [u64; 6] = [50, 100, 200, 400, 600, 650];

/// Runs `op` until it succeeds or the waits are spent; the last error otherwise.
fn retry_held<T>(mut op: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut last = op();
    for ms in HELD_WAITS_MS {
        if last.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(ms));
        last = op();
    }
    last
}

fn shown(path: &Path) -> String {
    gitpoulpi_core::paths::native_separators(path)
}

/// Refuses a worktree folder that cannot be deleted right now, before anything moves.
/// A missing folder passes (git handles a registered worktree whose folder is gone).
pub(crate) fn ensure_not_in_use(path: &Path) -> Result<()> {
    if !path.is_dir() {
        return Ok(());
    }
    let Some(name) = path.file_name() else {
        return Ok(());
    };
    let mut probe_name = name.to_os_string();
    probe_name.push(format!(".gitpoulpi-removing-{}", std::process::id()));
    let probe = path.with_file_name(probe_name);
    match retry_held(|| std::fs::rename(path, &probe)) {
        Ok(()) => retry_held(|| std::fs::rename(&probe, path)).map_err(|e| {
            Error::Backend(format!(
                "could not move the worktree folder back from {} to {}: {e}",
                shown(&probe),
                shown(path)
            ))
        }),
        Err(_) => Err(Error::WorktreeInUse { path: shown(path) }),
    }
}

/// After `git worktree remove` failed: when git unregistered the worktree and left its
/// folder, deletes the rest of it. `Ok(true)`: the removal is complete after all;
/// `Ok(false)`: git did not unregister it (its own error stands).
pub(crate) fn finish(repo: &RepoRef, path: &Path, still_listed: bool) -> Result<bool> {
    if still_listed {
        return Ok(false);
    }
    if !path.exists() {
        return Ok(true);
    }
    delete_or_record(repo, path).map(|()| true)
}

/// `worktree_remove` of a path that is not a listed worktree: deletes what a failed
/// removal recorded as left. `None` when the path was never recorded.
pub(crate) fn retry_leftover(repo: &RepoRef, path: &Path) -> Option<Result<()>> {
    let file = record_file(repo);
    let recorded = read_record(&file);
    let key = key_of(path);
    if !recorded.contains(&key) {
        return None;
    }
    if !path.exists() {
        forget(&file, &key);
        return Some(Ok(()));
    }
    Some(delete_or_record(repo, path))
}

fn delete_or_record(repo: &RepoRef, path: &Path) -> Result<()> {
    let file = record_file(repo);
    let key = key_of(path);
    match retry_held(|| match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }) {
        Ok(()) => {
            forget(&file, &key);
            Ok(())
        }
        Err(e) => {
            remember(&file, &key);
            Err(Error::WorktreeFolderLeft {
                path: shown(path),
                reason: e.to_string(),
            })
        }
    }
}

/// `<common git dir>/gitpoulpi/worktree-leftovers`: one folder per line. In the git
/// directory every worktree of the repository shares, so the main worktree's tab,
/// the CLI and another worktree all find it.
fn record_file(repo: &RepoRef) -> PathBuf {
    let git_dir = gitpoulpi_core::paths::git_dir(&repo.root).unwrap_or_else(|| repo.root.clone());
    gitpoulpi_core::paths::common_dir(&git_dir)
        .join("gitpoulpi")
        .join("worktree-leftovers")
}

/// How a folder is recorded: canonical while it exists (git lists `D:/x`, a caller may
/// pass `D:\x` or an 8.3 name), the parent's canonical form plus the name once it is gone.
fn key_of(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).ok().or_else(|| {
        let parent = std::fs::canonicalize(path.parent()?).ok()?;
        Some(parent.join(path.file_name()?))
    });
    canonical
        .unwrap_or_else(|| path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn read_record(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

fn write_record(file: &Path, lines: &[String]) {
    if lines.is_empty() {
        let _ = std::fs::remove_file(file);
        return;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, lines.join("\n") + "\n");
}

fn remember(file: &Path, key: &str) {
    let mut lines = read_record(file);
    if !lines.iter().any(|l| l == key) {
        lines.push(key.to_string());
        write_record(file, &lines);
    }
}

fn forget(file: &Path, key: &str) {
    let lines = read_record(file);
    if lines.iter().any(|l| l == key) {
        let kept: Vec<String> = lines.into_iter().filter(|l| l != key).collect();
        write_record(file, &kept);
    }
}
