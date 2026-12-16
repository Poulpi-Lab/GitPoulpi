//! Removing a worktree together with its branch: one `WorktreeRemove`
//! request with `delete_branch: true`, so the terminal UI, the CLI and MCP
//! share one implementation (and one safety rule).
//!
//! The steps are ordinary requests, dispatched in turn:
//!
//! 1. Before anything is removed: the worktree must be on a branch, no other
//!    worktree may have that branch checked out (`WorktreeElsewhere`), and,
//!    unless `unmerged: "force"`, the branch must lose no commit
//!    (`DeleteUnmerged`, with `worktree` set): the branch delete's own check,
//!    so the rule is the Refs menu's (merged into HEAD or its upstream).
//! 2. The plain `WorktreeRemove` (not undoable).
//! 3. The branch delete, journaled exactly as the Refs menu's: Undo brings
//!    the branch back (its tip and its config section); the folder stays
//!    gone. Guarded again unless forced, since a commit made by the removal
//!    (`opts.commit`) leaves the branch unmerged: then the branch is kept
//!    and the answer says why (`branch_kept`).
//!
//! When git let the worktree go but its folder stayed (`WorktreeFolderLeft`),
//! the branch is free, so it is still deleted and the folder's error is the
//! answer (the frontends offer to retry the folder alone).

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::guided::Guidance;
use gitpoulpi_core::domain::{OperationKind, Worktree, WorktreeRemoved};
use gitpoulpi_core::{GitBackend, TypedError};
use gitpoulpi_ipc::Request;
use serde_json::{json, Value};

use crate::dispatch::{err, refuse_unbuilt, repo_ref, Dispatched};

/// Whether `request` asks to delete the worktree's branch too.
fn wanted(request: &Request) -> bool {
    request.command == OperationKind::WorktreeRemove
        && request.args.get("delete_branch").and_then(Value::as_bool) == Some(true)
}

fn forced(request: &Request) -> bool {
    request.args.get("unmerged").and_then(Value::as_str) == Some("force")
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `request` with other arguments, everything else (id, session, repo) kept.
fn step(request: &Request, command: OperationKind, args: Value) -> Request {
    Request {
        command,
        args,
        ..request.clone()
    }
}

/// Answers a `WorktreeRemove` with `delete_branch: true`; `None` for any
/// other request.
pub(crate) fn dispatch(backend: &dyn GitBackend, request: &Request) -> Option<Dispatched> {
    if !wanted(request) {
        return None;
    }
    if let Some(refused) = refuse_unbuilt(request) {
        return Some(refused);
    }
    Some(run(backend, request))
}

fn run(backend: &dyn GitBackend, request: &Request) -> Dispatched {
    let repo = match repo_ref(request) {
        Ok(repo) => repo,
        Err(e) => return err(request.id, e, false),
    };
    let Some(path) = request
        .args
        .get("path")
        .and_then(|v| serde_json::from_value::<PathBuf>(v.clone()).ok())
    else {
        return err(request.id, "missing argument `path`".into(), false);
    };
    let listed: Vec<Worktree> = match backend.worktrees(&repo) {
        Ok(listed) => listed,
        Err(e) => return crate::dispatch::err_kind(request.id, e.to_string(), false, e.typed()),
    };
    let here = canonical(&path);
    let Some(worktree) = listed.iter().find(|w| canonical(&w.path) == here) else {
        return err(
            request.id,
            format!("{} is not a worktree of this repository", path.display()),
            false,
        );
    };
    let Some(branch) = worktree.branch.clone() else {
        return err(
            request.id,
            "the worktree is detached: it has no branch to delete".into(),
            false,
        );
    };
    if let Some(other) = listed
        .iter()
        .find(|w| canonical(&w.path) != here && w.branch.as_deref() == Some(branch.as_str()))
    {
        return crate::guided::refuse(
            request,
            Guidance::WorktreeElsewhere {
                branch,
                path: other.path.clone(),
            },
        );
    }
    let force = forced(request);
    if !force {
        // The branch delete's own check: nothing is removed when the branch
        // would lose commits.
        let check = crate::dispatch::dispatch(
            backend,
            &step(
                request,
                OperationKind::BranchDelete,
                json!({ "name": branch, "check": true }),
            ),
        );
        match &check.response.result {
            Ok(answer) => {
                let commits = answer.get("commits").and_then(Value::as_u64).unwrap_or(0);
                if commits > 0 {
                    return crate::guided::refuse(
                        request,
                        Guidance::DeleteUnmerged {
                            branch,
                            commits: commits as u32,
                            upstream: answer
                                .get("upstream")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            worktree: Some(worktree.path.clone()),
                        },
                    );
                }
            }
            Err(_) => return check,
        }
    }

    // The removal itself, as a plain request.
    let mut plain_args = request.args.clone();
    if let Some(map) = plain_args.as_object_mut() {
        map.remove("delete_branch");
        map.remove("unmerged");
    }
    let mut removal = crate::dispatch::dispatch(
        backend,
        &step(request, OperationKind::WorktreeRemove, plain_args),
    );
    let folder_left = matches!(
        &removal.response.result,
        Err(e) if matches!(e.kind, Some(TypedError::WorktreeFolderLeft { .. }))
    );
    if removal.response.result.is_err() && !folder_left {
        return removal;
    }

    // The journaled branch delete, the Refs menu's request.
    let delete_args = if force {
        json!({ "name": branch })
    } else {
        json!({ "name": branch, "unmerged": "refuse" })
    };
    let deleted = crate::dispatch::dispatch(
        backend,
        &step(request, OperationKind::BranchDelete, delete_args),
    );
    if deleted.journal.is_some() {
        removal.journal = deleted.journal.clone();
    }
    removal.mutated |= deleted.mutated;
    if folder_left {
        return removal;
    }
    if let Ok(value) = &mut removal.response.result {
        let mut answer: WorktreeRemoved = match serde_json::from_value(value.clone()) {
            Ok(answer) => answer,
            Err(e) => return err(request.id, e.to_string(), false),
        };
        match &deleted.response.result {
            Ok(_) => answer.deleted_branch = Some(branch),
            Err(e) => answer.branch_kept = Some(e.message.clone()),
        }
        *value = serde_json::to_value(answer).unwrap_or_default();
    }
    removal
}
