//! A refused operation as a question: the safe actions that would get the
//! person where they wanted to go, plus Cancel.
//!
//! The case and its facts are a [`Guidance`] (`gitpoulpi-core`): the daemon
//! sends new refusals as `Error::Guided`, [`from_error`] also reads the
//! older typed refusals that name a case (a fast-forward-only pull that
//! diverged, an undo during a merge, a stale lease). [`question`] turns it
//! into plain data any frontend draws: a title and rows, each row a
//! [`Step`] the frontend carries out (most submit an [`Action`], a few open
//! a form of the frontend's own).
//!
//! The link leaves the refusal here, keyed by the repository that sent it
//! ([`offer`]); the frontend takes it once ([`take`]) and asks.
//!
//! Every proposed action is an ordinary request: each step is its own undo
//! entry (a stash and the reset after it are two), and an action that
//! cannot be undone says so where it is offered (removing a stale lock).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gitpoulpi_core::domain::guided::{DivergedOp, Guidance};
use gitpoulpi_core::domain::{
    PullMode, PullOptions, PushRejectReason, RebaseRefusal, Ref, RefKind, ResetMode, UndoRefusal,
};
use gitpoulpi_core::Error as CoreError;
use gitpoulpi_i18n::msg::guided as g;

use crate::{Action, Ticket};

/// A refusal the frontend of one repository should ask about.
#[derive(Debug, Clone, PartialEq)]
pub struct GuidedOffer {
    pub guidance: Guidance,
    /// The refused action, when the refusal came back from the daemon (a
    /// row that goes on with it after a first step resends it).
    pub action: Option<Action>,
    /// The ticket of the refused action, held while the question is open.
    pub ticket: Option<Ticket>,
}

static OFFERS: Mutex<Vec<(PathBuf, GuidedOffer)>> = Mutex::new(Vec::new());

/// Leaves an offer for the frontend of the repository at `root` (replacing
/// an older one of the same repository).
pub fn offer(root: &Path, offer: GuidedOffer) {
    let mut offers = OFFERS.lock().unwrap_or_else(|e| e.into_inner());
    offers.retain(|(r, _)| r != root);
    offers.push((root.to_path_buf(), offer));
}

/// The offer left for the repository at `root`, once.
pub fn take(root: &Path) -> Option<GuidedOffer> {
    let mut offers = OFFERS.lock().unwrap_or_else(|e| e.into_inner());
    let at = offers.iter().position(|(r, _)| r == root)?;
    Some(offers.remove(at).1)
}

/// The case `error` names for `action`, if it is one with proposed actions.
pub fn from_error(action: &Action, error: &CoreError) -> Option<Guidance> {
    let action = match action {
        Action::AutoStashed(inner) | Action::AllowSensitive(inner) => inner,
        other => other,
    };
    match (action, error) {
        (_, CoreError::Guided(g)) => Some(g.clone()),
        (
            Action::Pull(PullOptions {
                mode: PullMode::FastForwardOnly,
                ..
            }),
            CoreError::NotFastForward,
        ) => Some(Guidance::Diverged {
            operation: DivergedOp::Pull,
            branch: "HEAD".into(),
            onto: None,
        }),
        (
            Action::FastForward {
                branch,
                target_label,
                ..
            },
            CoreError::NotFastForward,
        ) => Some(Guidance::Diverged {
            operation: DivergedOp::FastForward,
            branch: branch.clone(),
            onto: Some(target_label.clone()),
        }),
        (
            Action::Undo { .. } | Action::Redo { .. },
            CoreError::UndoRefused(UndoRefusal::InProgress { op }),
        ) => Some(Guidance::OperationInProgress {
            in_progress: op.clone(),
            operation: "undo".into(),
        }),
        (
            Action::RebaseInteractive(_),
            CoreError::RebaseRefused(RebaseRefusal::OperationInProgress),
        ) => Some(Guidance::OperationInProgress {
            in_progress: "operation".into(),
            operation: "interactive rebase".into(),
        }),
        (_, CoreError::PushRejected(r)) if r.reason == PushRejectReason::StaleLease => {
            Some(Guidance::StaleLease {
                remote: r.remote.clone(),
                branch: r.branch.clone(),
            })
        }
        _ => None,
    }
}

/// What a row does, for the frontend to carry out.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Run this action.
    Submit(Action),
    /// Ask for a branch name, then create the branch at HEAD and check it out.
    CreateBranchHere,
    /// Ask for another local name for a branch tracking `upstream`.
    OtherTrackingName { upstream: String },
    /// Open the repository (a worktree) at this folder.
    OpenRepo(PathBuf),
    /// Open the Add remote form.
    AddRemote,
    /// The force push confirmation that fetches first (`after_fetch`).
    ForcePushAfterFetch { remote: String, branch: String },
    /// Open the commit message, which concludes the merge, cherry-pick or
    /// revert in progress.
    CommitToFinish,
}

/// One row of the question.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub label: String,
    pub step: Step,
    /// Drawn as a destructive row (it loses something).
    pub danger: bool,
}

/// The question: its title (the refusal, worded for the UI) and the rows.
/// Every frontend adds Cancel after the rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub title: String,
    pub choices: Vec<Choice>,
}

fn submit(label: String, action: Action) -> Choice {
    Choice {
        label,
        step: Step::Submit(action),
        danger: false,
    }
}

/// The local branch names, sorted.
fn local_branches(refs: &[Ref]) -> Vec<String> {
    let mut names: Vec<String> = refs
        .iter()
        .filter_map(|r| match &r.kind {
            RefKind::LocalBranch { name } => Some(name.clone()),
            _ => None,
        })
        .collect();
    names.sort();
    names
}

/// The branch to check out before deleting `except`: the usual default
/// names first, then the other local branches. At most `max`.
pub fn switch_targets(refs: &[Ref], except: &str, max: usize) -> Vec<String> {
    let names = local_branches(refs);
    let mut out: Vec<String> = ["main", "master", "trunk", "develop"]
        .iter()
        .filter(|d| **d != except && names.iter().any(|n| n == *d))
        .map(|d| d.to_string())
        .collect();
    for n in names {
        if n != except && !out.contains(&n) {
            out.push(n);
        }
    }
    out.truncate(max);
    out
}

/// The `Ref` a branch label names (`main`, `origin/main`), else a local
/// branch of that name at `target`.
fn ref_named(refs: &[Ref], label: &str) -> Option<Ref> {
    refs.iter()
        .find(|r| match &r.kind {
            RefKind::LocalBranch { name } => name == label,
            RefKind::RemoteBranch { remote, name } => format!("{remote}/{name}") == label,
            RefKind::Tag { .. } => false,
        })
        .cloned()
}

fn upstream_of(refs: &[Ref], branch: &str) -> Option<String> {
    refs.iter().find_map(|r| match &r.kind {
        RefKind::LocalBranch { name } if name == branch => r.upstream.clone(),
        _ => None,
    })
}

fn head_name(refs: &[Ref]) -> Option<String> {
    crate::ref_drop::head_branch(refs).map(|h| h.name)
}

fn pull_with(action: Option<&Action>, mode: PullMode) -> Action {
    let mut opts = match action {
        Some(Action::Pull(opts)) => opts.clone(),
        _ => PullOptions::default(),
    };
    opts.mode = mode;
    Action::Pull(opts)
}

/// `then` after checking out `branch`, or `then` alone when `branch` is
/// the one checked out.
fn on_branch(refs: &[Ref], branch: &str, then: Action) -> Action {
    if head_name(refs).as_deref() == Some(branch) {
        then
    } else {
        Action::CheckoutThen {
            branch: branch.to_string(),
            then: Box::new(then),
        }
    }
}

/// How many branches a "pull all" question offers rows for.
const MAX_BRANCH_ROWS: usize = 3;

/// The question for `guidance`. `action` is the refused action (resent by
/// the rows that go on with it), `refs` the repository's refs (for names).
/// `None` when nothing can be proposed (the frontend shows the line only).
pub fn question(guidance: &Guidance, action: Option<&Action>, refs: &[Ref]) -> Option<Question> {
    let (title, choices) = match guidance {
        // Asked with a worktree removal (nothing was removed): delete the
        // branch anyway (the branch delete's force path) or keep it.
        Guidance::DeleteUnmerged {
            branch,
            commits,
            worktree: Some(_),
            ..
        } => {
            let Some(Action::WorktreeRemove {
                path,
                opts,
                delete_branch,
                ..
            }) = action
            else {
                return None;
            };
            let with = |delete_branch: Option<String>, force_branch: bool| Action::WorktreeRemove {
                path: path.clone(),
                opts: opts.clone(),
                delete_branch,
                force_branch,
            };
            (
                g::delete_unmerged(u64::from(*commits), branch),
                vec![
                    Choice {
                        label: gitpoulpi_i18n::msg::confirm_button::DELETE
                            .get()
                            .to_string(),
                        step: Step::Submit(with(delete_branch.clone(), true)),
                        danger: true,
                    },
                    Choice {
                        label: g::CHOICE_REMOVE_KEEP_BRANCH.get().to_string(),
                        step: Step::Submit(with(None, false)),
                        danger: false,
                    },
                ],
            )
        }
        Guidance::DeleteUnmerged {
            branch, commits, ..
        } => (
            g::delete_unmerged(u64::from(*commits), branch),
            vec![Choice {
                label: gitpoulpi_i18n::msg::confirm_button::DELETE
                    .get()
                    .to_string(),
                step: Step::Submit(Action::BranchDelete(branch.clone())),
                danger: true,
            }],
        ),
        Guidance::Diverged {
            operation,
            branch,
            onto,
        } => {
            let branch = if branch == "HEAD" {
                head_name(refs)?
            } else {
                branch.clone()
            };
            let onto = onto.clone().or_else(|| upstream_of(refs, &branch))?;
            let title = match operation {
                DivergedOp::Pull => g::diverged_pull(&branch, &onto),
                DivergedOp::FastForward => g::diverged_ff(&branch, &onto),
            };
            let (merge, rebase) = match operation {
                DivergedOp::Pull => (
                    on_branch(refs, &branch, pull_with(action, PullMode::Merge)),
                    on_branch(refs, &branch, pull_with(action, PullMode::Rebase)),
                ),
                DivergedOp::FastForward => {
                    let target = ref_named(refs, &onto)?;
                    (
                        on_branch(refs, &branch, Action::Merge(target.clone())),
                        on_branch(refs, &branch, Action::Rebase(target)),
                    )
                }
            };
            (
                title,
                vec![
                    submit(g::choice_merge(&onto, &branch), merge),
                    submit(g::choice_rebase(&branch, &onto), rebase),
                ],
            )
        }
        Guidance::PullAllDiverged { branches } => {
            let mut choices = Vec::new();
            for branch in branches.iter().take(MAX_BRANCH_ROWS) {
                let onto = upstream_of(refs, branch).unwrap_or_else(|| "upstream".into());
                choices.push(submit(
                    g::choice_merge(&onto, branch),
                    on_branch(refs, branch, pull_with(None, PullMode::Merge)),
                ));
                choices.push(submit(
                    g::choice_rebase(branch, &onto),
                    on_branch(refs, branch, pull_with(None, PullMode::Rebase)),
                ));
            }
            (g::pull_all_diverged(branches.len() as u64), choices)
        }
        Guidance::DeleteCheckedOut { branch, switch_to } => {
            let mut targets: Vec<String> = switch_to.iter().cloned().collect();
            for t in switch_targets(refs, branch, MAX_BRANCH_ROWS) {
                if !targets.contains(&t) && targets.len() < MAX_BRANCH_ROWS {
                    targets.push(t);
                }
            }
            let choices = targets
                .into_iter()
                .map(|other| {
                    submit(
                        g::choice_switch_delete(&other, branch),
                        Action::CheckoutThen {
                            branch: other,
                            // Checked again once the branch is no longer
                            // checked out: an unmerged branch still warns.
                            then: Box::new(Action::BranchDeleteCheck(branch.clone())),
                        },
                    )
                })
                .collect();
            (g::delete_checked_out(branch), choices)
        }
        Guidance::DetachedHead { operation } => (
            if operation == "pull" {
                g::DETACHED_PULL.get().to_string()
            } else {
                g::DETACHED_PUSH.get().to_string()
            },
            vec![Choice {
                label: g::CHOICE_CREATE_BRANCH.get().to_string(),
                step: Step::CreateBranchHere,
                danger: false,
            }],
        ),
        Guidance::OperationInProgress { in_progress, .. } => {
            let title = in_progress_title(in_progress);
            let action = action?.clone();
            let then = |first: Action| Action::Then {
                first: Box::new(first),
                then: Box::new(action.clone()),
            };
            let choices = if in_progress == "rebase" {
                vec![
                    submit(
                        g::CHOICE_CONTINUE_REBASE.get().to_string(),
                        then(Action::RebaseContinue),
                    ),
                    Choice {
                        label: g::CHOICE_ABORT_THEN.get().to_string(),
                        step: Step::Submit(then(Action::RebaseAbort)),
                        danger: true,
                    },
                ]
            } else {
                vec![
                    Choice {
                        label: g::CHOICE_COMMIT_FINISH.get().to_string(),
                        step: Step::CommitToFinish,
                        danger: false,
                    },
                    Choice {
                        label: g::CHOICE_ABORT_THEN.get().to_string(),
                        step: Step::Submit(then(Action::OperationAbort)),
                        danger: true,
                    },
                ]
            };
            (title, choices)
        }
        Guidance::ResetHardDirty { target } => {
            let reset = Action::Reset {
                target: *target,
                mode: ResetMode::Hard,
            };
            (
                g::RESET_DIRTY.get().to_string(),
                vec![
                    submit(
                        g::CHOICE_STASH_RESET.get().to_string(),
                        Action::Then {
                            first: Box::new(Action::StashPushWith {
                                message: STASH_BEFORE_RESET.to_string(),
                            }),
                            then: Box::new(reset.clone()),
                        },
                    ),
                    Choice {
                        label: g::CHOICE_RESET_DISCARD.get().to_string(),
                        step: Step::Submit(reset),
                        danger: true,
                    },
                ],
            )
        }
        Guidance::TagExists { name, target } => {
            let remotes = refs
                .iter()
                .find(|r| matches!(&r.kind, RefKind::Tag { name: n } if n == name))
                .map(gitpoulpi_app::ref_rules::tag_remotes)
                .unwrap_or_default();
            (
                g::tag_exists(name),
                vec![submit(
                    g::choice_move_tag(name),
                    Action::TagMove {
                        name: name.clone(),
                        target: *target,
                        force: true,
                        target_label: target.to_hex()[..7].to_string(),
                        remotes,
                    },
                )],
            )
        }
        Guidance::LocalNameTaken {
            remote_branch,
            local,
        } => (
            g::name_taken(local, remote_branch),
            vec![
                Choice {
                    label: g::CHOICE_OTHER_NAME.get().to_string(),
                    step: Step::OtherTrackingName {
                        upstream: remote_branch.clone(),
                    },
                    danger: false,
                },
                submit(
                    g::choice_track(local, remote_branch),
                    Action::BranchSetUpstream {
                        branch: local.clone(),
                        upstream: Some(remote_branch.clone()),
                    },
                ),
            ],
        ),
        Guidance::WorktreeElsewhere { branch, path } => (
            g::worktree_elsewhere(branch, path.display()),
            vec![Choice {
                label: g::CHOICE_OPEN_WORKTREE.get().to_string(),
                step: Step::OpenRepo(path.clone()),
                danger: false,
            }],
        ),
        Guidance::SubmoduleNotInitialised { path } => (
            g::submodule_not_initialised(path),
            vec![submit(
                g::CHOICE_UPDATE_SUBMODULE.get().to_string(),
                Action::SubmoduleUpdate {
                    paths: vec![path.clone()],
                    init: true,
                },
            )],
        ),
        Guidance::StaleIndexLock => (
            g::STALE_LOCK.get().to_string(),
            vec![submit(
                g::CHOICE_REMOVE_LOCK.get().to_string(),
                Action::IndexLockRemoveIdle,
            )],
        ),
        Guidance::NoRemote { .. } => (
            g::NO_REMOTE.get().to_string(),
            vec![Choice {
                label: g::CHOICE_ADD_REMOTE.get().to_string(),
                step: Step::AddRemote,
                danger: false,
            }],
        ),
        Guidance::StaleLease { remote, branch } => (
            g::stale_lease(remote, branch),
            vec![Choice {
                label: g::choice_fetch_push(remote),
                step: Step::ForcePushAfterFetch {
                    remote: remote.clone(),
                    branch: branch.clone(),
                },
                danger: false,
            }],
        ),
    };
    Some(Question { title, choices })
}

fn in_progress_title(in_progress: &str) -> String {
    match in_progress {
        "merge" => g::IN_PROGRESS_MERGE,
        "rebase" => g::IN_PROGRESS_REBASE,
        "cherry-pick" => g::IN_PROGRESS_PICK,
        "revert" => g::IN_PROGRESS_REVERT,
        _ => g::IN_PROGRESS_OTHER,
    }
    .get()
    .to_string()
}

/// The refusal in one line, in the UI's language (the status line and the
/// Activity Log): the question's title when it can be worded without the
/// refs, else the English message.
pub fn line(guidance: &Guidance) -> String {
    match guidance {
        // Its title is the whole confirmation; the line is shorter.
        Guidance::DeleteUnmerged { .. } => guidance.message(),
        Guidance::Diverged {
            operation,
            branch,
            onto: Some(onto),
        } => match operation {
            DivergedOp::Pull => g::diverged_pull(branch, onto),
            DivergedOp::FastForward => g::diverged_ff(branch, onto),
        },
        Guidance::OperationInProgress { in_progress, .. } => in_progress_title(in_progress),
        _ => question(guidance, None, &[])
            .map(|q| q.title)
            .unwrap_or_else(|| guidance.message()),
    }
}

/// The message of the stash a "stash, then reset" makes.
pub const STASH_BEFORE_RESET: &str = "GitPoulpi: changes before reset --hard";

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Oid, RefVisibility};

    fn branch(name: &str, head: bool, upstream: Option<&str>) -> Ref {
        Ref {
            kind: RefKind::LocalBranch { name: name.into() },
            target: Oid([1; 20]),
            visibility: RefVisibility::Shown,
            is_head: head,
            upstream: upstream.map(str::to_string),
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn remote(remote: &str, name: &str) -> Ref {
        Ref {
            kind: RefKind::RemoteBranch {
                remote: remote.into(),
                name: name.into(),
            },
            target: Oid([2; 20]),
            visibility: RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn steps(q: &Question) -> Vec<Step> {
        q.choices.iter().map(|c| c.step.clone()).collect()
    }

    #[test]
    fn an_unmerged_branch_of_a_worktree_removal_offers_force_or_keep() {
        let refused = Action::WorktreeRemove {
            path: "/srv/wt".into(),
            opts: Box::default(),
            delete_branch: Some("topic".into()),
            force_branch: false,
        };
        let g = Guidance::DeleteUnmerged {
            branch: "topic".into(),
            commits: 2,
            upstream: None,
            worktree: Some("/srv/wt".into()),
        };
        let q = question(&g, Some(&refused), &[]).unwrap();
        assert_eq!(
            steps(&q),
            vec![
                Step::Submit(Action::WorktreeRemove {
                    path: "/srv/wt".into(),
                    opts: Box::default(),
                    delete_branch: Some("topic".into()),
                    force_branch: true,
                }),
                Step::Submit(Action::WorktreeRemove {
                    path: "/srv/wt".into(),
                    opts: Box::default(),
                    delete_branch: None,
                    force_branch: false,
                }),
            ]
        );
        assert!(q.choices[0].danger && !q.choices[1].danger);
        // Never the plain branch delete: the worktree still has the branch.
        assert!(question(&g, None, &[]).is_none());
    }

    #[test]
    fn a_diverged_ff_only_pull_proposes_merge_and_rebase_pulls() {
        let refs = [
            branch("main", true, Some("origin/main")),
            remote("origin", "main"),
        ];
        let refused = Action::Pull(PullOptions {
            mode: PullMode::FastForwardOnly,
            ..Default::default()
        });
        let g = from_error(&refused, &CoreError::NotFastForward).unwrap();
        let q = question(&g, Some(&refused), &refs).unwrap();
        assert!(q.title.contains("main") && q.title.contains("origin/main"));
        assert_eq!(
            steps(&q),
            vec![
                Step::Submit(Action::Pull(PullOptions {
                    mode: PullMode::Merge,
                    ..Default::default()
                })),
                Step::Submit(Action::Pull(PullOptions {
                    mode: PullMode::Rebase,
                    ..Default::default()
                })),
            ]
        );
        // A merge-mode pull that fails is not this case.
        assert_eq!(
            from_error(
                &Action::Pull(PullOptions::default()),
                &CoreError::NotFastForward
            ),
            None
        );
    }

    #[test]
    fn a_diverged_fast_forward_of_another_branch_checks_it_out_first() {
        let refs = [
            branch("main", true, None),
            branch("topic", false, Some("origin/topic")),
            remote("origin", "topic"),
        ];
        let refused = Action::FastForward {
            branch: "topic".into(),
            target: Oid([2; 20]),
            target_label: "origin/topic".into(),
            checkout: false,
            commits: 1,
        };
        let g = from_error(&refused, &CoreError::NotFastForward).unwrap();
        let q = question(&g, Some(&refused), &refs).unwrap();
        let Step::Submit(Action::CheckoutThen { branch, then }) = &q.choices[0].step else {
            panic!("{:?}", q.choices[0].step)
        };
        assert_eq!(branch, "topic");
        assert!(matches!(**then, Action::Merge(ref r) if r.target == Oid([2; 20])));
        assert!(matches!(
            &q.choices[1].step,
            Step::Submit(Action::CheckoutThen { then, .. }) if matches!(**then, Action::Rebase(_))
        ));
    }

    #[test]
    fn deleting_the_checked_out_branch_switches_to_the_default_first_and_checks_again() {
        let refs = [
            branch("topic", true, None),
            branch("zeta", false, None),
            branch("main", false, None),
        ];
        let g = Guidance::DeleteCheckedOut {
            branch: "topic".into(),
            switch_to: None,
        };
        let q = question(&g, None, &refs).unwrap();
        assert_eq!(
            steps(&q)[0],
            Step::Submit(Action::CheckoutThen {
                branch: "main".into(),
                then: Box::new(Action::BranchDeleteCheck("topic".into())),
            })
        );
        assert_eq!(q.choices.len(), 2, "main first, then the other branch");
        // No other branch: nothing to propose but Cancel.
        let alone = [branch("topic", true, None)];
        assert!(question(&g, None, &alone).unwrap().choices.is_empty());
    }

    #[test]
    fn an_operation_in_progress_aborts_or_continues_then_resends() {
        let refused = Action::Undo {
            expect: None,
            confirmed: false,
        };
        let g = from_error(
            &refused,
            &CoreError::UndoRefused(UndoRefusal::InProgress { op: "merge".into() }),
        )
        .unwrap();
        let q = question(&g, Some(&refused), &[]).unwrap();
        assert_eq!(q.choices[0].step, Step::CommitToFinish);
        assert_eq!(
            q.choices[1].step,
            Step::Submit(Action::Then {
                first: Box::new(Action::OperationAbort),
                then: Box::new(refused.clone()),
            })
        );
        assert!(q.choices[1].danger);
        let rebase = Guidance::OperationInProgress {
            in_progress: "rebase".into(),
            operation: "checkout".into(),
        };
        let checkout = Action::CheckoutBranch("x".into());
        let q = question(&rebase, Some(&checkout), &[]).unwrap();
        assert_eq!(
            q.choices[0].step,
            Step::Submit(Action::Then {
                first: Box::new(Action::RebaseContinue),
                then: Box::new(checkout),
            })
        );
    }

    #[test]
    fn reset_hard_on_a_dirty_tree_stashes_first_or_discards() {
        let target = Oid([3; 20]);
        let q = question(&Guidance::ResetHardDirty { target }, None, &[]).unwrap();
        let reset = Action::Reset {
            target,
            mode: ResetMode::Hard,
        };
        assert_eq!(
            steps(&q),
            vec![
                Step::Submit(Action::Then {
                    first: Box::new(Action::StashPushWith {
                        message: STASH_BEFORE_RESET.into()
                    }),
                    then: Box::new(reset.clone()),
                }),
                Step::Submit(reset),
            ]
        );
        assert!(!q.choices[0].danger && q.choices[1].danger);
    }

    #[test]
    fn the_remaining_cases_each_propose_their_action() {
        let target = Oid([4; 20]);
        let tag = question(
            &Guidance::TagExists {
                name: "v1".into(),
                target,
            },
            None,
            &[],
        )
        .unwrap();
        assert!(matches!(
            &tag.choices[0].step,
            Step::Submit(Action::TagMove { force: true, target: t, .. }) if *t == target
        ));
        let taken = question(
            &Guidance::LocalNameTaken {
                remote_branch: "origin/x".into(),
                local: "x".into(),
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(
            steps(&taken),
            vec![
                Step::OtherTrackingName {
                    upstream: "origin/x".into()
                },
                Step::Submit(Action::BranchSetUpstream {
                    branch: "x".into(),
                    upstream: Some("origin/x".into())
                })
            ]
        );
        let lock = question(&Guidance::StaleIndexLock, None, &[]).unwrap();
        assert_eq!(
            steps(&lock),
            vec![Step::Submit(Action::IndexLockRemoveIdle)]
        );
        let remote = question(
            &Guidance::NoRemote {
                operation: "push".into(),
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(steps(&remote), vec![Step::AddRemote]);
        let detached = question(
            &Guidance::DetachedHead {
                operation: "push".into(),
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(steps(&detached), vec![Step::CreateBranchHere]);
        let sub = question(
            &Guidance::SubmoduleNotInitialised {
                path: "libs/a".into(),
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(
            steps(&sub),
            vec![Step::Submit(Action::SubmoduleUpdate {
                paths: vec!["libs/a".into()],
                init: true
            })]
        );
        let wt = question(
            &Guidance::WorktreeElsewhere {
                branch: "b".into(),
                path: "/w/b".into(),
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(steps(&wt), vec![Step::OpenRepo("/w/b".into())]);
        let lease = question(
            &Guidance::StaleLease {
                remote: "origin".into(),
                branch: "main".into(),
            },
            None,
            &[],
        )
        .unwrap();
        assert_eq!(
            steps(&lease),
            vec![Step::ForcePushAfterFetch {
                remote: "origin".into(),
                branch: "main".into()
            }]
        );
    }

    #[test]
    fn pull_all_offers_merge_and_rebase_for_each_skipped_branch() {
        let refs = [
            branch("main", true, Some("origin/main")),
            branch("topic", false, Some("origin/topic")),
        ];
        let q = question(
            &Guidance::PullAllDiverged {
                branches: vec!["main".into(), "topic".into()],
            },
            None,
            &refs,
        )
        .unwrap();
        assert_eq!(q.choices.len(), 4);
        assert!(
            matches!(&q.choices[0].step, Step::Submit(Action::Pull(o)) if o.mode == PullMode::Merge)
        );
        assert!(matches!(
            &q.choices[3].step,
            Step::Submit(Action::CheckoutThen { branch, then })
                if branch == "topic" && matches!(**then, Action::Pull(ref o) if o.mode == PullMode::Rebase)
        ));
    }

    #[test]
    fn an_offer_is_taken_once_by_its_own_repository() {
        let root = Path::new("/srv/guided-offer-test");
        offer(
            root,
            GuidedOffer {
                guidance: Guidance::StaleIndexLock,
                action: None,
                ticket: None,
            },
        );
        assert_eq!(take(Path::new("/srv/other")), None);
        assert!(take(root).is_some());
        assert_eq!(take(root), None);
    }
}
