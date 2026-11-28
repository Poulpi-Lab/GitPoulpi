//! What a background probe finds out about a repository for its Home row: the branch checked out now,
//! whether the tree is dirty, ahead and behind, the changed and added counts and the owner of the
//! default remote. The terminal UI's `repo_probe` keeps this private, so it is restated here: one `git
//! status --porcelain=v2 --branch` and one `git config` per row, run off the UI thread, never on the
//! render path, and only while the Home tab is on screen.

use std::path::Path;
use std::process::{Command, Stdio};

/// What a probe found out about a repository, filled in after its row is already on screen (`None` on
/// the row means "still looking"). The terminal UI's `RepoFacts`; `main` has moved it to `gitpoulpi-app`
/// (`repo_facts`), which this branch swaps in when it takes that commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoFacts {
    /// The branch checked out now, which may differ from the one the recent list remembered.
    pub branch: Option<String>,
    /// Anything at all in the working tree or the index.
    pub dirty: bool,
    pub ahead: u32,
    pub behind: u32,
    /// Files changed (modified, deleted, renamed, conflicted) and files added (untracked or new).
    pub modified: u32,
    pub added: u32,
    /// The owner or namespace of the default remote's URL; `None` with no remote.
    pub owner: Option<String>,
}

/// Reads the facts of the repository at `path`. `None` when git cannot be run or `path` is no repository.
pub fn probe(path: &Path) -> Option<RepoFacts> {
    let status = run(path, &["status", "--porcelain=v2", "--branch"])?;
    let mut facts = parse_status(&status);
    facts.owner =
        run(path, &["config", "--get", "remote.origin.url"]).and_then(|url| owner_of(url.trim()));
    Some(facts)
}

fn run(path: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(path)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Parses `git status --porcelain=v2 --branch`.
pub fn parse_status(text: &str) -> RepoFacts {
    let mut f = RepoFacts::default();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            f.branch = (head != "(detached)").then(|| head.to_string());
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            for part in ab.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    f.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    f.behind = n.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with('#') {
            continue;
        } else if let Some(kind) = line.chars().next() {
            f.dirty = true;
            let xy: Vec<char> = line.chars().skip(2).take(2).collect();
            match kind {
                '?' => f.added += 1,
                '1' | '2' | 'u' => {
                    if xy.first() == Some(&'A') {
                        f.added += 1;
                    } else {
                        f.modified += 1;
                    }
                }
                _ => {}
            }
        }
    }
    f
}

/// The owner or namespace of a remote URL: `owner` of `https://host/owner/repo.git`, `group/sub` of
/// `git@host:group/sub/repo`. `None` for a local path or an empty URL.
pub fn owner_of(url: &str) -> Option<String> {
    let rest = if let Some((_, after)) = url.split_once("://") {
        after.split_once('/')?.1
    } else if let Some((_, after)) = url.split_once(':').filter(|_| url.contains('@')) {
        after
    } else {
        return None;
    };
    let rest = rest.trim_matches('/');
    let (owner, _repo) = rest.rsplit_once('/')?;
    (!owner.is_empty()).then(|| owner.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_output_gives_branch_counts_and_ahead_behind() {
        let text = "# branch.oid abc\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b src/x.rs\n1 A. N... 000000 100644 100644 a b new.rs\n? untracked.txt\n";
        let f = parse_status(text);
        assert_eq!(f.branch.as_deref(), Some("main"));
        assert_eq!((f.ahead, f.behind), (2, 1));
        assert!(f.dirty);
        assert_eq!((f.modified, f.added), (1, 2));
    }

    #[test]
    fn a_clean_detached_tree_has_no_branch_and_is_not_dirty() {
        let f = parse_status("# branch.oid abc\n# branch.head (detached)\n");
        assert_eq!(f.branch, None);
        assert!(!f.dirty);
    }

    #[test]
    fn the_owner_comes_from_the_remote_url() {
        assert_eq!(
            owner_of("https://example.org/acme/tools.git").as_deref(),
            Some("acme")
        );
        assert_eq!(
            owner_of("git@example.org:group/sub/tools.git").as_deref(),
            Some("group/sub")
        );
        assert_eq!(owner_of("/srv/git/tools.git"), None);
    }
}
