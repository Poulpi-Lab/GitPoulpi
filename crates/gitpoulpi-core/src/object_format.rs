//! Which object ids a repository uses, read from its configuration file.
//!
//! The domain's ids are SHA-1. A repository made with
//! `extensions.objectFormat = sha256` names every object with 64 digits, which
//! no reader here understands: a parser that drops the ids it does not know
//! shows it as an *empty* repository. So it is refused as a whole, by both
//! backends and by the daemon, with one typed error
//! ([`Error::UnsupportedObjectFormat`]).
//!
//! The format belongs to the repository, not to a worktree: it is in the
//! `config` of the **common** git directory, and git reads it from that file
//! alone (no include, no global value).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use crate::{paths, Error, Result};

/// The format of a SHA-256 repository, as git spells it.
pub const SHA256: &str = "sha256";

/// What a SHA-1 repository that also keeps SHA-256 names is refused as
/// (`extensions.compatObjectFormat`, which git calls incomplete).
pub const COMPAT: &str = "compatobjectformat";

/// The sentence a refusal of `format` is shown with.
pub fn message(format: &str) -> String {
    if format == COMPAT {
        return "This repository keeps both SHA-1 and SHA-256 object ids (compatObjectFormat), \
                which GitPoulpi cannot read yet. Your files are fine: use git on the command line."
            .to_string();
    }
    format!(
        "This repository uses {} object ids, which GitPoulpi cannot read yet. Your files are \
         fine: use git on the command line.",
        display_name(format)
    )
}

/// `sha256` as people write it (`SHA-256`); any other name in capitals.
pub fn display_name(format: &str) -> String {
    match format {
        SHA256 => "SHA-256".to_string(),
        other => other.to_uppercase(),
    }
}

/// The format of the repository whose configuration file holds `config`, when
/// it is one GitPoulpi cannot read; `None` for a plain SHA-1 repository.
pub fn unsupported_in(config: &str) -> Option<String> {
    let (mut format, mut compat) = (None, None);
    let mut in_extensions = false;
    for line in config.lines() {
        let mut line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let Some((section, rest)) = header.split_once(']') else {
                continue;
            };
            in_extensions = section.trim().eq_ignore_ascii_case("extensions");
            // A header and its first key may share a line.
            line = rest.trim();
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_extensions) else {
            continue;
        };
        let value = value.split(['#', ';']).next().unwrap_or_default();
        let value = value.trim().trim_matches('"').to_ascii_lowercase();
        // The last value wins, as in git.
        match key.trim().to_ascii_lowercase().as_str() {
            "objectformat" => format = Some(value),
            COMPAT => compat = Some(value),
            _ => {}
        }
    }
    match format {
        Some(format) if format != "sha1" => Some(format),
        _ => compat.map(|_| COMPAT.to_string()),
    }
}

/// Refuses the repository whose common git directory is `common_dir`. A
/// configuration that cannot be read refuses nothing: the operation that
/// follows says what is wrong.
pub fn check_common_dir(common_dir: &Path) -> Result<()> {
    let config = std::fs::read(common_dir.join("config")).unwrap_or_default();
    match unsupported_in(&String::from_utf8_lossy(&config)) {
        Some(format) => Err(Error::UnsupportedObjectFormat { format }),
        None => Ok(()),
    }
}

/// The common git directory of the repository at `root`: a checkout, a linked
/// worktree, a submodule or a bare repository.
fn common_dir_at(root: &Path) -> Option<PathBuf> {
    let git_dir = paths::git_dir(root).or_else(|| {
        (root.join("HEAD").is_file() && root.join("objects").is_dir()).then(|| root.to_path_buf())
    })?;
    Some(paths::common_dir(&git_dir))
}

/// A repository found readable: its configuration file, as it was then.
struct Known {
    config: PathBuf,
    stamp: (SystemTime, u64),
}

/// The readable repositories this process met, by root.
static READABLE: Mutex<Option<HashMap<PathBuf, Known>>> = Mutex::new(None);

fn stamp(config: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(config).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Refuses the repository at `root` when its ids cannot be read. The
/// configuration is read once per repository, then again only when the file
/// changed: a later call costs one file check. A folder that is no repository
/// is not refused (whatever is asked of it fails with its own reason).
pub fn check(root: &Path) -> Result<()> {
    {
        let known = READABLE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = known.as_ref().and_then(|map| map.get(root)) {
            if stamp(&k.config) == Some(k.stamp) {
                return Ok(());
            }
        }
    }
    let Some(common) = common_dir_at(root) else {
        return Ok(());
    };
    let config = common.join("config");
    // Taken before the read: a change in between is seen by the next call.
    let stamp = stamp(&config);
    check_common_dir(&common)?;
    if let Some(stamp) = stamp {
        READABLE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashMap::new)
            .insert(root.to_path_buf(), Known { config, stamp });
    }
    Ok(())
}

/// [`check`] for the repository that encloses `start`, for a discovery that
/// failed: git and libgit2 refuse some of these repositories themselves, in
/// words that read as "no repository here".
pub fn check_enclosing(start: &Path) -> Result<()> {
    match start.ancestors().find_map(common_dir_at) {
        Some(common) => check_common_dir(&common),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(dir: &Path, config: &str) {
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".git/config"), config).unwrap();
    }

    fn refused(result: Result<()>) -> Option<String> {
        match result {
            Err(Error::UnsupportedObjectFormat { format }) => Some(format),
            Err(other) => panic!("{other:?}"),
            Ok(()) => None,
        }
    }

    #[test]
    fn the_format_is_read_as_git_reads_it() {
        for config in [
            "[core]\n\trepositoryformatversion = 1\n[extensions]\n\tobjectformat = sha256\n",
            "[extensions]\nobjectFormat=sha256",
            "[Extensions] objectFormat = \"sha256\" # why\n",
            "[extensions]\n\tobjectformat = sha1\n[extensions]\n\tobjectformat = sha256 ; last\n",
            // Both: the ids are SHA-256 first of all.
            "[extensions]\n\tcompatobjectformat = sha1\n\tobjectformat = sha256\n",
        ] {
            assert_eq!(unsupported_in(config).as_deref(), Some(SHA256), "{config}");
        }
        for config in [
            "",
            "[core]\n\tbare = false\n",
            "[extensions]\n\tobjectformat = sha1\n\trefstorage = reftable\n",
            // Not the repository's format: another section, a comment.
            "[alias]\n\tobjectformat = sha256\n",
            "[extensions]\n\t# objectformat = sha256\n",
            "[extensions \"x\"]\n\tobjectformat = sha256\n",
        ] {
            assert_eq!(unsupported_in(config), None, "{config}");
        }
        assert_eq!(
            unsupported_in("[extensions]\n\tcompatObjectFormat = sha256\n").as_deref(),
            Some(COMPAT)
        );
    }

    #[test]
    fn a_linked_worktree_and_a_bare_repository_answer_for_the_repository() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("main");
        repository(&main, "[extensions]\n\tobjectformat = sha256\n");
        let admin = main.join(".git/worktrees/wt");
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        let wt = dir.path().join("wt");
        std::fs::create_dir_all(wt.join("deep")).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        assert_eq!(refused(check(&wt)).as_deref(), Some(SHA256));
        assert_eq!(
            refused(check_enclosing(&wt.join("deep"))).as_deref(),
            Some(SHA256)
        );

        let bare = dir.path().join("bare.git");
        std::fs::create_dir_all(bare.join("objects")).unwrap();
        std::fs::write(bare.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(bare.join("config"), "[extensions]\nobjectformat = sha256\n").unwrap();
        assert_eq!(refused(check(&bare)).as_deref(), Some(SHA256));

        assert_eq!(refused(check(dir.path())), None, "no repository");
    }

    #[test]
    fn a_readable_repository_is_looked_at_again_when_its_config_changes() {
        let dir = tempfile::tempdir().unwrap();
        repository(dir.path(), "[core]\n\tbare = false\n");
        assert_eq!(refused(check(dir.path())), None);
        // The folder now holds another repository.
        repository(dir.path(), "[extensions]\n\tobjectformat = sha256\n");
        assert_eq!(refused(check(dir.path())).as_deref(), Some(SHA256));
        // A refusal is not remembered.
        repository(dir.path(), "[core]\n\tbare = false\n");
        assert_eq!(refused(check(dir.path())), None);
    }
}
