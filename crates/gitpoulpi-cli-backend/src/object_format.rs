//! `gitpoulpi_core::object_format::check` for a repository whose git may run
//! somewhere else: a linked worktree or a submodule made by git in WSL names
//! its git directory as that git sees it (`/mnt/c/...`), which this machine
//! only finds once the runner translated it.

use std::path::{Path, PathBuf};

use gitpoulpi_core::{object_format, paths, Result};

/// The git directory of `root` in this machine's words, when its `.git` file
/// holds a path only the current runner understands.
fn translated_git_dir(root: &Path) -> Option<PathBuf> {
    crate::runner::current()?;
    if paths::git_dir(root)?.is_dir() {
        return None;
    }
    let text = std::fs::read_to_string(root.join(".git")).ok()?;
    let target = text.lines().next()?.strip_prefix("gitdir:")?.trim();
    Some(crate::runner::host_path(target)).filter(|dir| dir.is_dir())
}

/// Refuses the repository at `root` when its object ids cannot be read.
pub(crate) fn check(root: &Path) -> Result<()> {
    match translated_git_dir(root) {
        Some(git_dir) => object_format::check_common_dir(&paths::common_dir(&git_dir)),
        None => object_format::check(root),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{self, GitRequest, GitRunner, RemoteChild};

    /// Paths there are the paths here behind `/elsewhere`.
    struct Elsewhere;
    impl GitRunner for Elsewhere {
        fn kind(&self) -> &'static str {
            "elsewhere"
        }
        fn ready(&self) -> Result<()> {
            Ok(())
        }
        fn spawn(&self, _: GitRequest) -> std::io::Result<RemoteChild> {
            Err(std::io::Error::other("no git here"))
        }
        fn to_git_path(&self, host: &Path) -> Result<String> {
            Ok(format!("/elsewhere{}", host.display()))
        }
        fn to_host_path(&self, git: &str) -> PathBuf {
            PathBuf::from(git.trim_start_matches("/elsewhere"))
        }
        fn map_message(&self, text: &str) -> String {
            text.into()
        }
        fn git_version(&self) -> Option<(u32, u32)> {
            None
        }
    }

    #[test]
    fn a_worktree_named_by_the_runners_git_is_refused_for_its_repository() {
        let dir = tempfile::tempdir().unwrap();
        let admin = dir.path().join("main/.git/worktrees/wt");
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        std::fs::write(
            dir.path().join("main/.git/config"),
            "[extensions]\n\tobjectformat = sha256\n",
        )
        .unwrap();
        let wt = dir.path().join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(
            wt.join(".git"),
            format!("gitdir: /elsewhere{}\n", admin.display()),
        )
        .unwrap();

        assert!(check(&wt).is_ok(), "nothing translates the path");
        let _runner = runner::enter(Some(std::sync::Arc::new(Elsewhere)));
        assert!(check(&wt).is_err());
    }
}
