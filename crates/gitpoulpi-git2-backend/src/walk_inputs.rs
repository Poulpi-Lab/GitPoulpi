//! What an all-refs `log` walk starts from, read in this process.
//!
//! The daemon's targeted Log refresh (`gitpoulpi_daemon::log_carry`) proves
//! that a Log it already holds, plus or minus a few commits, is what a full
//! walk would answer now. A walk's answer is a function of the commits it
//! starts from, in the order the walk receives them, and of the commit
//! objects (immutable). This module reads that start list without a process
//! for either backend, and the few commit facts the proof needs (committer
//! time, parents). Anything it cannot read faithfully (a replacement ref, a
//! grafts file, a ref that does not reach a commit) is `None`: the caller
//! then reads the Log in full.

use gitpoulpi_core::domain::{visible_tips, Oid, RefFilter, RepoRef};

use crate::repo::{open, to_domain_oid, to_git2_oid};

/// Which walk the start list is for: the order matters, and the two
/// implementations receive their starts differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkOrder {
    /// libgit2's revwalk as the git2 backend seeds it: each family sorted
    /// by name (not in the reference iterator's order, which lists loose
    /// refs before packed ones: `graph_walk::push_family`), then a detached
    /// HEAD.
    Libgit2,
    /// `git log --branches --tags --remotes HEAD`: each family sorted by
    /// name, then HEAD.
    SystemGit,
}

/// The starts of one walk, deduplicated on first occurrence, plus a key of
/// the other files that change what a walk reaches (`shallow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkStarts {
    pub starts: Vec<Oid>,
    pub aux: u64,
}

const FAMILIES: [&str; 3] = ["refs/heads/", "refs/tags/", "refs/remotes/"];

/// The start list of an all-refs walk under `hidden`, as `order`'s walk
/// receives it. `None` when it cannot be read faithfully.
pub fn walk_starts(repo: &RepoRef, hidden: &RefFilter, order: WalkOrder) -> Option<WalkStarts> {
    let git = open(repo).ok()?;
    let git_dir = git.path().to_path_buf();
    let common = git.commondir().to_path_buf();
    // A grafts file or replacement refs rewrite parents behind the walk's
    // back; never derived.
    if common.join("info").join("grafts").exists() {
        return None;
    }
    if git.references_glob("refs/replace/*").ok()?.next().is_some() {
        return None;
    }
    let aux = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::fs::read(common.join("shallow"))
            .unwrap_or_default()
            .hash(&mut h);
        std::fs::read(git_dir.join("shallow"))
            .unwrap_or_default()
            .hash(&mut h);
        h.finish()
    };
    let filtered = !hidden.is_empty();
    // (name, peeled commit), family by family, each sorted by name below.
    let mut rows: Vec<(String, Oid)> = Vec::new();
    for family in FAMILIES {
        let mut fam: Vec<(String, Oid)> = Vec::new();
        for reference in git.references_glob(&format!("{family}*")).ok()? {
            let reference = reference.ok()?;
            let symbolic = reference.kind() == Some(git2::ReferenceType::Symbolic);
            // A filtered walk leaves symbolic refs out (they mirror another
            // ref); an unfiltered one resolves them like any other.
            if symbolic && filtered {
                continue;
            }
            let name = reference.name().ok()?.to_string();
            let resolved = if symbolic {
                reference.resolve().ok()?
            } else {
                reference
            };
            let commit = match resolved.peel_to_commit() {
                Ok(c) => c,
                // A tag of a tree or a blob: the two walks differ on it.
                Err(_) => return None,
            };
            fam.push((name, to_domain_oid(commit.id()).ok()?));
        }
        // Both walks take each family by name.
        fam.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        rows.extend(fam);
    }
    let head_detached = git.head_detached().unwrap_or(false);
    let head = git
        .head()
        .ok()
        .and_then(|h| h.peel_to_commit().ok())
        .and_then(|c| to_domain_oid(c.id()).ok());
    let ordered: Vec<Oid> = if filtered {
        visible_tips(hidden, &rows, head)
    } else {
        let head_seed = match order {
            WalkOrder::SystemGit => head,
            WalkOrder::Libgit2 => head.filter(|_| head_detached),
        };
        rows.into_iter()
            .map(|(_, id)| id)
            .chain(head_seed)
            .collect()
    };
    let mut seen = std::collections::HashSet::new();
    let starts = ordered.into_iter().filter(|id| seen.insert(*id)).collect();
    Some(WalkStarts { starts, aux })
}

/// A commit's committer time (what both walks sort by) and parents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFacts {
    pub committer_time: i64,
    pub parents: Vec<Oid>,
}

/// The facts of each id, in order. `None` when any cannot be read.
pub fn commit_facts(repo: &RepoRef, ids: &[Oid]) -> Option<Vec<CommitFacts>> {
    let git = open(repo).ok()?;
    ids.iter()
        .map(|id| {
            let commit = git.find_commit(to_git2_oid(*id).ok()?).ok()?;
            let committer_time = commit.committer().when().seconds();
            let parents = commit
                .parent_ids()
                .map(|p| to_domain_oid(p).ok())
                .collect::<Option<Vec<_>>>()?;
            Some(CommitFacts {
                committer_time,
                parents,
            })
        })
        .collect()
}
