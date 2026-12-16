//! The local tags a fetch saw their remote delete, waiting for the user's
//! "Delete locally" or "Keep" (see
//! [`gitpoulpi_core::domain::DELETED_REMOTE_TAGS_FILE`]).
//!
//! A fetch prunes the remote-tag mirror; the tags it pruned that are still
//! here, at the commit the remote had, are written to the file
//! ([`record`]). `refs()` (both backends) reads it back into
//! `TagSync::deleted_on` ([`apply`]), skipping a line that no longer
//! describes the repository: a tag deleted or moved here since, one a
//! remote has again, a remote that is gone. "Keep" removes lines
//! ([`keep`]); deleting the tag needs nothing (the line is then skipped, so
//! undoing the delete brings the question back with the tag).

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{Oid, Ref, RefKind, RemoteTagGone, RepoRef, DELETED_REMOTE_TAGS_FILE};
use gitpoulpi_core::{paths, Error, Result};

/// One line of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    remote: String,
    tag: String,
    /// What the remote's tag pointed at (peeled to the commit).
    commit: Oid,
}

fn file(root: &Path) -> Option<PathBuf> {
    let git_dir = paths::git_dir(root)?;
    Some(paths::common_dir(&git_dir).join(DELETED_REMOTE_TAGS_FILE))
}

/// The recorded lines; a missing or unreadable file is none, a malformed
/// line is skipped.
fn read(root: &Path) -> Vec<Entry> {
    let Some(path) = file(root) else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let (remote, tag, commit) = (parts.next()?, parts.next()?, parts.next()?);
            (!remote.is_empty() && !tag.is_empty()).then_some(())?;
            Some(Entry {
                remote: remote.to_string(),
                tag: tag.to_string(),
                commit: Oid::from_hex(commit.trim())?,
            })
        })
        .collect()
}

/// Replaces the file (atomically: a temp file renamed over it); no lines
/// removes it.
fn write(root: &Path, entries: &[Entry]) -> Result<()> {
    let path = file(root)
        .ok_or_else(|| Error::Backend(format!("{} is not a git repository", root.display())))?;
    let io = |e: std::io::Error| Error::Backend(format!("{}: {e}", path.display()));
    if entries.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
            _ => Ok(()),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let text: String = entries
        .iter()
        .map(|e| format!("{}\t{}\t{}\n", e.remote, e.tag, e.commit.to_hex()))
        .collect();
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(io)?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        io(e)
    })
}

/// Records what a fetch found (`(remote, tag, commit)`, from
/// `tags::tags_lost_on_remote`) and returns it as the fetch's
/// `deleted_on_remote`. Nothing found touches nothing.
pub(crate) fn record(repo: &RepoRef, lost: &[(String, String, Oid)]) -> Result<Vec<RemoteTagGone>> {
    if lost.is_empty() {
        return Ok(Vec::new());
    }
    let mut entries = read(&repo.root);
    let mut found = Vec::new();
    for (remote, tag, commit) in lost {
        match entries
            .iter_mut()
            .find(|e| e.remote == *remote && e.tag == *tag)
        {
            Some(known) => known.commit = *commit,
            None => entries.push(Entry {
                remote: remote.clone(),
                tag: tag.clone(),
                commit: *commit,
            }),
        }
        found.push(RemoteTagGone {
            remote: remote.clone(),
            tag: tag.clone(),
        });
    }
    write(&repo.root, &entries)?;
    Ok(found)
}

/// See `GitBackend::tag_keep_deleted_on_remote`.
pub fn keep(repo: &RepoRef, names: &[String]) -> Result<()> {
    let mut entries = read(&repo.root);
    let before = entries.len();
    entries.retain(|e| !names.contains(&e.tag));
    if entries.len() == before {
        return Ok(());
    }
    write(&repo.root, &entries)
}

/// Fills in `TagSync::deleted_on` of the local tags in `refs` (after
/// `apply_tag_sync`). One function for both backends.
pub fn apply_deleted_on_remote(refs: &mut [Ref], root: &Path, remote_names: &[String]) {
    let entries = read(root);
    if entries.is_empty() {
        return;
    }
    for r in refs.iter_mut() {
        let RefKind::Tag { name } = &r.kind else {
            continue;
        };
        let target = r.target;
        let Some(sync) = r.tag_sync.as_mut().filter(|s| s.local) else {
            continue;
        };
        let on = sync.on_remotes();
        let mut deleted_on: Vec<String> = entries
            .iter()
            .filter(|e| e.tag == *name)
            .filter(|e| {
                e.commit == target && remote_names.contains(&e.remote) && !on.contains(&e.remote)
            })
            .map(|e| e.remote.clone())
            .collect();
        deleted_on.sort();
        deleted_on.dedup();
        sync.deleted_on = deleted_on.into();
    }
}
