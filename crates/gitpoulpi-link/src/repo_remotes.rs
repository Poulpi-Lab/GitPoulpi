//! Where a repository keeps its remotes, read without running the system
//! program: the `config` file's path (ordinary, linked worktree, bare) and
//! the `url` of each `[remote]` section. A frontend uses [`git_config_path`]
//! then [`parse_remote_urls`] to know which hosts a folder talks to (the
//! Radar's clone index, the hosting request's remotes).

use std::path::{Path, PathBuf};

/// Where the repository at `root` keeps its `config`.
///
/// An ordinary repository has it in `.git/`; a linked worktree's `.git`
/// is a *file* naming its private git dir, whose `commondir` points back
/// at the shared one, where `config` lives; a bare repository has it at
/// its root.
pub fn git_config_path(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git.join("config"));
    }
    if dot_git.is_file() {
        let pointer = std::fs::read_to_string(&dot_git).ok()?;
        let gitdir = root.join(pointer.trim().strip_prefix("gitdir:")?.trim());
        let common = match std::fs::read_to_string(gitdir.join("commondir")) {
            Ok(rel) => gitdir.join(rel.trim()),
            Err(_) => gitdir,
        };
        return Some(common.join("config"));
    }
    let bare = root.join("config");
    bare.is_file().then_some(bare)
}

/// Every `[remote "name"]` section's `url`, in file order.
///
/// Deliberately small: section headers and `url` keys, which is all the
/// owner column needs. Includes and `insteadOf` rewrites are not followed;
/// the worst that does is show the parent folder's name instead of an owner.
pub fn parse_remote_urls(config: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            current = line
                .strip_prefix("[remote \"") // i18n-english
                .and_then(|rest| rest.strip_suffix("\"]"))
                .map(str::to_string);
            continue;
        }
        let Some(name) = &current else { continue };
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("url") {
                out.push((name.clone(), value.trim().trim_matches('"').to_string()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_urls_are_read_from_a_git_config_file() {
        let config = "[core]\n\trepositoryformatversion = 0\n\
                      [remote \"origin\"]\n\turl = git@github.com:me/a.git\n\
                      \tfetch = +refs/heads/*:refs/remotes/origin/*\n\
                      [branch \"main\"]\n\tremote = origin\n\
                      [remote \"up\"]\n\turl = https://github.com/them/a.git\n";
        assert_eq!(
            parse_remote_urls(config),
            vec![
                ("origin".to_string(), "git@github.com:me/a.git".to_string()),
                (
                    "up".to_string(),
                    "https://github.com/them/a.git".to_string()
                ),
            ]
        );
    }

    #[test]
    fn the_config_of_each_repository_layout_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("a/.git")).unwrap();
        assert_eq!(
            git_config_path(&root.join("a")),
            Some(root.join("a/.git/config"))
        );
        std::fs::create_dir_all(root.join("shared/wt1")).unwrap();
        std::fs::create_dir_all(root.join("w")).unwrap();
        std::fs::write(
            root.join("w/.git"),
            format!("gitdir: {}\n", root.join("shared/wt1").display()),
        )
        .unwrap();
        std::fs::write(root.join("shared/wt1/commondir"), "..\n").unwrap();
        assert_eq!(
            git_config_path(&root.join("w")),
            Some(root.join("shared/wt1/../config"))
        );
        std::fs::create_dir_all(root.join("bare")).unwrap();
        assert_eq!(git_config_path(&root.join("bare")), None);
        std::fs::write(root.join("bare/config"), "").unwrap();
        assert_eq!(
            git_config_path(&root.join("bare")),
            Some(root.join("bare/config"))
        );
    }
}
