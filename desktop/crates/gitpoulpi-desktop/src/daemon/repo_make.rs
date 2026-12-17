//! Making a repository: clone and init. The same daemon requests the terminal UI sends (`Clone` and
//! `Init` carry no repository: they produce one), here on the Home tab's own link so the clone is a daemon
//! job like any other: the jobs indicator shows it, its cross cancels it, and it ends the way the
//! terminal UI's clone does (the half folder is removed when it is canceled).
//!
//! The rules around the forms (the folder name a URL gives, what the destination may hold) are the terminal
//! UI's (`clone_dialog`, `init_dialog` keep them private), restated here and tested.

use std::future::Future;
use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{CloneOptions, InitOptions, OperationKind, RepoRef};

use super::Backend;

impl Backend {
    /// Clones `url` into `dest` (an absolute folder git creates). The answer is the new repository.
    pub fn clone_repo(
        &self,
        url: &str,
        dest: &Path,
        opts: &CloneOptions,
    ) -> impl Future<Output = Result<RepoRef, String>> + Send + 'static {
        self.call::<RepoRef>(
            OperationKind::Clone,
            serde_json::json!({ "url": url, "dest": dest, "opts": opts }),
        )
    }

    /// `git init` in `path` (created when missing).
    pub fn init_repo(
        &self,
        path: &Path,
        opts: &InitOptions,
    ) -> impl Future<Output = Result<RepoRef, String>> + Send + 'static {
        self.call::<RepoRef>(
            OperationKind::Init,
            serde_json::json!({ "path": path, "opts": opts }),
        )
    }
}

/// The folder name `git clone <url>` would choose: the last path segment of the URL (or of a local path,
/// either separator), minus `.git`.
pub fn repo_name_from_url(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches(['/', '\\']);
    let last = trimmed
        .rsplit(['/', '\\', ':'])
        .find(|s| !s.is_empty())
        .unwrap_or("repo");
    let name = last.strip_suffix(".git").unwrap_or(last);
    if name.is_empty() {
        "repo".to_string()
    } else {
        name.to_string()
    }
}

/// What the destination of a clone holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dest {
    /// Not there: git creates it.
    Missing,
    /// There and empty: git clones into it.
    Empty,
    /// Something is in it: git refuses.
    NotEmpty,
}

pub fn inspect_dest(dest: &Path) -> Dest {
    match std::fs::read_dir(dest) {
        Err(_) => Dest::Missing,
        Ok(mut it) => {
            if it.next().is_none() {
                Dest::Empty
            } else {
                Dest::NotEmpty
            }
        }
    }
}

/// The destination folder of a clone: the absolute `parent` (a leading `~` is the home folder) plus the
/// folder `name`, with the terminal UI's refusals.
pub fn clone_dest(parent: &str, name: &str) -> Result<PathBuf, String> {
    use gitpoulpi_i18n::msg::clone as m;
    let (parent, name) = (parent.trim(), name.trim());
    let parent = expand_home(parent);
    if !parent.is_absolute() {
        return Err(m::WHERE_NOT_ABSOLUTE.get().to_string());
    }
    if name.is_empty() {
        return Err(m::NAME_EMPTY.get().to_string());
    }
    if name.contains(['/', '\\']) {
        return Err(m::NAME_SEPARATOR.get().to_string());
    }
    if name == "." || name == ".." {
        return Err(m::NAME_DOTS.get().to_string());
    }
    if name.ends_with(['.', ' ']) {
        return Err(m::NAME_TRAILING.get().to_string());
    }
    Ok(parent.join(name))
}

/// `~` and `~/...` as the home folder.
pub fn expand_home(text: &str) -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    match (text.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            PathBuf::from(home).join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_name_is_the_last_segment_without_dot_git() {
        assert_eq!(
            repo_name_from_url("https://example.org/acme/tools.git"),
            "tools"
        );
        assert_eq!(repo_name_from_url("git@example.org:acme/tools"), "tools");
        assert_eq!(repo_name_from_url("/srv/git/tools.git/"), "tools");
        assert_eq!(repo_name_from_url("C:\\srv\\tools.git"), "tools");
        assert_eq!(repo_name_from_url("  "), "repo");
    }

    #[test]
    fn the_destination_joins_the_folder_and_the_name_and_refuses_a_bad_name() {
        // A full path of this platform: `/srv` has no drive on Windows.
        let srv = if cfg!(windows) { "C:\\srv" } else { "/srv" };
        assert_eq!(
            clone_dest(srv, "tools").unwrap(),
            Path::new(srv).join("tools")
        );
        assert!(clone_dest("rel", "tools").is_err(), "a full path is needed");
        assert!(clone_dest("", "x").is_err());
        assert!(clone_dest(srv, "").is_err());
        assert!(clone_dest(srv, "a/b").is_err());
        assert!(clone_dest(srv, "..").is_err());
        assert!(clone_dest(srv, "x.").is_err());
    }

    #[test]
    fn the_destination_is_inspected_before_git_is() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(inspect_dest(&d.path().join("new")), Dest::Missing);
        assert_eq!(inspect_dest(d.path()), Dest::Empty);
        std::fs::write(d.path().join("f"), "x").unwrap();
        assert_eq!(inspect_dest(d.path()), Dest::NotEmpty);
    }
}
