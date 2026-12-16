//! Guided refusals: an operation that cannot run as asked, with the safe
//! actions that would get the person where they wanted to go.
//!
//! A refusal used to be a sentence ("cannot delete the checked-out
//! branch"). A [`Guidance`] names the case and its facts, so every frontend
//! can ask a question with the proposed actions plus Cancel (the terminal
//! UI's question menu, the desktop's later), and the CLI and MCP can answer
//! with the commands that do the same (`suggestions`).
//!
//! The daemon sends new refusals as `Error::Guided`. Some older typed
//! refusals already carry the case (a fast-forward-only pull that diverged
//! is `NotFastForward`, an undo during a merge `UndoRefused(InProgress)`):
//! the link and the CLI read those as their case too (`gitpoulpi_link::guided`,
//! `gitpoulpi_commands::guided`), so the daemon's answers stay as they were.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Oid;

/// What was refused, with the facts a question needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", rename_all = "snake_case")]
pub enum Guidance {
    /// Deleting `branch` (always `branch -D`) would lose `commits` commits
    /// that are in neither HEAD nor the branch's upstream.
    DeleteUnmerged {
        branch: String,
        commits: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        upstream: Option<String>,
        /// Set when the delete was asked with the removal of the worktree
        /// at this path (`worktree remove --delete-branch`): nothing was
        /// removed, and the proposed actions name that removal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<PathBuf>,
    },
    /// `branch` and `onto` have diverged, so `operation` (a pull in
    /// fast-forward-only mode, a fast-forward) cannot move the branch.
    Diverged {
        operation: DivergedOp,
        branch: String,
        /// What the branch was to move to (its upstream for a pull).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        onto: Option<String>,
    },
    /// `pull --all-branches` skipped these branches: each has diverged from
    /// its upstream.
    PullAllDiverged { branches: Vec<String> },
    /// `branch` is checked out here and cannot be deleted. `switch_to` is
    /// the branch to check out first (the default branch), when there is one.
    DeleteCheckedOut {
        branch: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        switch_to: Option<String>,
    },
    /// HEAD is detached: `operation` (`push`, `pull`, `fast-forward`) needs
    /// a branch.
    DetachedHead { operation: String },
    /// `in_progress` (`merge`, `rebase`, `cherry-pick`, `revert`) has not
    /// ended, and `operation` (`checkout`, `undo`, `interactive rebase`)
    /// must not run on top of it.
    OperationInProgress {
        in_progress: String,
        operation: String,
    },
    /// `reset --hard` would throw away the local changes.
    ResetHardDirty { target: Oid },
    /// A tag `name` exists already; `target` is where it was to be created.
    TagExists { name: String, target: Oid },
    /// Checking out the remote branch `remote_branch` (`origin/x`) would
    /// create the local branch `local`, but a branch of that name exists and
    /// does not track it.
    LocalNameTaken {
        remote_branch: String,
        local: String,
    },
    /// `branch` is checked out in the worktree at `path`, so it cannot be
    /// checked out here.
    WorktreeElsewhere { branch: String, path: PathBuf },
    /// The submodule at `path` has never been initialised.
    SubmoduleNotInitialised { path: String },
    /// `.git/index.lock` is left over and no git process runs on the
    /// repository: it is safe to remove.
    StaleIndexLock,
    /// The repository has no remote to `operation` (`push`, `pull`, `fetch`).
    NoRemote { operation: String },
    /// A force push with lease was refused: `remote/branch` moved since the
    /// last fetch.
    StaleLease { remote: String, branch: String },
}

/// The move that could not be a fast-forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DivergedOp {
    Pull,
    FastForward,
}

/// A command that does what one of the proposed actions does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    /// What it does, in a few words.
    pub label: String,
    /// The `gitpoulpi` command line (placeholders in angle brackets).
    pub command: String,
}

impl Suggestion {
    fn new(label: &str, command: impl Into<String>) -> Self {
        Self {
            label: label.to_string(),
            command: command.into(),
        }
    }
}

/// Quotes `arg` for a shell when it needs it (a branch name rarely does).
fn sh(arg: &str) -> String {
    if !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./@+:=".contains(c))
    {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

impl Guidance {
    /// The stable name of the case (`refused.reason` in the CLI's JSON).
    pub fn code(&self) -> &'static str {
        match self {
            Guidance::DeleteUnmerged { .. } => "delete_unmerged",
            Guidance::Diverged { .. } => "diverged",
            Guidance::PullAllDiverged { .. } => "pull_all_diverged",
            Guidance::DeleteCheckedOut { .. } => "delete_checked_out",
            Guidance::DetachedHead { .. } => "detached_head",
            Guidance::OperationInProgress { .. } => "operation_in_progress",
            Guidance::ResetHardDirty { .. } => "reset_hard_dirty",
            Guidance::TagExists { .. } => "tag_exists",
            Guidance::LocalNameTaken { .. } => "local_name_taken",
            Guidance::WorktreeElsewhere { .. } => "worktree_elsewhere",
            Guidance::SubmoduleNotInitialised { .. } => "submodule_not_initialised",
            Guidance::StaleIndexLock => "stale_index_lock",
            Guidance::NoRemote { .. } => "no_remote",
            Guidance::StaleLease { .. } => "stale_lease",
        }
    }

    /// The refusal in English (CLI, MCP, logs).
    pub fn message(&self) -> String {
        match self {
            Guidance::DeleteUnmerged {
                branch,
                commits,
                upstream,
                ..
            } => {
                let into = match upstream {
                    Some(u) => format!("HEAD or {u}"),
                    None => "HEAD".to_string(),
                };
                let s = if *commits == 1 { "" } else { "s" };
                format!(
                    "{branch} has {commits} commit{s} not merged into {into}: deleting it loses them"
                )
            }
            Guidance::Diverged {
                operation,
                branch,
                onto,
            } => {
                let onto = onto.as_deref().unwrap_or("its upstream");
                match operation {
                    DivergedOp::Pull => format!(
                        "{branch} and {onto} have diverged: a fast-forward-only pull cannot settle that"
                    ),
                    DivergedOp::FastForward => {
                        format!("{branch} and {onto} have diverged: it cannot be fast-forwarded")
                    }
                }
            }
            Guidance::PullAllDiverged { branches } => format!(
                "skipped, diverged from their upstream: {}",
                branches.join(", ")
            ),
            Guidance::DeleteCheckedOut { branch, .. } => {
                format!("{branch} is checked out: check out another branch first")
            }
            Guidance::DetachedHead { operation } => {
                format!("HEAD is detached: {operation} needs a branch")
            }
            Guidance::OperationInProgress {
                in_progress,
                operation,
            } => {
                format!("a {in_progress} is in progress: finish or abort it before the {operation}")
            }
            Guidance::ResetHardDirty { .. } => {
                "reset --hard would throw away the local changes".to_string()
            }
            Guidance::TagExists { name, .. } => format!("tag {name} already exists"),
            Guidance::LocalNameTaken {
                remote_branch,
                local,
            } => format!("a local branch {local} exists and does not track {remote_branch}"),
            Guidance::WorktreeElsewhere { branch, path } => format!(
                "{branch} is checked out in the worktree at {}",
                path.display()
            ),
            Guidance::SubmoduleNotInitialised { path } => {
                format!("the submodule {path} is not initialized")
            }
            Guidance::StaleIndexLock => {
                "another git process left .git/index.lock behind (none is running now)".to_string()
            }
            Guidance::NoRemote { operation } => {
                format!("this repository has no remote to {operation}")
            }
            Guidance::StaleLease { remote, branch } => {
                format!("force push refused: {remote}/{branch} moved since the last fetch")
            }
        }
    }

    /// The commands that do what the proposed actions do. Cancel is
    /// implicit (doing nothing).
    pub fn suggestions(&self) -> Vec<Suggestion> {
        match self {
            Guidance::DeleteUnmerged {
                worktree: Some(path),
                ..
            } => {
                let path = sh(&path.display().to_string());
                vec![
                    Suggestion::new(
                        "remove the worktree, keep the branch",
                        format!("gitpoulpi worktree remove {path}"),
                    ),
                    Suggestion::new(
                        "delete the branch anyway",
                        format!("gitpoulpi worktree remove {path} --force-delete-branch"),
                    ),
                ]
            }
            Guidance::DeleteUnmerged { branch, .. } => vec![Suggestion::new(
                "delete it anyway",
                format!("gitpoulpi branch delete {} --force", sh(branch)),
            )],
            Guidance::Diverged {
                operation: DivergedOp::Pull,
                ..
            } => vec![
                Suggestion::new("merge", "gitpoulpi pull --mode merge"),
                Suggestion::new("rebase", "gitpoulpi pull --mode rebase"),
            ],
            Guidance::Diverged {
                operation: DivergedOp::FastForward,
                branch,
                onto,
            } => {
                let onto = sh(onto.as_deref().unwrap_or("<upstream>"));
                let branch = sh(branch);
                vec![
                    Suggestion::new(
                        "merge",
                        format!("gitpoulpi checkout {branch} && gitpoulpi merge {onto}"),
                    ),
                    Suggestion::new(
                        "rebase",
                        format!("gitpoulpi checkout {branch} && gitpoulpi rebase {onto}"),
                    ),
                ]
            }
            Guidance::PullAllDiverged { branches } => branches
                .iter()
                .flat_map(|b| {
                    let b = sh(b);
                    [
                        Suggestion::new(
                            "merge",
                            format!("gitpoulpi checkout {b} && gitpoulpi pull --mode merge"),
                        ),
                        Suggestion::new(
                            "rebase",
                            format!("gitpoulpi checkout {b} && gitpoulpi pull --mode rebase"),
                        ),
                    ]
                })
                .collect(),
            Guidance::DeleteCheckedOut { branch, switch_to } => vec![Suggestion::new(
                "check out another branch, then delete",
                format!(
                    "gitpoulpi checkout {} && gitpoulpi branch delete {}",
                    sh(switch_to.as_deref().unwrap_or("<branch>")),
                    sh(branch)
                ),
            )],
            Guidance::DetachedHead { .. } => vec![Suggestion::new(
                "create a branch here",
                "gitpoulpi branch create <name> --checkout",
            )],
            Guidance::OperationInProgress { in_progress, .. } => {
                let (cont, abort) = match in_progress.as_str() {
                    "rebase" => ("gitpoulpi rebase --continue", "gitpoulpi rebase --abort"),
                    _ => ("gitpoulpi commit -m <message>", "gitpoulpi conflicts abort"),
                };
                vec![
                    Suggestion::new("continue it first", cont),
                    Suggestion::new("abort it first", abort),
                ]
            }
            Guidance::ResetHardDirty { target } => vec![
                Suggestion::new(
                    "stash the changes, then reset",
                    format!("gitpoulpi reset {} --mode hard --stash", target.to_hex()),
                ),
                Suggestion::new(
                    "reset and discard the changes",
                    format!("gitpoulpi reset {} --mode hard", target.to_hex()),
                ),
            ],
            Guidance::TagExists { name, target } => vec![Suggestion::new(
                "move the tag",
                format!(
                    "gitpoulpi tag move {} {} --force-non-ff",
                    sh(name),
                    target.to_hex()
                ),
            )],
            Guidance::LocalNameTaken {
                remote_branch,
                local,
            } => vec![
                Suggestion::new(
                    "choose another name",
                    format!("gitpoulpi branch track {} --name <name>", sh(remote_branch)),
                ),
                Suggestion::new(
                    "make the existing branch track it",
                    format!(
                        "gitpoulpi branch set-upstream {} {}",
                        sh(local),
                        sh(remote_branch)
                    ),
                ),
            ],
            Guidance::WorktreeElsewhere { path, .. } => vec![Suggestion::new(
                "open that worktree",
                format!("gitpoulpi --repo {} status", sh(&path.display().to_string())),
            )],
            Guidance::SubmoduleNotInitialised { path } => vec![Suggestion::new(
                "update it",
                format!("gitpoulpi submodule update {} --init", sh(path)),
            )],
            Guidance::StaleIndexLock => vec![Suggestion::new(
                "remove the lock",
                "gitpoulpi index-lock remove --if-idle",
            )],
            Guidance::NoRemote { .. } => vec![Suggestion::new(
                "add a remote",
                "gitpoulpi remote add <name> <url>",
            )],
            Guidance::StaleLease { remote, branch } => vec![Suggestion::new(
                "fetch, then push again",
                format!(
                    "gitpoulpi fetch --remote {} && gitpoulpi push --remote {} --branch {} --force-with-lease",
                    sh(remote),
                    sh(remote),
                    sh(branch)
                ),
            )],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_crosses_the_wire_with_its_tag_and_facts() {
        let g = Guidance::DeleteUnmerged {
            branch: "topic".into(),
            commits: 2,
            upstream: None,
            worktree: None,
        };
        let json = serde_json::to_value(&g).unwrap();
        assert_eq!(json["case"], "delete_unmerged");
        assert_eq!(json["commits"], 2);
        assert_eq!(
            g.suggestions()[0].command,
            "gitpoulpi branch delete topic --force"
        );
        assert!(g.message().contains("2 commits"));
        let back: Guidance = serde_json::from_value(json).unwrap();
        assert_eq!(back, g);
    }

    #[test]
    fn a_shell_word_is_quoted_only_when_it_needs_it() {
        assert_eq!(sh("feature/x-1"), "feature/x-1");
        assert_eq!(sh("it's"), r"'it'\''s'");
        assert_eq!(sh(""), "''");
    }
}
