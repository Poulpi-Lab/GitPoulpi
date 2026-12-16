//! `gitpoulpi worktree` handlers.

use gitpoulpi_core::domain::{
    OperationKind, Worktree, WorktreeAddOptions, WorktreeCommit, WorktreeRemoveOptions,
    WorktreeRemoved, WorktreeStart,
};
use serde_json::json;

use crate::cli::WorktreeAction;
use crate::client::Session;

use super::*;

pub(super) async fn worktree(
    session: &mut Session,
    action: WorktreeAction,
) -> Result<Emitted, String> {
    match action {
        WorktreeAction::List => {
            let worktrees: Vec<Worktree> =
                session.call(OperationKind::Worktrees, json!({})).await?;
            let human = worktrees
                .iter()
                .map(|w| {
                    format!(
                        "{} {} {}",
                        if w.is_main { "*" } else { " " },
                        w.path.display(),
                        w.branch.as_deref().unwrap_or("(detached)")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(emitted(to_value(&worktrees)?, human))
        }
        WorktreeAction::Changes { path } => {
            let path = absolute(&path)?;
            let changes: Vec<gitpoulpi_core::domain::WorktreeChange> = session
                .call(OperationKind::WorktreeChanges, json!({ "path": path }))
                .await?;
            let human = if changes.is_empty() {
                "clean".to_string()
            } else {
                changes
                    .iter()
                    .map(|c| format!("{} {}", if c.untracked { "?" } else { "M" }, c.path))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            Ok(emitted(to_value(&changes)?, human))
        }
        WorktreeAction::Remove {
            path,
            force,
            commit_message,
            commit_branch,
            stash_message,
            delete_branch,
            force_delete_branch,
        } => {
            let path = absolute(&path)?;
            let opts = WorktreeRemoveOptions {
                force,
                commit: commit_message.map(|message| WorktreeCommit {
                    message,
                    branch: commit_branch,
                }),
                stash: stash_message,
            };
            let mut args = json!({ "path": path, "opts": opts });
            // One request: the daemon checks the branch first (nothing is
            // removed when it would lose commits), removes the worktree,
            // then deletes the branch with the journaled branch delete.
            if delete_branch || force_delete_branch {
                args["delete_branch"] = json!(true);
                args["unmerged"] = json!(if force_delete_branch {
                    "force"
                } else {
                    "refuse"
                });
            }
            let removed: WorktreeRemoved = match session
                .call_typed(OperationKind::WorktreeRemove, args)
                .await?
            {
                Ok(removed) => removed,
                Err(e) => {
                    return match e.kind {
                        Some(gitpoulpi_core::TypedError::Guided(g)) => {
                            Ok(crate::guided::refused(&g))
                        }
                        _ => Err(e.message),
                    }
                }
            };
            let mut human = format!("removed worktree {}", removed.path.display());
            if let Some(b) = &removed.deleted_branch {
                human.push_str(&format!(" and branch {b}"));
            }
            if let Some(why) = &removed.branch_kept {
                human.push_str(&format!("; the branch is kept: {why}"));
            }
            Ok(emitted(to_value(&removed)?, human))
        }
        WorktreeAction::Add {
            path,
            start,
            branch,
        } => {
            let path = absolute(&path)?;
            let refs = all_refs(session).await?;
            let is_local_branch = refs
                .iter()
                .any(|r| matches!(&r.kind, RefKind::LocalBranch { name } if *name == start));
            let start = if is_local_branch {
                WorktreeStart::Branch(start)
            } else {
                WorktreeStart::Commit(resolve(session, &start).await?)
            };
            let opts = WorktreeAddOptions {
                start,
                new_branch: branch,
            };
            let added: Worktree = session
                .call(
                    OperationKind::WorktreeAdd,
                    json!({ "path": path, "opts": opts }),
                )
                .await?;
            let human = format!(
                "added worktree {} ({})",
                added.path.display(),
                added.branch.as_deref().unwrap_or("detached")
            );
            Ok(emitted(to_value(&added)?, human))
        }
    }
}

/// The daemon's working directory is not ours: a relative path is made
/// absolute here, against where the command was typed.
fn absolute(path: &str) -> Result<std::path::PathBuf, String> {
    let path = std::path::Path::new(path);
    Ok(if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| format!("cannot read the current directory: {e}"))?
            .join(path)
    })
}
