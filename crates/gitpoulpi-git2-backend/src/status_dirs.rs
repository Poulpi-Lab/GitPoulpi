//! The working tree's directories a status looks into, for the daemon's idle
//! check (`gitpoulpi-daemon`'s `cache/idle.rs`): it lists these directories
//! on every poll and re-reads the status only when one of them changed.

use std::path::Path;

/// Every directory of the working tree at `root` that a status walks, as
/// `/`-separated paths relative to `root` (`""` is the root itself, first):
/// all of them but `.git`, ignored directories and nested repositories (a
/// submodule or a repository inside the tree shows as one entry, its content
/// never matters). Uses libgit2's ignore rules, which are git's, whichever
/// backend reads the status. `None` when the repository cannot be opened or
/// a directory cannot be listed.
pub fn status_dirs(root: &Path) -> Option<Vec<String>> {
    let repo = git2::Repository::open(root).ok()?;
    let workdir = repo.workdir()?.to_path_buf();
    let mut out = vec![String::new()];
    let mut next = 0;
    while next < out.len() {
        let rel = out[next].clone();
        next += 1;
        let dir = if rel.is_empty() {
            workdir.clone()
        } else {
            workdir.join(&rel)
        };
        for entry in std::fs::read_dir(&dir).ok()? {
            let Ok(entry) = entry else {
                continue;
            };
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                // Not valid Unicode: no `/`-path for it; its listing still
                // counts in the parent's.
                continue;
            };
            if name == ".git" {
                continue;
            }
            let child = if rel.is_empty() {
                name.to_string()
            } else {
                format!("{rel}/{name}")
            };
            if entry.path().join(".git").exists() {
                continue;
            }
            if repo.is_path_ignored(Path::new(&child)).unwrap_or(false) {
                continue;
            }
            out.push(child);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_directories_and_nested_repositories_are_left_out() {
        let fixture = gitpoulpi_testkit::FixtureRepoBuilder::new()
            .unwrap()
            .commit("first")
            .unwrap()
            .build();
        let root = fixture.root();
        std::fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();
        for d in ["src/a", "target/debug", "nested/.git", "empty", "logs.log"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let mut dirs = status_dirs(root).unwrap();
        dirs.sort();
        assert_eq!(dirs, vec!["", "empty", "src", "src/a"]);
    }
}
