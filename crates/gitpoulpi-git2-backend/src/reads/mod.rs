pub(crate) mod ahead_behind;
mod commit_graph;
mod files;
pub(crate) mod graph_walk;
mod messages;
mod refs;
mod stat_cache;
pub(crate) mod walk_cache;
mod walk_extend;

#[cfg(feature = "submodule")]
pub use files::submodules;
pub use files::{
    blame, conflict_entries, grep_tree, list_tree, merge_document, provably_no_conflicts,
    provably_no_rebase, read_blob, read_blob_bytes, worktrees,
};
pub use messages::commit_messages;
pub use refs::{ahead_behind, merge_base, refs, remotes, resolve, stashes};

use std::cell::RefCell;
use std::path::PathBuf;

use gitpoulpi_core::domain::{
    commit_summary, decode_commit_text, CommitGraph, CommitNode, CommitStat, DiffFileList,
    DiffLine, DiffTarget, FileDiff, FileStatus, Hunk, HunkId, LineOrigin, LogOptions, Oid, RepoRef,
    StatusEntry, WorkingTree,
};
use gitpoulpi_core::Result;

use crate::repo::{map_err, open, to_domain_oid, to_git2_oid};

fn status_options() -> git2::StatusOptions {
    let mut opts = git2::StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        // A staged rename is one entry at its new path, as git's own status.
        .renames_head_to_index(true)
        // libgit2 2.0 refreshes the index from any status unless told not to: `stat_cache` does it,
        // only when it spares reads, with the lock held from the read to the write.
        .update_index(false);
    opts
}

pub fn status(repo: &RepoRef) -> Result<WorkingTree> {
    let git_repo = open(repo)?;
    let statuses = git_repo
        .statuses(Some(&mut status_options()))
        .map_err(map_err)?;
    let mut files = status_entries(&statuses);
    // Stale stat data (a copied checkout, a `touch`): refresh it, as
    // `git status` does, so the next status does not read every file again.
    if stat_cache::has_stale_entries(&statuses) {
        let index_path = git_repo
            .index()
            .ok()
            .and_then(|i| i.path().map(PathBuf::from));
        if let Some(refreshed) = index_path.and_then(|path| {
            stat_cache::refresh(repo, &path, &mut status_options(), status_entries)
        }) {
            files = refreshed;
        }
    }
    drop(statuses);

    pair_worktree_renames(&git_repo, &mut files);

    Ok(WorkingTree {
        files,
        ..WorkingTree::default()
    })
}

/// A libgit2 status list as the domain's entries.
fn status_entries(statuses: &git2::Statuses<'_>) -> Vec<StatusEntry> {
    statuses
        .iter()
        .filter_map(|entry| {
            let s = entry.status();
            // For a staged rename libgit2's `path()` is the OLD path: the
            // new one and the origin come from the head-to-index delta.
            let (path, renamed_from) = match entry.head_to_index() {
                Some(delta) if s.contains(git2::Status::INDEX_RENAMED) => (
                    delta.new_file().path().map(PathBuf::from)?,
                    delta.old_file().path().map(PathBuf::from),
                ),
                _ => (entry.path().ok().map(PathBuf::from)?, None),
            };

            let index = if s.contains(git2::Status::CONFLICTED) {
                Some(FileStatus::Conflicted)
            } else if s.contains(git2::Status::INDEX_NEW) {
                Some(FileStatus::Added)
            } else if s.contains(git2::Status::INDEX_MODIFIED) {
                Some(FileStatus::Modified)
            } else if s.contains(git2::Status::INDEX_DELETED) {
                Some(FileStatus::Deleted)
            } else if s.contains(git2::Status::INDEX_RENAMED) {
                Some(FileStatus::Renamed)
            } else {
                None
            };

            let worktree = if s.contains(git2::Status::CONFLICTED) {
                Some(FileStatus::Conflicted)
            } else if s.contains(git2::Status::WT_NEW) {
                Some(FileStatus::Untracked)
            } else if s.contains(git2::Status::WT_MODIFIED) {
                Some(FileStatus::Modified)
            } else if s.contains(git2::Status::WT_DELETED) {
                Some(FileStatus::Deleted)
            } else if s.contains(git2::Status::WT_RENAMED) {
                Some(FileStatus::Renamed)
            } else {
                None
            };

            if index.is_none() && worktree.is_none() {
                return None;
            }
            Some(StatusEntry {
                renamed_from,
                path,
                index,
                worktree,
            })
        })
        .collect()
}

/// Pairs the working tree's deleted tracked files with its new ones (what
/// libgit2's status leaves as a deletion plus an untracked file): the shared
/// `pair_unstaged_renames`, the old side read from the index.
fn pair_worktree_renames(git_repo: &git2::Repository, files: &mut [StatusEntry]) {
    use gitpoulpi_core::domain::{
        is_unstaged_rename_source, pair_unstaged_renames, read_workdir_candidate, RenameSide,
        RENAME_LIMIT,
    };
    let sources = files
        .iter()
        .filter(|e| is_unstaged_rename_source(e))
        .count();
    let any_new = files.iter().any(|e| {
        e.index.is_none()
            && matches!(
                e.worktree,
                Some(FileStatus::Untracked) | Some(FileStatus::Added)
            )
    });
    if sources == 0 || sources > RENAME_LIMIT || !any_new {
        return;
    }
    let (Some(root), Ok(index)) = (git_repo.workdir().map(PathBuf::from), git_repo.index()) else {
        return;
    };
    pair_unstaged_renames(files, |path, side| match side {
        RenameSide::New => read_workdir_candidate(&root, path),
        RenameSide::Old => {
            let entry = index.get_path(path, 0)?;
            // A submodule (gitlink) is not a blob.
            if entry.mode & 0o170000 != 0o100000 {
                return None;
            }
            let blob = git_repo.find_blob(entry.id).ok()?;
            (blob.size() as u64 <= gitpoulpi_core::domain::RENAME_MAX_FILE_BYTES)
                .then(|| blob.content().to_vec())
        }
    });
}

/// The commit total counted in-process (`log.commit_count = "libgit2"`):
/// the same refs as `log` (branches, tags, remotes; `HEAD` or `start_ref`
/// otherwise), no sorting, nothing hidden and no commit object loaded by
/// this code, so no process is spawned and the walk is as cheap as libgit2
/// allows. A path filter needs history simplification libgit2 has no
/// equivalent of, so that one case still asks system git.
pub fn count_commits(repo: &RepoRef, opts: &LogOptions) -> Result<u64> {
    if !opts.paths.is_empty() {
        return gitpoulpi_core::GitBackend::count_commits(
            &gitpoulpi_cli_backend::SystemGitBackend::new(),
            repo,
            opts,
        );
    }
    let git_repo = open(repo)?;
    // The commit-graph file answers the same set without parsing a commit object.
    if let Some(order) = graph_walk::order(&git_repo, opts) {
        return Ok(order.len() as u64);
    }
    let Ok(mut revwalk) = git_repo.revwalk() else {
        return Ok(0);
    };
    let pushed = if opts.all_refs {
        // Same refs as `log` (never the remote-tag mirror).
        push_all_refs(&git_repo, &mut revwalk, &opts.hidden)
    } else {
        match &opts.start_ref {
            Some(start) => revwalk.push_ref(start).or_else(|_| {
                git_repo
                    .revparse_single(start)
                    .and_then(|object| revwalk.push(object.id()))
            }),
            None => revwalk.push_head(),
        }
    };
    if pushed.is_err() {
        // Unborn branch: a valid state, zero commits.
        return Ok(0);
    }
    // Order is irrelevant to a count; skipping the sort lets libgit2 stop
    // buffering and sorting the whole history.
    revwalk.set_sorting(git2::Sort::NONE).map_err(map_err)?;
    Ok(revwalk.count() as u64)
}

/// The repository's `.mailmap` (the worktree's file, else `HEAD:.mailmap`
/// in a bare repository) and then `mailmap.file`, as git layers them.
///
/// Parsed by `gitpoulpi_core`'s `Mailmap`, not libgit2's: libgit2 compares
/// the email case-sensitively where git does not (`ALEX@old.example.com` is
/// not mapped by a line for `alex@old.example.com`), and the contract suite
/// pins that both backends show what `git log --use-mailmap` shows.
fn load_mailmap(git_repo: &git2::Repository) -> gitpoulpi_core::domain::rewrite::Mailmap {
    use gitpoulpi_core::domain::rewrite::Mailmap;
    let mut map = match git_repo.workdir() {
        Some(dir) => std::fs::read_to_string(dir.join(".mailmap")).unwrap_or_default(),
        None => git_repo
            .revparse_single("HEAD:.mailmap")
            .ok()
            .and_then(|o| o.into_blob().ok())
            .map(|b| String::from_utf8_lossy(b.content()).into_owned())
            .unwrap_or_default(),
    };
    map = map.replace('\r', "");
    let mut out = Mailmap::parse(&map);
    if let Some(file) = git_repo
        .config()
        .ok()
        .and_then(|c| c.get_path("mailmap.file").ok())
    {
        if let Ok(text) = std::fs::read_to_string(file) {
            out.extend(Mailmap::parse(&text));
        }
    }
    out
}

/// Each identity as the `.mailmap` shows it (see `GitBackend::mailmap_resolve`).
pub fn mailmap_resolve(
    repo: &RepoRef,
    idents: &[gitpoulpi_core::domain::rewrite::Ident],
) -> Result<Vec<gitpoulpi_core::domain::rewrite::Ident>> {
    let map = load_mailmap(&open(repo)?);
    Ok(idents.iter().map(|i| map.resolve(i)).collect())
}

/// Seed `revwalk` for an `all_refs` walk: the commits
/// `graph_walk::all_refs_pushes` lists (the three ref families, each in name
/// order, then a detached HEAD; with a filter, the visible tips of
/// `gitpoulpi_core::domain::visible_tips`, the decision both backends share),
/// pushed one by one so the order never depends on which refs are packed.
/// `Err` means the walk has no starting point (unborn, or nothing visible).
fn push_all_refs(
    git_repo: &git2::Repository,
    revwalk: &mut git2::Revwalk<'_>,
    filter: &gitpoulpi_core::domain::RefFilter,
) -> std::result::Result<(), git2::Error> {
    if let Some(starts) = graph_walk::all_refs_pushes(git_repo, filter) {
        for id in starts {
            revwalk.push(id)?;
        }
        return Ok(());
    }
    // A listing that could not be read, or nothing to walk: libgit2's own
    // pushes, whose errors say which.
    if filter.is_empty() {
        // A repository can lack any of the three (no remotes, no tags) and
        // `push_glob` errors on a glob that matches nothing, so only a
        // failure of *all three* means the walk has no starting point.
        let heads = revwalk.push_glob("refs/heads/*");
        let tags = revwalk.push_glob("refs/tags/*");
        let remotes = revwalk.push_glob("refs/remotes/*");
        // A detached HEAD is always walked, like the current branch: the
        // commits made there that no ref reaches would otherwise vanish.
        // (On a branch HEAD is a ref already; no extra seed.)
        let head = if git_repo.head_detached().unwrap_or(false) {
            revwalk.push_head()
        } else {
            Err(git2::Error::from_str("on a branch"))
        };
        return if heads.is_ok() || tags.is_ok() || remotes.is_ok() || head.is_ok() {
            Ok(())
        } else {
            heads
        };
    }
    let tips = visible_tips(git_repo, filter)?;
    if tips.is_empty() {
        return Err(git2::Error::from_str("no visible tip"));
    }
    for tip in tips {
        revwalk.push(git2::Oid::from_bytes(&tip.0)?)?;
    }
    Ok(())
}

/// The tips a walk with a non-empty ref filter starts from (`push_all_refs`, `graph_walk`).
fn visible_tips(
    git_repo: &git2::Repository,
    filter: &gitpoulpi_core::domain::RefFilter,
) -> std::result::Result<Vec<Oid>, git2::Error> {
    let mut refs: Vec<(String, Oid)> = Vec::new();
    for pattern in ["refs/heads/*", "refs/tags/*", "refs/remotes/*"] {
        // Each family in name order, never in libgit2's listing order (loose
        // refs first): see `graph_walk::push_family`.
        let family_start = refs.len();
        for reference in git_repo.references_glob(pattern)?.flatten() {
            // `refs/remotes/<r>/HEAD` and friends mirror another ref: not a
            // tip of their own (hiding the branch they name must hide it).
            if reference.kind() == Some(git2::ReferenceType::Symbolic) {
                continue;
            }
            let (Ok(name), Ok(commit)) = (reference.name(), reference.peel_to_commit()) else {
                // A tag of a tree or a blob: no commit, no tip.
                continue;
            };
            if let Ok(id) = to_domain_oid(commit.id()) {
                refs.push((name.to_string(), id));
            }
        }
        refs[family_start..].sort_by(|a, b| a.0.cmp(&b.0));
    }
    let head = git_repo
        .head()
        .ok()
        .and_then(|h| h.peel_to_commit().ok())
        .and_then(|c| to_domain_oid(c.id()).ok());
    Ok(gitpoulpi_core::domain::visible_tips(filter, &refs, head))
}

pub fn log(repo: &RepoRef, opts: &LogOptions) -> Result<CommitGraph> {
    let git_repo = open(repo)?;
    // `log.use_mailmap`: the same files `git log --format=%aN` reads.
    let mailmap = opts.use_mailmap.then(|| load_mailmap(&git_repo));
    // The quick first page a client shows while it waits for this walk (`LogOptions::provisional`):
    // a walk by date, which streams, and nothing of it is kept.
    if quick_page(repo, &git_repo, opts) {
        return provisional_page(&git_repo, opts, mailmap.as_ref());
    }
    // The same walk asked before (another page, another limit): its kept order (`walk_cache`), keyed
    // on the commits the walk starts from.
    let pushes = walk_cache::cacheable(opts)
        .then(|| graph_walk::pushes(&git_repo, opts))
        .flatten();
    let key = pushes
        .as_ref()
        .and_then(|p| walk_cache::key(&repo.root, &git_repo, opts, p));
    if let Some(order) = key.as_ref().and_then(walk_cache::get) {
        let nodes = walk_cache::page(&order, opts.skip, opts.limit)
            .iter()
            .map(|&oid| commit_node(&git_repo, oid, mailmap.as_ref()))
            .collect::<Result<Vec<_>>>()?;
        return Ok(CommitGraph { nodes });
    }
    if let (Some(key), Some(pushes)) = (key, pushes) {
        let page = |order: &[git2::Oid]| {
            walk_cache::page(order, opts.skip, opts.limit)
                .iter()
                .map(|&oid| commit_node(&git_repo, oid, mailmap.as_ref()))
                .collect::<Result<Vec<_>>>()
        };
        // The walk of the same kind kept from other starts (before a commit, an amend, a
        // fast-forward), continued when that is proven to be this walk.
        if let Some((old_key, old_order, graph)) = walk_cache::take_other_start(&key) {
            if let Some((order, graph)) =
                walk_extend::extend(&git_repo, &old_order, graph, old_key.pushes(), &pushes)
            {
                walk_cache::note_continued();
                let order = std::sync::Arc::new(order);
                walk_cache::put(key, order.clone(), Some(graph));
                return Ok(CommitGraph {
                    nodes: page(&order)?,
                });
            }
        }
        if let Some(walked) = full_order(&git_repo, opts, pushes) {
            let order = std::sync::Arc::new(walked.order);
            walk_cache::put(key, order.clone(), walked.graph);
            return Ok(CommitGraph {
                nodes: page(&order)?,
            });
        }
    }
    walk_page(&git_repo, opts, mailmap.as_ref())
}

/// The order of the exact walk: libgit2's date + topological sort.
const EXACT_SORT: git2::Sort = git2::Sort::TIME.union(git2::Sort::TOPOLOGICAL);

/// Whether `opts` asks for a provisional page and this read can give one: the first page of an all-refs
/// walk with no path filter, where parents are not rewritten (`LogOptions::provisional`).
fn quick_page(repo: &RepoRef, git_repo: &git2::Repository, opts: &LogOptions) -> bool {
    opts.provisional
        && opts.all_refs
        && opts.skip == 0
        && opts.paths.is_empty()
        && !git_repo.is_shallow()
        && !gitpoulpi_core::paths::parents_rewritten(&repo.root)
}

/// The provisional page: libgit2's walk by commit date alone, which hands out a commit as soon as it
/// is the newest of those reached (no commit-graph file, no whole-history sort), then put in an order
/// where no loaded parent comes before a loaded child (`provisional_order`). Not the exact order.
fn provisional_page(
    git_repo: &git2::Repository,
    opts: &LogOptions,
    mailmap: Option<&gitpoulpi_core::domain::rewrite::Mailmap>,
) -> Result<CommitGraph> {
    // libgit2's own revwalk parses every commit the tips reach before it gives the first one, whatever
    // the sort (measured: no faster than the exact walk on 400,000 commits), so the walk by date is
    // done here: a queue of the commits reached, newest first, each one's parents queued when it is
    // taken, which is what `git log` does and reads only the commits it gives.
    let Some(tips) = graph_walk::pushes(git_repo, opts) else {
        return Ok(CommitGraph::default());
    };
    // Several refs often sit on one commit: queued once, or the page would hold it twice.
    let mut seen = std::collections::HashSet::new();
    let mut queue = std::collections::BinaryHeap::new();
    let mut next = 0u64;
    let mut queue_up =
        |queue: &mut std::collections::BinaryHeap<_>, oid: git2::Oid| -> Result<()> {
            let time = git_repo.find_commit(oid).map_err(map_err)?.time().seconds();
            // Newest first; of equal dates, the one reached first.
            queue.push((time, std::cmp::Reverse(next), oid));
            next += 1;
            Ok(())
        };
    for tip in tips {
        if seen.insert(tip) {
            queue_up(&mut queue, tip)?;
        }
    }
    let mut nodes = Vec::new();
    while let Some((_, _, oid)) = queue.pop() {
        if opts.limit.is_some_and(|limit| nodes.len() as u32 >= limit) {
            break;
        }
        let commit = git_repo.find_commit(oid).map_err(map_err)?;
        for parent in commit.parent_ids() {
            if seen.insert(parent) {
                queue_up(&mut queue, parent)?;
            }
        }
        nodes.push(commit_node(git_repo, oid, mailmap)?);
    }
    Ok(CommitGraph {
        nodes: gitpoulpi_core::domain::provisional_order(nodes),
    })
}

/// The revwalk [`log`] runs, its tips pushed and its order set (`sorting`); `None` for the valid, empty
/// walks (no revwalk, an unborn branch).
fn prepared_walk<'r>(
    git_repo: &'r git2::Repository,
    opts: &LogOptions,
    sorting: git2::Sort,
) -> Result<Option<git2::Revwalk<'r>>> {
    let mut revwalk = match git_repo.revwalk() {
        Ok(w) => w,
        Err(_) => return Ok(None),
    };
    let pushed = if opts.all_refs {
        // The three ref families the UI draws, named explicitly: not
        // `push_glob("*")`, which would include GitPoulpi's remote-tag mirror
        // (`refs/gitpoulpi/remote-tags/...`), bookkeeping that must never put
        // a line in the commit graph. The system-git backend says
        // `--branches --tags --remotes` for the same reason.
        push_all_refs(git_repo, &mut revwalk, &opts.hidden)
    } else {
        match &opts.start_ref {
            // A ref name, else any revision git parses (a commit id): the
            // system-git backend takes both, and so must this one.
            Some(start) => revwalk.push_ref(start).or_else(|_| {
                git_repo
                    .revparse_single(start)
                    .and_then(|object| revwalk.push(object.id()))
            }),
            None => revwalk.push_head(),
        }
    };
    if pushed.is_err() {
        // unborn branch (no commits yet) -- a valid, empty state.
        return Ok(None);
    }
    // TIME alone is reverse-chronological and does NOT guarantee a
    // commit's parents are walked after it; with diverged branches a parent
    // could surface before a child and corrupt the TUI's one-row-per-commit
    // lane bookkeeping in `build_graph_lines` (it assumes parents appear
    // later in `nodes`). TOPOLOGICAL enforces "children before parents";
    // with TIME it is the git2 equivalent of `git log --graph --date-order`.
    revwalk.set_sorting(sorting).map_err(map_err)?;
    Ok(Some(revwalk))
}

/// Every commit of the walk, in its order, for [`walk_cache`]; `None` when the walk is empty or any step
/// of it fails (then [`walk_page`] runs it as it always did, errors included). Walked by `graph_walk`
/// (libgit2's order, from the commit-graph file or else commit by commit), which also gives what
/// continuing the walk needs; libgit2's own walk where that one cannot answer (shallow, grafts).
fn full_order(
    git_repo: &git2::Repository,
    opts: &LogOptions,
    pushes: Vec<git2::Oid>,
) -> Option<graph_walk::Walked> {
    walk_cache::note_full_walk();
    if let Some(walked) = graph_walk::walk(git_repo, pushes, true) {
        return Some(walked);
    }
    let revwalk = prepared_walk(git_repo, opts, EXACT_SORT).ok()??;
    let order = revwalk.collect::<std::result::Result<Vec<_>, _>>().ok()?;
    Some(graph_walk::Walked { order, graph: None })
}

/// One page of the walk, walked from the top (what [`log`] did for every page before [`walk_cache`]).
fn walk_page(
    git_repo: &git2::Repository,
    opts: &LogOptions,
    mailmap: Option<&gitpoulpi_core::domain::rewrite::Mailmap>,
) -> Result<CommitGraph> {
    walk_cache::note_full_walk();
    let Some(revwalk) = prepared_walk(git_repo, opts, EXACT_SORT)? else {
        // No revwalk, or an unborn branch (no commits yet): a valid, empty state.
        return Ok(CommitGraph::default());
    };
    let mut nodes = Vec::new();
    // `skip` is applied to the *walk*, before `limit`, so page `n` is the
    // same slice of the same ordering the unpaged walk would produce (see
    // `check_log_skip_pages_history`). libgit2 has no `--skip`, so oids are
    // skipped without being turned into a `Commit`: one revwalk step per
    // skipped commit and nothing more.
    let mut to_skip = opts.skip;
    for oid in revwalk {
        if to_skip > 0 {
            to_skip -= 1;
            continue;
        }
        if let Some(limit) = opts.limit {
            if nodes.len() as u32 >= limit {
                break;
            }
        }
        let oid = oid.map_err(map_err)?;
        nodes.push(commit_node(git_repo, oid, mailmap)?);
    }

    Ok(CommitGraph { nodes })
}

/// One commit as [`log`] gives it (`mailmap`: `log.use_mailmap`'s map).
fn commit_node(
    git_repo: &git2::Repository,
    oid: git2::Oid,
    mailmap: Option<&gitpoulpi_core::domain::rewrite::Mailmap>,
) -> Result<CommitNode> {
    let commit = git_repo.find_commit(oid).map_err(map_err)?;
    let author = commit.author();
    // Display text follows git: the commit's `encoding` header, else
    // valid UTF-8, else the fallback encoding (`git.default_encoding`).
    let header = commit.message_encoding().ok().flatten();
    let message_bytes = commit.message_bytes();
    let decoded = decode_commit_text(message_bytes, header);
    let summary = match (&decoded, header) {
        (std::borrow::Cow::Borrowed(_), None) => commit
            .summary()
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_string(),
        _ => commit_summary(&decoded),
    };
    let message = decoded.trim_end().to_string();
    let mut author_name = decode_commit_text(author.name_bytes(), header).into_owned();
    let mut author_email = author.email().unwrap_or_default().to_string();
    if let Some(map) = mailmap.filter(|m| !m.is_empty()) {
        let shown = map.resolve(&gitpoulpi_core::domain::rewrite::Ident::new(
            &author_name,
            &author_email,
        ));
        author_name = shown.name;
        author_email = shown.email;
    }
    let parents = commit
        .parent_ids()
        .map(to_domain_oid)
        .collect::<Result<Vec<_>>>()?;
    let timestamp = commit.author().when().seconds();
    Ok(CommitNode {
        id: to_domain_oid(oid)?,
        parents,
        summary,
        // git2's message() keeps the trailing newline git normalizes
        // onto stored messages; trimmed to match SystemGitBackend's `%B`
        // parsing (see cli-backend's log.rs).
        message,
        author_name,
        author_email,
        // The author date, as SystemGitBackend's `%at` (a rebased or
        // amended commit keeps it; the committer date is "now").
        timestamp,
        refs: Vec::new(),
    })
}

/// See `GitBackend::commit_nodes`: each id looked up, nothing walked.
pub fn commit_nodes(repo: &RepoRef, ids: &[Oid], use_mailmap: bool) -> Result<Vec<CommitNode>> {
    let git_repo = open(repo)?;
    let mailmap = use_mailmap.then(|| load_mailmap(&git_repo));
    ids.iter()
        .map(|id| commit_node(&git_repo, to_git2_oid(*id)?, mailmap.as_ref()))
        .collect()
}

struct DiffBuilder<'r> {
    files: Vec<FileDiff>,
    /// For a renamed file's similarity (libgit2 does not expose its own).
    repo: &'r git2::Repository,
}

impl<'r> DiffBuilder<'r> {
    fn new(repo: &'r git2::Repository) -> Self {
        DiffBuilder {
            files: Vec::new(),
            repo,
        }
    }

    /// A renamed or copied file's similarity in percent: 100 for the same
    /// object, else the shared measure over the two sides' bytes.
    fn rename_similarity(&self, delta: &git2::DiffDelta) -> Option<u8> {
        let (old, new) = (delta.old_file(), delta.new_file());
        if !new.id().is_zero() && old.id() == new.id() {
            return Some(100);
        }
        let old_bytes = self.repo.find_blob(old.id()).ok()?.content().to_vec();
        let new_bytes = if new.id().is_zero() {
            std::fs::read(self.repo.workdir()?.join(new.path()?)).ok()?
        } else {
            self.repo.find_blob(new.id()).ok()?.content().to_vec()
        };
        Some(gitpoulpi_core::domain::rename_similarity(
            &old_bytes, &new_bytes,
        ))
    }

    fn on_file(&mut self, delta: git2::DiffDelta) {
        let path = delta
            .new_file()
            .path()
            .or_else(|| delta.old_file().path())
            .map(PathBuf::from)
            .unwrap_or_default();
        let status = match delta.status() {
            git2::Delta::Added => FileStatus::Added,
            git2::Delta::Deleted => FileStatus::Deleted,
            git2::Delta::Renamed | git2::Delta::Copied => FileStatus::Renamed,
            _ => FileStatus::Modified,
        };
        let renamed = matches!(delta.status(), git2::Delta::Renamed | git2::Delta::Copied);
        let renamed_from = renamed
            .then(|| delta.old_file().path().map(PathBuf::from))
            .flatten();
        let similarity = renamed.then(|| self.rename_similarity(&delta)).flatten();
        self.files.push(FileDiff {
            renamed_from,
            similarity,
            path,
            status,
            hunks: Vec::new(),
        });
    }

    fn on_hunk(&mut self, hunk: git2::DiffHunk) {
        if let Some(file) = self.files.last_mut() {
            file.hunks.push(Hunk {
                id: HunkId(file.hunks.len() as u32),
                old_start: hunk.old_start(),
                old_lines: hunk.old_lines(),
                new_start: hunk.new_start(),
                new_lines: hunk.new_lines(),
                lines: Vec::new(),
            });
        }
    }

    fn on_line(&mut self, line: git2::DiffLine) {
        let origin = match line.origin() {
            '+' => LineOrigin::Add,
            '-' => LineOrigin::Delete,
            ' ' => LineOrigin::Context,
            _ => return,
        };
        let content = gitpoulpi_core::domain::decode_text_lossy(line.content())
            .trim_end_matches(['\r', '\n'])
            .to_string();
        if let Some(file) = self.files.last_mut() {
            if let Some(hunk) = file.hunks.last_mut() {
                hunk.lines.push(DiffLine {
                    origin,
                    content,
                    staged: false,
                });
            }
        }
    }
}

fn build_file_diffs(git_repo: &git2::Repository, diff: &git2::Diff) -> Result<Vec<FileDiff>> {
    let builder = RefCell::new(DiffBuilder::new(git_repo));
    diff.foreach(
        &mut |delta, _progress| {
            builder.borrow_mut().on_file(delta);
            true
        },
        None,
        Some(&mut |_delta, hunk| {
            builder.borrow_mut().on_hunk(hunk);
            true
        }),
        Some(&mut |_delta, _hunk, line| {
            builder.borrow_mut().on_line(line);
            true
        }),
    )
    .map_err(map_err)?;
    Ok(builder.into_inner().files)
}

pub fn diff(repo: &RepoRef, target: DiffTarget) -> Result<Vec<FileDiff>> {
    let git_repo = open(repo)?;
    let diff = git_diff(&git_repo, target, None)?;
    build_file_diffs(&git_repo, &diff)
}

/// `diff` restricted to literal `paths`: libgit2 pathspecs
/// with matching disabled, so `*` and `[` in a name mean themselves.
pub fn diff_paths(repo: &RepoRef, target: DiffTarget, paths: &[PathBuf]) -> Result<Vec<FileDiff>> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    // Between two commits the answer is the objects' alone: the kept repository serves it (a step through a
    // file's history asks for one such diff per step).
    let by_objects = matches!(
        target,
        DiffTarget::CommitVsParent(_) | DiffTarget::CommitRange(..) | DiffTarget::CommitSpan(..)
    );
    let read = |git_repo: &git2::Repository| {
        let diff = git_diff(git_repo, target.clone(), Some(paths))?;
        build_file_diffs(git_repo, &diff)
    };
    if by_objects {
        crate::repo::with_kept(repo, read)
    } else {
        read(&open(repo)?)
    }
}

/// `diff`'s file list without the hunks.
///
/// The same `git2::Diff`, built by the same `git_diff`, walked with the
/// same `DiffBuilder::on_file`, with only the patch generation skipped:
/// listing deltas compares two trees, while `foreach` with hunk and line
/// callbacks reads and diffs every changed blob (99% of a commit's diff
/// time).
pub fn diff_files(repo: &RepoRef, target: DiffTarget) -> Result<DiffFileList> {
    let git_repo = open(repo)?;
    let diff = git_diff(&git_repo, target, None)?;
    let mut builder = DiffBuilder::new(&git_repo);
    for delta in diff.deltas() {
        builder.on_file(delta);
    }
    Ok(DiffFileList {
        files: builder.files,
        hunks_included: false,
    })
}

/// `GitBackend::commit_stats`: each commit's tree against its first
/// parent's, through libgit2's own diff statistics (no rename detection,
/// binary files count no lines).
pub fn commit_stats(repo: &RepoRef, ids: &[Oid]) -> Result<Vec<CommitStat>> {
    let git_repo = open(repo)?;
    let mut opts = git2::DiffOptions::new();
    ids.iter()
        .map(|&id| {
            let commit = git_repo.find_commit(to_git2_oid(id)?).map_err(map_err)?;
            let new_tree = commit.tree().map_err(map_err)?;
            let old_tree = commit.parent(0).ok().and_then(|p| p.tree().ok());
            let stats = git_repo
                .diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(&mut opts))
                .map_err(map_err)?
                .stats()
                .map_err(map_err)?;
            Ok(CommitStat {
                id,
                files: stats.files_changed() as u32,
                insertions: stats.insertions() as u32,
                deletions: stats.deletions() as u32,
            })
        })
        .collect()
}

fn git_diff<'r>(
    git_repo: &'r git2::Repository,
    target: DiffTarget,
    paths: Option<&[PathBuf]>,
) -> Result<git2::Diff<'r>> {
    let mut opts = git2::DiffOptions::new();
    // A diff only compares: it never writes the index (libgit2 2.0 refreshes it by default), which
    // would look like a change to everything that watches the repository.
    opts.context_lines(3).update_index(false);
    if let Some(paths) = paths {
        opts.disable_pathspec_match(true);
        for p in paths {
            opts.pathspec(p.to_string_lossy().replace('\\', "/"))
                .map_err(map_err)?;
        }
    }

    let diff = match target {
        DiffTarget::WorkingTreeVsIndex => git_repo
            .diff_index_to_workdir(None, Some(&mut opts))
            .map_err(map_err)?,
        DiffTarget::IndexVsHead => {
            let head_tree = git_repo.head().ok().and_then(|h| h.peel_to_tree().ok());
            git_repo
                .diff_tree_to_index(head_tree.as_ref(), None, Some(&mut opts))
                .map_err(map_err)?
        }
        DiffTarget::CommitVsParent(oid) => {
            let git2_oid = crate::repo::to_git2_oid(oid)?;
            let commit = git_repo.find_commit(git2_oid).map_err(map_err)?;
            let new_tree = commit.tree().map_err(map_err)?;
            let old_tree = commit.parent(0).ok().and_then(|p| p.tree().ok());
            git_repo
                .diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(&mut opts))
                .map_err(map_err)?
        }
        DiffTarget::CommitRange(from, to) => {
            let from_tree = git_repo
                .find_commit(crate::repo::to_git2_oid(from)?)
                .map_err(map_err)?
                .tree()
                .map_err(map_err)?;
            let to_tree = git_repo
                .find_commit(crate::repo::to_git2_oid(to)?)
                .map_err(map_err)?
                .tree()
                .map_err(map_err)?;
            git_repo
                .diff_tree_to_tree(Some(&from_tree), Some(&to_tree), Some(&mut opts))
                .map_err(map_err)?
        }
        DiffTarget::CommitVsWorkingTree(oid) => {
            let tree = git_repo
                .find_commit(crate::repo::to_git2_oid(oid)?)
                .map_err(map_err)?
                .tree()
                .map_err(map_err)?;
            // Staged and unstaged edits of tracked files, like
            // `git diff <commit>`.
            git_repo
                .diff_tree_to_workdir_with_index(Some(&tree), Some(&mut opts))
                .map_err(map_err)?
        }
        DiffTarget::CommitSpan(oldest, newest) => {
            let oldest = git_repo
                .find_commit(crate::repo::to_git2_oid(oldest)?)
                .map_err(map_err)?;
            let from_tree = oldest.parent(0).ok().and_then(|p| p.tree().ok());
            let to_tree = git_repo
                .find_commit(crate::repo::to_git2_oid(newest)?)
                .map_err(map_err)?
                .tree()
                .map_err(map_err)?;
            git_repo
                .diff_tree_to_tree(from_tree.as_ref(), Some(&to_tree), Some(&mut opts))
                .map_err(map_err)?
        }
    };
    let mut diff = diff;
    // A rename is one file (from 50% similarity), as `git diff -M`.
    let mut find = git2::DiffFindOptions::new();
    find.renames(true).rename_limit(1000);
    diff.find_similar(Some(&mut find)).map_err(map_err)?;
    Ok(diff)
}
