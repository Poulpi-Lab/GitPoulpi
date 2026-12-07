//! *Keep as a stash* for a pending auto-stash: stop putting it back and
//! turn it into an ordinary stash the user applies later, as they wish.
//!
//! What the working tree holds of the stash decides what is done:
//!
//! * nothing (the record is `Applied` or `PopFailed`, or a `Conflicted`
//!   pop whose files were discarded since): only the record is cleared;
//!   the working tree is not touched.
//! * a conflicted pop's partial apply (`Conflicted` with changes left on
//!   the stash's paths): those paths, and only those, go back to how the
//!   operation left them (`HEAD`): their unmerged entries are cleared and
//!   their changes discarded. A copy of what they held is kept under
//!   `refs/gitpoulpi-backup/autostash-keep-<time>` first, so edits made
//!   while resolving are never lost; the files are put back from it if a
//!   step fails. Files the stash does not hold are left alone. This case
//!   asks first (`confirmed`).
//!
//! The stash itself is never popped or dropped here: it stays in the
//! list, and the record is cleared last.
//!
//! **Not journaled** (maintainer rule "Undo story"): nothing is lost, the
//! stash entry holds the changes and the backup ref holds what the files
//! held, and an undo entry could not put back the unmerged index stages
//! the conflicted pop left. Applying the stash again recreates that state.

use gitpoulpi_core::domain::{FileStatus, RefUpdate, RepoRef, StageTarget};
use gitpoulpi_core::{GitBackend, TypedError};
use gitpoulpi_ipc::Request;
use gitpoulpi_session::PendingAutoStashState;
use serde_json::{json, Value};

use crate::autostash::{pending_record, reconcile, state_path, write_pending, Reconciled};
use crate::dispatch::{err, err_kind, ok, Dispatched};

/// `OperationKind::AutoStashKeep`.
pub fn keep(backend: &dyn GitBackend, request: &Request) -> Dispatched {
    let repo = match crate::dispatch::repo_ref(request) {
        Ok(r) => r,
        Err(m) => return err(request.id, m, false),
    };
    let mut dispatched = run(backend, request, &repo);
    // The record may have been cleared or rewritten on the way.
    dispatched.pending_auto_stash_changed = true;
    dispatched
}

fn flag(request: &Request, name: &str) -> bool {
    request
        .args
        .get(name)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The stash's paths with a change in the index or the working tree now.
fn dirty_paths(
    backend: &dyn GitBackend,
    repo: &RepoRef,
    pending: &gitpoulpi_session::PendingAutoStash,
) -> Result<Vec<String>, String> {
    let tree = backend
        .status(repo)
        .map_err(|e| format!("cannot read the status: {e}"))?;
    let mut out: Vec<String> = tree
        .files
        .iter()
        .filter(|f| f.index.is_some() || f.worktree.is_some())
        .map(|f| f.path.to_string_lossy().replace('\\', "/"))
        .filter(|p| pending.covers(p))
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

fn run(backend: &dyn GitBackend, request: &Request, repo: &RepoRef) -> Dispatched {
    if let Reconciled::Cleared(was) = reconcile(backend, repo) {
        return err(
            request.id,
            format!(
                "the auto-stash (stash@{{{}}}) is no longer in the stash list; the record was \
                 cleared",
                was.0
            ),
            false,
        );
    }
    let Some(mut pending) = pending_record(repo) else {
        return err(request.id, "there is no pending auto-stash".into(), false);
    };
    if pending.paths.is_empty() {
        if let Some(commit) = pending.stash_commit {
            pending.paths = backend.stash_paths(repo, commit).unwrap_or_default();
        }
    }
    let partial = if pending.state == PendingAutoStashState::Conflicted {
        if pending.paths.is_empty() {
            return err(
                request.id,
                "the files of the pending auto-stash are unknown; apply or drop it instead".into(),
                false,
            );
        }
        match dirty_paths(backend, repo, &pending) {
            Ok(p) => p,
            Err(m) => return err(request.id, m, false),
        }
    } else {
        Vec::new()
    };
    let stash = json!({
        "id": pending.stash_id,
        "commit": pending.stash_commit,
    });

    if partial.is_empty() {
        write_pending(&state_path(repo), None);
        return ok(
            request.id,
            json!({ "stash": stash, "restored": [], "backup": null }),
            false,
        );
    }

    if let Some(op) = crate::journal::git_dir(&repo.root)
        .as_deref()
        .and_then(crate::journal::in_progress)
    {
        return err(
            request.id,
            format!("a {op} is in progress; finish or abort it first"),
            false,
        );
    }
    let backup = format!(
        "refs/gitpoulpi-backup/autostash-keep-{}",
        gitpoulpi_core::time::unix_now()
    );
    let prompt = format!(
        "Keep as a stash: keep a copy of the {n} file(s) the auto-stash put back under {backup}; \
         then put those {n} file(s) back as the operation left them (conflicts cleared, changes \
         discarded); stash@{{{id}}} stays in the stash list.",
        n = partial.len(),
        id = pending.stash_id.0,
    );
    if !flag(request, "confirmed") {
        return err_kind(
            request.id,
            format!("confirmation needed: {prompt}"),
            false,
            Some(TypedError::NeedsConfirmation(prompt)),
        );
    }

    // 1. A copy of what is about to be discarded.
    let taken = backend.snapshot_create(repo, &partial).and_then(|snap| {
        backend.update_refs(
            repo,
            &[RefUpdate::Create {
                name: backup.clone(),
                new: snap.tree,
            }],
            "gitpoulpi: keep auto-stash backup",
        )?;
        Ok(snap)
    });
    let snapshot = match taken {
        Ok(snap) => snap,
        Err(e) => {
            return err(
                request.id,
                format!("could not keep a copy of your files, nothing was changed: {e}"),
                false,
            )
        }
    };
    let put_back = |why: String| -> String {
        match backend.snapshot_restore(repo, snapshot.tree, &partial) {
            Ok(()) => format!("{why}; your files were put back as they were"),
            Err(e) => format!(
                "{why}; putting your files back failed ({e}), they are saved under {backup}"
            ),
        }
    };

    // 2. The index entries of those paths back to HEAD: this also clears the
    // unmerged stages `discard` leaves alone.
    let unmerged = backend.status(repo).is_ok_and(|t| {
        t.files.iter().any(|f| {
            pending.covers(&f.path.to_string_lossy().replace('\\', "/"))
                && (f.index == Some(FileStatus::Conflicted)
                    || f.worktree == Some(FileStatus::Conflicted))
        })
    });
    let staged: Vec<std::path::PathBuf> = partial.iter().map(std::path::PathBuf::from).collect();
    if let Err(e) = backend.unstage(repo, &StageTarget::Files(staged)) {
        let msg = put_back(format!("could not reset the files in the index: {e}"));
        let mut failed = err(request.id, format!("{msg}; the stash is intact"), false);
        failed.mutated = unmerged;
        return failed;
    }
    // 3. Their changes discarded.
    if let Err(e) = backend.discard(repo, &partial) {
        let msg = put_back(format!("could not discard the changes: {e}"));
        let mut failed = err(request.id, format!("{msg}; the stash is intact"), false);
        failed.mutated = true;
        return failed;
    }
    // 4. The stash is an ordinary one now.
    write_pending(&state_path(repo), None);
    ok(
        request.id,
        json!({ "stash": stash, "restored": partial, "backup": backup }),
        true,
    )
}
