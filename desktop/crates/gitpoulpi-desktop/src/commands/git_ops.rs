//! The pull and push variants, the grouped push and the refresh-all command: which registry ids the
//! desktop implements as a [`GitOp`] and how one is run. Following `refs_ops.rs`: the ids map to an op
//! here, `ops.rs` carries one dispatch line per direction and `exec.rs` one line to run it. The work
//! itself is `Workspace::run_git_op` (`app/workspace/git_sync.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand};
use gitpoulpi_config::PullButtonMode;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use crate::app::workspace_of;

/// The stuck-state commands: the stale index lock and the pending auto-stash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckOp {
    IndexLockRemove,
    AutoStashPop,
    AutoStashFinish,
    AutoStashShow,
    AutoStashDrop,
    AutoStashStartOver,
    /// Keep the pending auto-stash as an ordinary stash (asks first when the working tree holds its partial
    /// apply).
    AutoStashKeep,
    /// The merge view on the first conflicted file, then the AI's suggestion for its first conflict.
    AutoStashAiResolve,
    /// A strip's Resolve button: the merge view on the first conflicted file.
    ResolveConflicts,
}

/// What a pull, push or refresh command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitOp {
    /// Pull the checked-out branch in one mode.
    PullMode(PullButtonMode),
    /// Pull every branch that is only behind, the checked-out one in `mode` (or the default).
    PullAllBranches(Option<PullButtonMode>),
    /// The Pull button's dropdown: modes, Fetch All and Pull all branches.
    PullOptions,
    /// Push the checked-out branch to a remote chosen from the list.
    PushToRemote,
    /// The one-off grouped push: the remotes ticked in a form.
    PushToSelected,
    /// Push to the primary remote and every push target of the branch.
    PushToAllTargets,
    /// Pull from the primary remote and every pull source of the branch.
    PullFromAllSources,
    /// Pull from one remote chosen from the list.
    PullFromOne,
    /// Force push with lease, after the question.
    ForcePushWithLease,
    GroupContinue,
    GroupAbort,
    GroupRetry,
    /// Fetch every remote and reload the window (`F5`).
    RefreshAll,
    /// Skip the stopped rebase's step, or abort it.
    RebaseSkip,
    RebaseAbort,
    /// The stopped `git am`: continue, skip the patch, abort (asks).
    AmContinue,
    AmSkip,
    AmAbort,
    /// Create patch from the selected commit, from it to HEAD, from the working changes.
    PatchAtCommit,
    PatchToHead,
    PatchFromWip,
    /// Apply a patch file.
    ApplyPatch,
    /// Copy the link to the selected branch / commit on its remote.
    CopyBranchLink,
    CopyCommitLink,
    /// Merge the selected worktree's branch into another worktree's.
    WorktreeMerge,
    /// The stale index lock and the pending auto-stash (`stuck.rs`).
    Stuck(StuckOp),
    /// Select the WIP row of the Log and take the keyboard to its commit message.
    EditWipMessage,
}

/// The op of a key action, if the desktop implements it as a git op.
pub fn for_action(action: Action) -> Option<GitOp> {
    Some(match action {
        Action::GitPullAllBranches => GitOp::PullAllBranches(None),
        Action::GlobalRefreshAll => GitOp::RefreshAll,
        // A palette command bound to a key of its own.
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a git op.
pub fn for_palette(command: PaletteCommand) -> Option<GitOp> {
    use PaletteCommand as C;
    Some(match command {
        C::PullWithMode(mode) => GitOp::PullMode(mode),
        C::PullAllBranches => GitOp::PullAllBranches(None),
        C::PullAllBranchesWithMode(mode) => GitOp::PullAllBranches(Some(mode)),
        C::ChoosePullButtonAction => GitOp::PullOptions,
        C::PushToRemote => GitOp::PushToRemote,
        C::PushToSelectedRemotes => GitOp::PushToSelected,
        C::PushToAllTargets => GitOp::PushToAllTargets,
        C::PullFromAllSources => GitOp::PullFromAllSources,
        C::PullFromOneRemote => GitOp::PullFromOne,
        C::ForcePushWithLease => GitOp::ForcePushWithLease,
        C::ContinueGroupedPush => GitOp::GroupContinue,
        C::AbortGroupedPush => GitOp::GroupAbort,
        C::RetryFailedPushes => GitOp::GroupRetry,
        C::RefreshAll => GitOp::RefreshAll,
        C::RebaseSkip => GitOp::RebaseSkip,
        C::RebaseAbort => GitOp::RebaseAbort,
        C::AmContinue => GitOp::AmContinue,
        C::AmSkip => GitOp::AmSkip,
        C::AmAbort => GitOp::AmAbort,
        C::CreatePatchAtSelectedCommit => GitOp::PatchAtCommit,
        C::CreatePatchFromSelectedCommitToHead => GitOp::PatchToHead,
        C::CreatePatchFromWip => GitOp::PatchFromWip,
        C::ApplyPatch => GitOp::ApplyPatch,
        C::CopySelectedBranchLink => GitOp::CopyBranchLink,
        C::CopySelectedCommitLink => GitOp::CopyCommitLink,
        C::WorktreeMergeSelected => GitOp::WorktreeMerge,
        C::IndexLockRemove => GitOp::Stuck(StuckOp::IndexLockRemove),
        C::AutoStashPop => GitOp::Stuck(StuckOp::AutoStashPop),
        C::AutoStashFinish => GitOp::Stuck(StuckOp::AutoStashFinish),
        C::AutoStashShow => GitOp::Stuck(StuckOp::AutoStashShow),
        C::AutoStashDrop => GitOp::Stuck(StuckOp::AutoStashDrop),
        C::AutoStashStartOver => GitOp::Stuck(StuckOp::AutoStashStartOver),
        C::AutoStashKeep => GitOp::Stuck(StuckOp::AutoStashKeep),
        C::AutoStashAiResolve => GitOp::Stuck(StuckOp::AutoStashAiResolve),
        C::EditWipMessage => GitOp::EditWipMessage,
        _ => return None,
    })
}

/// Runs `op` on the window's repository.
pub fn run(op: GitOp, window: &mut Window, cx: &mut App) {
    match workspace_of(cx) {
        Some(ws) => ws.update(cx, |ws, cx| ws.run_git_op(op, window, cx)),
        None => super::status::set(cx, msg::desktop::OPEN_A_REPOSITORY_FIRST.get()),
    }
}
