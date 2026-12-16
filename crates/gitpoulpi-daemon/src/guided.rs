//! Refusals with proposed actions (`gitpoulpi_core::domain::guided`): the
//! checks that turn "git would refuse this" (or "this would lose work")
//! into an `Error::Guided` naming the case, before anything runs.
//!
//! Every check here answers a request git itself would refuse, or one the
//! caller asked to be guarded (`unmerged: "refuse"` on a branch delete), so
//! no request that worked before is refused now. Nothing is changed by a
//! refusal; the proposed actions are ordinary requests with their own undo
//! entries.
//!
//! Checks that cost a git spawn run only after git refused (`after`), so a
//! request that succeeds spends nothing more (`tests/spawn_budget.rs`).
//!
//! * `BranchDelete`: the checked-out branch (git refuses it) is
//!   `DeleteCheckedOut`. `check: true` deletes nothing and answers how many
//!   commits the delete would lose (`{commits, upstream}`); `unmerged:
//!   "refuse"` refuses a delete that loses commits (`DeleteUnmerged`).
//! * `TagCreate` of an existing tag: `TagExists`.
//! * `Checkout` of a branch another worktree has: `WorktreeElsewhere`; any
//!   checkout while a merge, rebase, cherry-pick or revert is stopped
//!   (checked before, from files): `OperationInProgress`.
//! * `BranchCreateTracking` onto a local name that tracks something else:
//!   `LocalNameTaken`.
//! * `Pull` on a detached HEAD (`DetachedHead`) or with no remote
//!   (`NoRemote`).
//! * `IndexLockRemove` with `if_idle: true`: removes the lock whatever its
//!   age once no git process runs on the repository.
//! * After a failure that names `index.lock`: `StaleIndexLock` when no git
//!   process runs on the repository (else git's error stands).

use gitpoulpi_core::domain::guided::Guidance;
use gitpoulpi_core::domain::{
    CheckoutTarget, FileStatus, OperationKind, OperationState, Ref, RefKind, RepoRef,
};
use gitpoulpi_core::{FailureKind, GitBackend};
use gitpoulpi_ipc::Request;
use serde_json::{json, Value};

use crate::dispatch::{err_kind, ok, repo_ref, Dispatched};

pub(crate) fn refuse(request: &Request, guidance: Guidance) -> Dispatched {
    let error = gitpoulpi_core::Error::Guided(guidance);
    err_kind(request.id, error.to_string(), false, error.typed())
}

fn text<'a>(request: &'a Request, key: &str) -> Option<&'a str> {
    request.args.get(key).and_then(Value::as_str)
}

fn head_branch(refs: &[Ref]) -> Option<&Ref> {
    refs.iter()
        .find(|r| r.is_head && matches!(r.kind, RefKind::LocalBranch { .. }))
}

fn local<'a>(refs: &'a [Ref], branch: &str) -> Option<&'a Ref> {
    refs.iter()
        .find(|r| matches!(&r.kind, RefKind::LocalBranch { name } if name == branch))
}

fn remote_tracking<'a>(refs: &'a [Ref], display: &str) -> Option<&'a Ref> {
    refs.iter().find(
        |r| matches!(&r.kind, RefKind::RemoteBranch { remote, name } if format!("{remote}/{name}") == display),
    )
}

/// The word for the operation `state` stands for.
pub(crate) fn in_progress_word(state: &OperationState) -> &'static str {
    match state {
        OperationState::Merge { .. } => "merge",
        OperationState::CherryPick { .. } => "cherry-pick",
        OperationState::Revert { .. } => "revert",
        OperationState::Rebase(_) => "rebase",
        OperationState::Am { .. } => "am",
    }
}

/// The branch to check out before deleting `except`: `main`, `master`,
/// `trunk` or `develop` when there is one, else `None` (the frontend lists
/// the other branches).
fn switch_target(refs: &[Ref], except: &str) -> Option<String> {
    ["main", "master", "trunk", "develop"]
        .into_iter()
        .find(|d| *d != except && local(refs, d).is_some())
        .map(str::to_string)
}

/// What deleting a branch would lose (`unmerged`).
pub(crate) struct Unmerged {
    /// The commits in neither HEAD nor the upstream (at most).
    pub(crate) commits: u32,
    pub(crate) upstream: Option<String>,
    /// What the branch is merged into when nothing is lost: HEAD's branch
    /// (`HEAD` when detached), else the upstream.
    pub(crate) merged_into: Option<String>,
}

/// How many commits deleting `branch` would lose: none when its tip is in
/// HEAD or in its upstream, else the smaller of "ahead of HEAD" and "ahead
/// of the upstream" (the commits found in neither are at most that many).
pub(crate) fn unmerged(
    backend: &dyn GitBackend,
    repo: &RepoRef,
    refs: &[Ref],
    branch: &Ref,
) -> gitpoulpi_core::Result<Unmerged> {
    let upstream = branch.upstream.clone();
    let head_name = || {
        head_branch(refs)
            .and_then(|r| match &r.kind {
                RefKind::LocalBranch { name } => Some(name.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "HEAD".to_string())
    };
    let mut counts: Vec<(u32, String)> = Vec::new();
    if let Some(head) = refs.iter().find(|r| r.is_head) {
        counts.push((
            backend.ahead_behind(repo, branch.target, head.target)?.0,
            head_name(),
        ));
    } else if let Some(head) = backend
        .resolve(repo, "HEAD")
        .ok()
        .filter(|h| *h != branch.target)
    {
        counts.push((
            backend.ahead_behind(repo, branch.target, head)?.0,
            head_name(),
        ));
    } else {
        counts.push((0, head_name()));
    }
    if let Some(up) = upstream.as_deref().and_then(|u| remote_tracking(refs, u)) {
        counts.push((
            backend.ahead_behind(repo, branch.target, up.target)?.0,
            upstream.clone().unwrap_or_default(),
        ));
    }
    let commits = counts.iter().map(|(n, _)| *n).min().unwrap_or(0);
    let merged_into = counts
        .into_iter()
        .find(|(n, _)| *n == 0)
        .map(|(_, into)| into);
    Ok(Unmerged {
        commits,
        upstream,
        merged_into,
    })
}

/// Checks `request` before it runs: `Some` answers it (a refusal, or the
/// answer of a check that changes nothing). Only checks that spawn nothing
/// run on every request; the others run when asked for (`check`,
/// `unmerged`) or after git refused (`after`).
pub fn before(backend: &dyn GitBackend, request: &Request) -> Option<Dispatched> {
    let repo = repo_ref(request).ok()?;
    match request.command {
        OperationKind::BranchDelete => {
            let check = request.args.get("check").and_then(Value::as_bool) == Some(true);
            let guard = text(request, "unmerged") == Some("refuse");
            if !check && !guard {
                return None;
            }
            let name = text(request, "name")?;
            let refs = backend.refs(&repo).ok()?;
            let branch = local(&refs, name)?;
            if branch.is_head {
                return Some(refuse(request, checked_out(&refs, name)));
            }
            let Unmerged {
                commits,
                upstream,
                merged_into,
            } = match unmerged(backend, &repo, &refs, branch) {
                Ok(found) => found,
                Err(e) => return Some(err_kind(request.id, e.to_string(), false, e.typed())),
            };
            if check {
                return Some(ok(
                    request.id,
                    json!({ "commits": commits, "upstream": upstream, "merged_into": merged_into }),
                    false,
                ));
            }
            (commits > 0).then(|| {
                refuse(
                    request,
                    Guidance::DeleteUnmerged {
                        branch: name.to_string(),
                        commits,
                        upstream,
                        worktree: None,
                    },
                )
            })
        }
        // `reset --hard` asked to be guarded: refused while tracked files
        // have changes it would discard (untracked files are not touched).
        OperationKind::Reset if text(request, "dirty") == Some("refuse") => {
            let target = request
                .args
                .get("target")
                .and_then(|v| serde_json::from_value(v.clone()).ok())?;
            let tree = backend.status(&repo).ok()?;
            let tracked = |s: &Option<FileStatus>| s.is_some_and(|s| s != FileStatus::Untracked);
            tree.files
                .iter()
                .any(|f| tracked(&f.index) || tracked(&f.worktree))
                .then(|| refuse(request, Guidance::ResetHardDirty { target }))
        }
        // Read from files: no spawn.
        OperationKind::Checkout => match backend.operation_state(&repo) {
            Ok(Some(state)) => Some(refuse(
                request,
                Guidance::OperationInProgress {
                    in_progress: in_progress_word(&state).to_string(),
                    operation: "checkout".into(),
                },
            )),
            _ => None,
        },
        OperationKind::IndexLockRemove
            if request.args.get("if_idle").and_then(Value::as_bool) == Some(true) =>
        {
            Some(remove_idle_lock(backend, &repo, request))
        }
        _ => None,
    }
}

fn checked_out(refs: &[Ref], name: &str) -> Guidance {
    Guidance::DeleteCheckedOut {
        branch: name.to_string(),
        switch_to: switch_target(refs, name),
    }
}

/// What git's refusal of `request` was, as a guided case, if it is one.
/// Runs only after a failure, so the success path spawns nothing more.
/// `said` is the failure's text, lowercased: a checkout blocked by local
/// changes (the auto-stash's case) lists no worktrees.
fn refused_case(
    backend: &dyn GitBackend,
    repo: &RepoRef,
    request: &Request,
    said: &str,
) -> Option<Guidance> {
    match request.command {
        OperationKind::BranchDelete => {
            let name = text(request, "name")?;
            let refs = backend.refs(repo).ok()?;
            local(&refs, name)
                .filter(|b| b.is_head)
                .map(|_| checked_out(&refs, name))
        }
        OperationKind::TagCreate => {
            let name = text(request, "name")?;
            let at = request
                .args
                .get("at")
                .and_then(|v| serde_json::from_value(v.clone()).ok())?;
            let refs = backend.refs(repo).ok()?;
            refs.iter()
                .any(|r| matches!(&r.kind, RefKind::Tag { name: n } if n == name))
                .then(|| Guidance::TagExists {
                    name: name.to_string(),
                    target: at,
                })
        }
        OperationKind::Checkout if said.contains("worktree") || said.contains("checked out") => {
            let target: CheckoutTarget = request
                .args
                .get("target")
                .and_then(|v| serde_json::from_value(v.clone()).ok())?;
            let CheckoutTarget::Branch(branch) = target else {
                return None;
            };
            worktree_elsewhere(backend, repo, &branch)
                .map(|path| Guidance::WorktreeElsewhere { branch, path })
        }
        OperationKind::BranchCreateTracking => {
            let local_name = text(request, "local_name")?;
            let upstream = text(request, "upstream")?;
            let refs = backend.refs(repo).ok()?;
            let existing = local(&refs, local_name)?;
            (existing.upstream.as_deref() != Some(upstream)).then(|| Guidance::LocalNameTaken {
                remote_branch: upstream.to_string(),
                local: local_name.to_string(),
            })
        }
        OperationKind::Pull | OperationKind::Push => {
            let operation = if request.command == OperationKind::Pull {
                "pull"
            } else {
                "push"
            };
            if backend.remotes(repo).is_ok_and(|r| r.is_empty()) {
                return Some(Guidance::NoRemote {
                    operation: operation.into(),
                });
            }
            let refs = backend.refs(repo).ok()?;
            // An unborn branch has no ref yet: not detached.
            let detached = head_branch(&refs).is_none()
                && !refs.is_empty()
                && backend.resolve(repo, "HEAD").is_ok();
            detached.then(|| Guidance::DetachedHead {
                operation: operation.into(),
            })
        }
        _ => None,
    }
}

/// The folder of another worktree that has `branch` checked out.
fn worktree_elsewhere(
    backend: &dyn GitBackend,
    repo: &RepoRef,
    branch: &str,
) -> Option<std::path::PathBuf> {
    let here = std::fs::canonicalize(&repo.root).unwrap_or_else(|_| repo.root.clone());
    backend
        .worktrees(repo)
        .ok()?
        .into_iter()
        .find(|w| {
            w.branch.as_deref() == Some(branch)
                && std::fs::canonicalize(&w.path).unwrap_or_else(|_| w.path.clone()) != here
        })
        .map(|w| w.path)
}

/// Removes `index.lock` when no git process runs on the repository. Not
/// journaled: a lock file holds nothing to put back.
fn remove_idle_lock(backend: &dyn GitBackend, repo: &RepoRef, request: &Request) -> Dispatched {
    let lock = match backend.index_lock(repo) {
        Ok(Some(lock)) => lock,
        Ok(None) => return ok(request.id, Value::Null, false),
        Err(e) => return err_kind(request.id, e.to_string(), false, e.typed()),
    };
    if git_running(&repo.root) {
        return err_kind(
            request.id,
            "a git process is still running on this repository: index.lock stays".into(),
            false,
            None,
        );
    }
    match std::fs::remove_file(&lock.path) {
        Ok(()) => ok(request.id, Value::Null, true),
        Err(e) => err_kind(request.id, e.to_string(), false, None),
    }
}

/// After the operation ran: a failure that names `index.lock` (another
/// git left it, or crashed) becomes `StaleIndexLock` when the lock is there
/// and no git process runs on the repository.
pub fn after(backend: &dyn GitBackend, request: &Request, dispatched: &mut Dispatched) {
    let Err(failure) = &dispatched.response.result else {
        return;
    };
    // A typed refusal (a rejected push, local changes in the way...) is
    // already precise, and the frontends answer it themselves.
    if failure.kind.is_some() {
        return;
    }
    let Ok(repo) = repo_ref(request) else {
        return;
    };
    let said = format!(
        "{} {}",
        failure.message,
        failure
            .detail
            .as_ref()
            .map(|d| d.stderr.as_str())
            .unwrap_or_default()
    )
    .to_lowercase();
    if let Some(guidance) = refused_case(backend, &repo, request, &said) {
        let error = gitpoulpi_core::Error::Guided(guidance);
        if let Err(failure) = &mut dispatched.response.result {
            failure.message = error.to_string();
            failure.kind = error.typed();
        }
        return;
    }
    let stderr = failure
        .detail
        .as_ref()
        .map(|d| d.stderr.as_str())
        .unwrap_or_default();
    if FailureKind::classify(&format!("{} {stderr}", failure.message)) != FailureKind::LockExists {
        return;
    }
    if !matches!(backend.index_lock(&repo), Ok(Some(_))) || git_running(&repo.root) {
        return;
    }
    let error = gitpoulpi_core::Error::Guided(Guidance::StaleIndexLock);
    if let Err(failure) = &mut dispatched.response.result {
        failure.message = error.to_string();
        failure.kind = error.typed();
    }
}

/// Whether a git process runs on the repository at `root`.
///
/// Linux: a `git` process whose working folder is inside `root`. Elsewhere
/// the working folder of another process cannot be read cheaply, so any
/// running `git` counts (the lock then stays: the safe side).
pub fn git_running(root: &std::path::Path) -> bool {
    if let Ok(value) = std::env::var("GITPOULPI_TEST_GIT_RUNNING") {
        return value == "1";
    }
    platform_git_running(root)
}

#[cfg(target_os = "linux")]
fn platform_git_running(root: &std::path::Path) -> bool {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    let me = std::process::id().to_string();
    entries.flatten().any(|entry| {
        let name = entry.file_name();
        let pid = name.to_string_lossy();
        if pid == me || !pid.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        let dir = entry.path();
        let comm = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
        let comm = comm.trim();
        if comm != "git" && !comm.starts_with("git-") {
            return false;
        }
        std::fs::read_link(dir.join("cwd")).is_ok_and(|cwd| cwd.starts_with(&root))
    })
}

#[cfg(windows)]
fn platform_git_running(_root: &std::path::Path) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq git.exe", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        // Cannot tell: the lock stays.
        .map_or(true, |out| {
            String::from_utf8_lossy(&out.stdout)
                .to_ascii_lowercase()
                .contains("git.exe")
        })
}

#[cfg(all(unix, not(target_os = "linux")))]
fn platform_git_running(_root: &std::path::Path) -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "git"])
        .output()
        // Cannot tell: the lock stays.
        .map_or(true, |out| out.status.success())
}
