//! Path cleanup shared by every crate that canonicalises a filesystem
//! path and then has to show or store the result.
//!
//! `std::path::Path::canonicalize` on Windows answers with the
//! ["verbatim" prefix][verbatim] (`\\?\C:\x`, or `\\?\UNC\server\share`
//! for a network path). Left in, it leaks into title bars, path fields
//! and session files -- correct as a path, useless as text or as a
//! `current_dir` for another tool. This helper is the single place that
//! strips it.
//!
//! [verbatim]: https://learn.microsoft.com/en-us/dotnet/standard/io/file-path-formats#uncprefixed

use std::path::{Path, PathBuf};

/// Drops Windows' verbatim path prefix from an already-canonicalised
/// path. A no-op on every other platform, and a no-op for a path that
/// never had the prefix - safe to call on anything.
///
/// Both prefixes start with **two** backslashes: `canonicalize` answers
/// `\\?\C:\x`, not `\?\C:\x`. A UNC path becomes `\\server\share`, not
/// `\server\share` - the two backslashes UNC paths need are exactly
/// what `\\?\UNC\` already supplied.
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    const VERBATIM_UNC: &str = r"\\?\UNC\";
    const VERBATIM: &str = r"\\?\";
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(VERBATIM_UNC) {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(VERBATIM) {
        Some(rest) => PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

/// `path.canonicalize()`, with the verbatim prefix stripped from a
/// successful result. Falls back to `path` unchanged when the filesystem
/// can't answer (deleted, unreadable, or never existed) - a stale
/// reference still has to be nameable.
pub fn canonicalize_display(path: &Path) -> PathBuf {
    match path.canonicalize() {
        Ok(canonical) => strip_verbatim_prefix(&canonical),
        Err(_) => path.to_path_buf(),
    }
}

/// `path` as given when absolute, else joined onto `base`.
fn resolve_against(base: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

/// The per-worktree git directory of the checkout at `root`: `.git` when
/// it is a directory, else the target of a `gitdir: <path>` file (linked
/// worktree or submodule; a relative target is relative to `root`). `None`
/// when `.git` is missing or is not a gitdir file; a bare repository (no
/// `.git`) is left to the caller, which knows what marks one.
pub fn git_dir(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let text = std::fs::read_to_string(&dot_git).ok()?;
    let target = text.trim().lines().next()?.strip_prefix("gitdir:")?.trim();
    Some(resolve_against(root, target))
}

/// The directory shared by every worktree of the repository: a linked
/// worktree's git directory names it in a `commondir` file (absolute, or
/// relative to `git_dir`); without the file `git_dir` already is it.
pub fn common_dir(git_dir: &Path) -> PathBuf {
    match std::fs::read_to_string(git_dir.join("commondir")) {
        Ok(text) => resolve_against(git_dir, text.trim()),
        Err(_) => git_dir.to_path_buf(),
    }
}

/// Whether the repository at `root` has its parents rewritten behind a walk's back: a shallow
/// boundary (`shallow`) or grafts (`info/grafts`). A walk that does not go through the tool that
/// applies them must leave such a repository alone (the provisional Log page does). A bare
/// repository (`root` is the git directory) is read too.
pub fn parents_rewritten(root: &Path) -> bool {
    let dir = git_dir(root).unwrap_or_else(|| root.to_path_buf());
    let common = common_dir(&dir);
    dir.join("shallow").exists()
        || common.join("shallow").exists()
        || common.join("info").join("grafts").exists()
}

/// Whether the repository at `root` stores its refs in the reftable format
/// (`extensions.refStorage = reftable`): no loose ref files, no `logs/`
/// directory, so everything that would read those files itself goes through
/// the system `git` instead. (libgit2 opens such a repository since 2.0.)
pub fn uses_reftable(root: &Path) -> bool {
    let Some(dir) = git_dir(root) else {
        return false;
    };
    let config = std::fs::read_to_string(common_dir(&dir).join("config")).unwrap_or_default();
    config.lines().any(|l| {
        let l: String = l.chars().filter(|c| !c.is_whitespace()).collect();
        l.eq_ignore_ascii_case("refstorage=reftable")
    })
}

/// `path` spelled with the separators of this platform (see [`native_separators_with`]).
pub fn native_separators(path: &Path) -> String {
    native_separators_with(&path.to_string_lossy(), std::path::MAIN_SEPARATOR)
}

/// `path` with every `/` turned into `sep` when `sep` is `\`: Windows accepts both, so a path
/// built from git's forward slashes (a repository-relative path, the system backend's
/// `--show-toplevel` root) is spelled the Windows way before it is shown or copied. With `/`
/// nothing changes: a backslash in a Unix path is part of a file name.
pub fn native_separators_with(path: &str, sep: char) -> String {
    if sep == '\\' {
        path.replace('/', "\\")
    } else {
        path.to_string()
    }
}

/// The full path of the repository-relative `rel` (git's `/` separators) under `root`, as text
/// for the clipboard or the screen: one kind of separator, this platform's. `Path::join` alone
/// gave `D:\src\repo\src/a.txt` on Windows. An empty `rel` is `root` itself.
pub fn full_path(root: &Path, rel: &Path) -> String {
    full_path_with(
        &root.to_string_lossy(),
        &rel.to_string_lossy(),
        std::path::MAIN_SEPARATOR,
    )
}

/// [`full_path`] with the separator given, so the Windows spelling is testable anywhere.
pub fn full_path_with(root: &str, rel: &str, sep: char) -> String {
    let root = native_separators_with(root, sep);
    let rel = native_separators_with(rel, sep);
    let rel = rel.trim_start_matches(sep);
    if rel.is_empty() {
        return root;
    }
    let base = root.trim_end_matches(sep);
    // A drive root (`D:\`) or `/` keeps its one separator.
    format!("{base}{sep}{rel}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_path_on_windows_has_backslashes_only() {
        // The bug: `D:\src\repo` joined with git's `src/a.txt` was copied as `D:\src\repo\src/a.txt`.
        assert_eq!(
            full_path_with(r"D:\src\repo", "src/a.txt", '\\'),
            r"D:\src\repo\src\a.txt"
        );
        // The system backend's root comes from `git rev-parse --show-toplevel`: forward slashes.
        assert_eq!(
            full_path_with("D:/src/repo", "src/deep/a.txt", '\\'),
            r"D:\src\repo\src\deep\a.txt"
        );
        assert_eq!(full_path_with(r"D:\", "a.txt", '\\'), r"D:\a.txt");
        assert_eq!(
            full_path_with(r"\\server\share\repo/", "a/b", '\\'),
            r"\\server\share\repo\a\b"
        );
    }

    #[test]
    fn a_full_path_on_unix_keeps_a_backslash_that_is_part_of_a_name() {
        assert_eq!(
            full_path_with("/home/u/repo", "src/a.txt", '/'),
            "/home/u/repo/src/a.txt"
        );
        assert_eq!(
            full_path_with("/home/u/repo/", r"odd\name.txt", '/'),
            r"/home/u/repo/odd\name.txt"
        );
    }

    #[test]
    fn the_folder_of_the_repository_itself_is_the_root_alone() {
        assert_eq!(full_path_with("D:/src/repo", "", '\\'), r"D:\src\repo");
        assert_eq!(full_path_with("/srv/repo", "", '/'), "/srv/repo");
    }

    #[test]
    fn native_separators_turn_forward_slashes_on_windows_only() {
        assert_eq!(native_separators_with("D:/src/repo", '\\'), r"D:\src\repo");
        assert_eq!(native_separators_with(r"/srv/a\b", '/'), r"/srv/a\b");
        if cfg!(windows) {
            assert_eq!(full_path(Path::new("D:/r"), Path::new("x/y")), r"D:\r\x\y");
        } else {
            assert_eq!(full_path(Path::new("/r"), Path::new("x/y")), "/r/x/y");
        }
    }

    #[test]
    fn strips_the_plain_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\C:\src\GitPoulpi")),
            PathBuf::from(r"C:\src\GitPoulpi")
        );
    }

    #[test]
    fn strips_the_unc_verbatim_prefix_keeping_two_leading_backslashes() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\UNC\server\share\repo")),
            PathBuf::from(r"\\server\share\repo")
        );
    }

    #[test]
    fn leaves_a_path_without_the_prefix_untouched() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"C:\src")),
            PathBuf::from(r"C:\src")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new("/home/user/repo")),
            PathBuf::from("/home/user/repo")
        );
    }

    #[test]
    fn canonicalize_display_falls_back_when_the_path_is_gone() {
        let gone = Path::new(if cfg!(windows) {
            r"Z:\definitely\not\here\at\all"
        } else {
            "/definitely/not/here/at/all"
        });
        assert_eq!(canonicalize_display(gone), gone.to_path_buf());
    }

    #[test]
    fn git_dir_of_a_plain_checkout_is_dot_git() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join(".git")).unwrap();
        assert_eq!(git_dir(root.path()), Some(root.path().join(".git")));
    }

    #[test]
    fn git_dir_follows_a_relative_gitdir_file() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join(".git"),
            "gitdir: ../main/.git/worktrees/feature\n",
        )
        .unwrap();
        assert_eq!(
            git_dir(root.path()),
            Some(root.path().join("../main/.git/worktrees/feature"))
        );
    }

    #[test]
    fn git_dir_keeps_an_absolute_gitdir_target() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("elsewhere");
        std::fs::write(
            root.path().join(".git"),
            format!("gitdir: {}\n", target.display()),
        )
        .unwrap();
        assert_eq!(git_dir(root.path()), Some(target));
    }

    #[test]
    fn git_dir_rejects_a_missing_or_foreign_dot_git() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(git_dir(root.path()), None);
        std::fs::write(root.path().join(".git"), "not a gitdir file").unwrap();
        assert_eq!(git_dir(root.path()), None);
    }

    #[test]
    fn git_dir_of_a_bare_repository_is_left_to_the_caller() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::create_dir(root.path().join("refs")).unwrap();
        assert_eq!(git_dir(root.path()), None);
    }

    #[test]
    fn common_dir_is_the_git_dir_without_a_commondir_file() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(common_dir(dir.path()), dir.path());
    }

    #[test]
    fn common_dir_resolves_relative_and_absolute_commondir_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("commondir"), "../..\n").unwrap();
        assert_eq!(common_dir(dir.path()), dir.path().join("../.."));
        let abs = dir.path().join("shared");
        std::fs::write(dir.path().join("commondir"), abs.display().to_string()).unwrap();
        assert_eq!(common_dir(dir.path()), abs);
    }
}
