//! What dropping one ref on another does, and the branch-level actions the
//! drop shares with the Pull and Push buttons.
//!
//! A frontend shows the rows it likes (they depend on its menu widgets); once
//! a row is chosen, [`plan_drop`] turns it into one [`Action`] and the line to
//! say while it runs, so the terminal UI and the desktop run the same thing.
//! The one exception is the interactive rebase of a dropped branch, which
//! [`plan_drop`] hands back as a [`RebaseDrop`] for the frontend's own rebase
//! form.

use crate::Action;
use gitpoulpi_app::refs_tree::RefRowKind;
use gitpoulpi_config::{PullButtonMode, PushBehavior};
use gitpoulpi_core::domain::{CommitGraph, Oid, PullMode, PullOptions, PushOptions, Ref, RefKind};
use gitpoulpi_i18n::msg::{menu_drop as msg, pull_request as pr_msg, remotes};

/// The checked-out branch (or any local branch): its name and its upstream
/// (`origin/main`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadBranch {
    pub name: String,
    pub upstream: Option<String>,
}

/// The checked-out *branch*, or `None` on a detached HEAD.
pub fn head_branch(refs: &[Ref]) -> Option<HeadBranch> {
    refs.iter().find_map(|r| match &r.kind {
        RefKind::LocalBranch { name } if r.is_head => Some(HeadBranch {
            name: name.clone(),
            upstream: r.upstream.clone(),
        }),
        _ => None,
    })
}

/// A local branch by name, as a [`HeadBranch`] (name + upstream).
pub fn local_branch(refs: &[Ref], branch: &str) -> Option<HeadBranch> {
    refs.iter().find_map(|r| match &r.kind {
        RefKind::LocalBranch { name } if name == branch => Some(HeadBranch {
            name: name.clone(),
            upstream: r.upstream.clone(),
        }),
        _ => None,
    })
}

/// The action the Pull button (and `Ctrl+G p`) runs in `mode`, with its
/// status line - or why it cannot run.
///
/// A branch with no upstream pulls its same-named branch from the
/// default remote, rather than failing the way a bare `git pull` would.
pub fn pull_action(
    mode: PullButtonMode,
    head: Option<&HeadBranch>,
    default_remote: Option<&str>,
) -> Result<(Action, String), String> {
    let mode = match mode {
        PullButtonMode::Merge => PullMode::Merge,
        PullButtonMode::FfOnly => PullMode::FastForwardOnly,
        PullButtonMode::Rebase => PullMode::Rebase,
    };
    let head = head.ok_or_else(|| remotes::DETACHED_PULL.get().to_string())?;
    let remote = if head.upstream.is_some() {
        None
    } else {
        Some(
            default_remote
                .map(str::to_string)
                .ok_or_else(|| remotes::no_upstream_no_default(&head.name))?,
        )
    };
    let from = match (&head.upstream, &remote) {
        (Some(up), _) => up.clone(),
        (None, Some(r)) => format!("{r}/{}", head.name),
        (None, None) => unreachable!("handled above"),
    };
    Ok((
        Action::Pull(PullOptions {
            mode,
            remote,
            ..PullOptions::default()
        }),
        remotes::pulling_from(from, &head.name),
    ))
}

/// Pushing `branch` to `remote`, setting the upstream when the branch
/// has none (the first push of a new branch).
pub fn push_action(remote: &str, branch: &HeadBranch, force_with_lease: bool) -> Action {
    Action::Push {
        remote: remote.to_string(),
        opts: PushOptions {
            force_with_lease,
            set_upstream: branch.upstream.is_none(),
            branch: Some(branch.name.clone()),
            ..PushOptions::default()
        },
    }
}

/// The remote part of an upstream spelling (`grp/sub/main` -> `grp/sub`),
/// resolved against the actual remote list.
pub fn upstream_remote(upstream: &str, remotes: &[String]) -> Option<String> {
    gitpoulpi_core::domain::split_remote_ref(upstream, remotes).map(|(remote, _)| remote)
}

/// The repository's default remote, by the one ladder every frontend
/// uses (`gitpoulpi_session::resolve_default_remote`): the user's choice,
/// the checked-out branch's upstream remote, `origin`, the only remote.
pub fn default_remote(chosen: Option<&str>, refs: &[Ref], remotes: &[String]) -> Option<String> {
    let upstream = head_branch(refs)
        .and_then(|h| h.upstream)
        .and_then(|u| upstream_remote(&u, remotes));
    gitpoulpi_session::resolve_default_remote(chosen, upstream.as_deref(), remotes)
}

/// Where a branch's own Push goes: its upstream's remote, else the
/// default remote.
pub fn remote_for_branch(
    branch: &HeadBranch,
    remotes: &[String],
    default_remote: Option<&str>,
) -> Option<String> {
    branch
        .upstream
        .as_deref()
        .and_then(|u| upstream_remote(u, remotes))
        .or_else(|| default_remote.map(str::to_string))
}

/// What the Push button (and `Ctrl+G P`) does.
#[derive(Debug, Clone, PartialEq)]
pub enum PushPlan {
    /// Push now.
    Direct(Action, String),
    /// Open the push-to menu, the default remote preselected.
    Ask,
    /// Nothing can be pushed; say why.
    Refuse(String),
}

pub fn push_plan(
    behavior: PushBehavior,
    head: Option<&HeadBranch>,
    default_remote: Option<&str>,
    has_remotes: bool,
) -> PushPlan {
    let Some(head) = head else {
        return PushPlan::Refuse(remotes::DETACHED_PUSH.get().into());
    };
    if !has_remotes {
        return PushPlan::Refuse(remotes::NO_REMOTE_ADD.get().into());
    }
    match (behavior, default_remote) {
        (PushBehavior::Direct, Some(remote)) => PushPlan::Direct(
            push_action(remote, head, false),
            remotes::pushing_to(&head.name, remote),
        ),
        // No default (several remotes, none `origin`): ask rather than
        // guess, whatever the setting says.
        _ => PushPlan::Ask,
    }
}

/// One choice of the menu a drop opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropOp {
    /// Merge the dragged ref into the target branch.
    Merge,
    /// Local X onto Y: replay X on Y. Remote R onto Y: replay Y on R.
    Rebase,
    /// Open the interactive rebase popup for X's commits onto Y.
    InteractiveRebase,
    /// Move the target branch forward to the dragged ref.
    FastForward,
    /// Move the dragged local branch forward to the target's commit (the
    /// dragged branch is behind the target).
    FastForwardSource,
    /// Merge the target into the dragged local branch.
    MergeIntoSource,
    /// Push the dragged local branch to the target's remote.
    Push,
    /// Pull the dragged remote branch into the (local) target.
    Pull,
    /// Move the dragged tag to the target's commit (a fast-forward of the
    /// tag: the target descends from the tag's commit).
    MoveTag,
    /// The same move when it is not a fast-forward, offered with a warning.
    MoveTagForced,
    /// `git merge <tag>` on the target branch.
    MergeTagIntoBranch,
    /// Merge the target branch into the tag's commit, detached, then move
    /// the tag onto the merge commit.
    MergeBranchIntoTag,
    /// Start a pull / merge request into the target's branch from the
    /// dragged one ([`pull_request_drop`]).
    PullRequest,
    /// Push the dragged local branch to the target's remote, then start the
    /// request ([`push_pull_request_drop`]).
    PushAndPullRequest,
}

/// A pull / merge request a drop can start: both branches as the remote
/// spells them (`main`, not `origin/main`), on one remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrDrop {
    pub remote: String,
    /// The branch the changes come from.
    pub source_branch: String,
    /// The branch they go into.
    pub target_branch: String,
    /// The dragged local branch, `None` when a remote-tracking branch was
    /// dragged.
    pub local_branch: Option<String>,
}

/// The request "Push and start a pull request" opens once the push ended:
/// the dragged local branch pushed to the remote of the remote-tracking
/// target, into that target. `None` when the target is not a remote-tracking
/// branch of a known remote, is `HEAD`, or is the branch itself.
pub fn push_pull_request_drop(
    source: &str,
    target: &str,
    refs: &[Ref],
    remotes: &[String],
) -> Option<PrDrop> {
    local_branch(refs, source)?;
    let (remote, target_branch) = gitpoulpi_core::domain::split_remote_ref(target, remotes)?;
    if target_branch == "HEAD" || target_branch == source {
        return None;
    }
    Some(PrDrop {
        remote,
        source_branch: source.to_string(),
        target_branch: target_branch.to_string(),
        local_branch: Some(source.to_string()),
    })
}

/// Whether dropping `source` on `target` can start a pull / merge request,
/// and if so whether it can run now.
///
/// - remote-tracking `R/a` on remote-tracking `R/b` of the same remote:
///   a request from `a` into `b`;
/// - local `X` on remote-tracking `R/b`: from `X`'s upstream branch on `R`
///   into `b`; `Err` (the "push first" sentence) when `X` has no upstream.
///
/// `None` for every other pair: another remote (a request across remotes
/// needs the form), the same branch, or a `HEAD` pointer. The host and the
/// token are not looked at here; that is the frontend's cheap check.
pub fn pull_request_drop(
    source: &str,
    source_kind: RefRowKind,
    target: &str,
    target_kind: RefRowKind,
    refs: &[Ref],
    remotes: &[String],
) -> Option<Result<PrDrop, String>> {
    if target_kind != RefRowKind::Remote {
        return None;
    }
    let (target_remote, target_branch) = gitpoulpi_core::domain::split_remote_ref(target, remotes)?;
    let (remote, source_branch, local_branch) = match source_kind {
        RefRowKind::Remote => {
            let (remote, branch) = gitpoulpi_core::domain::split_remote_ref(source, remotes)?;
            (remote, branch.to_string(), None)
        }
        RefRowKind::Local => {
            let Some(upstream) = local_branch(refs, source)?.upstream else {
                return Some(Err(pr_msg::push_first(source)));
            };
            let (remote, branch) = gitpoulpi_core::domain::split_remote_ref(&upstream, remotes)?;
            (remote, branch.to_string(), Some(source.to_string()))
        }
        _ => return None,
    };
    if remote != target_remote
        || source_branch == target_branch
        || source_branch == "HEAD"
        || target_branch == "HEAD"
    {
        return None;
    }
    Some(Ok(PrDrop {
        remote,
        source_branch,
        target_branch: target_branch.to_string(),
        local_branch,
    }))
}

/// The inputs of the interactive-rebase form a drop opens: the frontend
/// builds its rows from the loaded graph (`source_tip` back to the merge base
/// with `target_tip`) and replays them onto `target_tip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseDrop {
    /// The dragged branch's name.
    pub source: String,
    pub source_tip: Oid,
    pub target_tip: Oid,
    /// The branch to check out before starting, `None` when `source` already
    /// is the checked-out one.
    pub checkout: Option<String>,
    /// The target's name, for the header ("onto <target>").
    pub target: String,
}

/// What a chosen [`DropOp`] turns into.
#[derive(Debug, Clone, PartialEq)]
pub enum DropPlan {
    /// Submit this action and say this on the status line.
    Submit(Action, String),
    /// Open the interactive rebase form for these commits.
    Rebase(RebaseDrop),
    /// Open the create pull / merge request form for this pair.
    PullRequest(PrDrop),
    /// Submit this push; when it succeeded, open the form for the pair. A
    /// failed push stops there with its own error.
    PushThenPullRequest(Action, String, PrDrop),
}

/// `then`, preceded by checking `branch` out unless it already is.
fn after_checkout(branch: &str, head: Option<&HeadBranch>, then: Action) -> Action {
    if head.is_some_and(|h| h.name == branch) {
        then
    } else {
        Action::CheckoutThen {
            branch: branch.to_string(),
            then: Box::new(then),
        }
    }
}

/// "<name> no longer exists - refresh (r)", with the effective Refresh key.
fn gone(name: &str) -> String {
    gitpoulpi_i18n::msg::git_actions::gone(
        name,
        gitpoulpi_app::keymap::paren(
            &gitpoulpi_app::keymap::current(),
            gitpoulpi_app::keymap::Action::GlobalRefresh,
        ),
    )
}

/// The other half of a combined Log pill: a local branch and its
/// remote-tracking branch at the same commit are drawn as one pill, so a
/// drop on (or of) that pill stands for both. `name` is the sidebar name
/// (`feature`, or `origin/feature`); the answer is the twin's name, `None`
/// when there is no twin at the same commit (or for a tag).
///
/// For a local branch the twin is its upstream when that is the same-named
/// branch at the same commit, else the `origin` one, else any remote's.
pub fn pill_twin(refs: &[Ref], kind: RefRowKind, name: &str) -> Option<(String, RefRowKind)> {
    use gitpoulpi_app::ref_rules::find_ref;
    let this = find_ref(refs, kind, name)?;
    match kind {
        RefRowKind::Local => {
            let upstream = this.upstream.as_deref();
            refs.iter()
                .filter_map(|r| match &r.kind {
                    RefKind::RemoteBranch { remote, name: n }
                        if n == name && n != "HEAD" && r.target == this.target =>
                    {
                        Some(format!("{remote}/{n}"))
                    }
                    _ => None,
                })
                .min_by_key(|d| (Some(d.as_str()) != upstream, !d.starts_with("origin/")))
                .map(|d| (d, RefRowKind::Remote))
        }
        RefRowKind::Remote => match &this.kind {
            RefKind::RemoteBranch { name: n, .. } => refs
                .iter()
                .any(|r| {
                    matches!(&r.kind, RefKind::LocalBranch { name: l } if l == n)
                        && r.target == this.target
                })
                .then(|| (n.clone(), RefRowKind::Local)),
            _ => None,
        },
        RefRowKind::Tag => None,
    }
}

/// Whether a ref drag that started on `source` (of kind `source_kind`) may
/// be dropped on the ref `candidate` of kind `kind`: a **local branch** on
/// another local branch (merge, rebase, interactive rebase, fast-forward
/// either way) or on a remote branch (push, pull request, catch up); a
/// **remote branch** on a local branch (merge, fast-forward, rebase, pull)
/// or another remote branch (pull request); a **tag** on any ref (move it
/// there, and for a local branch the two merges). Nothing can be dropped on
/// itself.
pub fn drop_is_valid(
    source: &str,
    source_kind: RefRowKind,
    candidate: &str,
    kind: RefRowKind,
) -> bool {
    if candidate == source && kind == source_kind {
        return false;
    }
    matches!(
        (source_kind, kind),
        (RefRowKind::Local, RefRowKind::Local | RefRowKind::Remote)
            | (RefRowKind::Remote, RefRowKind::Local | RefRowKind::Remote)
            | (RefRowKind::Tag, _)
    )
}

/// Whether a Log pill for `name` is the combined one (a local branch and its
/// remote-tracking branch at the same commit, one pill with both marks).
pub fn pill_is_combined(refs: &[Ref], name: &str, kind: RefRowKind) -> bool {
    kind == RefRowKind::Local && pill_twin(refs, kind, name).is_some()
}

/// [`drop_is_valid`] for pills that may be combined (`(name, kind,
/// combined)` each): valid when any pair the two pills stand for is, but
/// never a pill on itself.
pub fn drop_is_valid_combined(
    refs: &[Ref],
    source: (&str, RefRowKind, bool),
    candidate: (&str, RefRowKind, bool),
) -> bool {
    let ((s, sk, sc), (c, ck, cc)) = (source, candidate);
    if s == c && sk == ck {
        return false;
    }
    let twin = |n: &str, k, combined: bool| combined.then(|| pill_twin(refs, k, n)).flatten();
    let (st, ct) = (twin(s, sk, sc), twin(c, ck, cc));
    drop_is_valid(s, sk, c, ck)
        || st
            .as_ref()
            .is_some_and(|(n, k)| drop_is_valid(n, *k, c, ck))
        || ct
            .as_ref()
            .is_some_and(|(n, k)| drop_is_valid(s, sk, n, *k))
        || st
            .zip(ct)
            .is_some_and(|((sn, sk2), (cn, ck2))| drop_is_valid(&sn, sk2, &cn, ck2))
}

/// One ref a drop on a Log row can land on: what [`row_drop_targets`]
/// lists when the row carries several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropTarget {
    /// The sidebar name (`master`, `origin/master`, `v1.0`).
    pub name: String,
    pub kind: RefRowKind,
    /// A local branch and its remote-tracking twin at this commit, drawn
    /// as one pill: the drop stands for both.
    pub combined: bool,
    pub checked_out: bool,
}

/// The refs of the commit that the Log pill `primary` sits on, as drop
/// targets for `source` (name, kind, combined pill): only those that can
/// take the drop, the pill dropped on first, then the Log's own pill order
/// (checked-out branch, branches, remote branches, tags). A combined pill
/// is one entry. More than one entry means the drop must ask which ref it
/// meant: the row shows one name and a `+N` badge.
pub fn row_drop_targets(
    refs: &[Ref],
    primary: (&str, RefRowKind),
    source: (&str, RefRowKind, bool),
) -> Vec<DropTarget> {
    use gitpoulpi_app::ref_rules::find_ref;
    let Some(commit) = find_ref(refs, primary.1, primary.0).map(|r| r.target) else {
        return Vec::new();
    };
    let twins: Vec<String> = refs
        .iter()
        .filter(|r| r.target == commit)
        .filter_map(|r| match &r.kind {
            RefKind::LocalBranch { name } => pill_twin(refs, RefRowKind::Local, name).map(|t| t.0),
            _ => None,
        })
        .collect();
    let mut out: Vec<DropTarget> = refs
        .iter()
        .filter(|r| r.target == commit)
        .filter_map(|r| match &r.kind {
            RefKind::LocalBranch { name } => Some(DropTarget {
                combined: pill_is_combined(refs, name, RefRowKind::Local),
                name: name.clone(),
                kind: RefRowKind::Local,
                checked_out: r.is_head,
            }),
            RefKind::RemoteBranch { remote, name } => {
                let full = format!("{remote}/{name}");
                (!twins.contains(&full) && name != "HEAD").then_some(DropTarget {
                    name: full,
                    kind: RefRowKind::Remote,
                    combined: false,
                    checked_out: false,
                })
            }
            RefKind::Tag { name } => Some(DropTarget {
                name: name.clone(),
                kind: RefRowKind::Tag,
                combined: false,
                checked_out: false,
            }),
        })
        .filter(|t| drop_is_valid_combined(refs, source, (&t.name, t.kind, t.combined)))
        .collect();
    let rank = |t: &DropTarget| match (t.kind, t.checked_out) {
        (RefRowKind::Local, true) => 0u8,
        (RefRowKind::Local, false) => 1,
        (RefRowKind::Remote, _) => 2,
        (RefRowKind::Tag, _) => 3,
    };
    out.sort_by(|a, b| {
        let first = |t: &DropTarget| !(t.name == primary.0 && t.kind == primary.1);
        (first(a), rank(a), &a.name).cmp(&(first(b), rank(b), &b.name))
    });
    out
}

/// `op` and the kinds it needs: the target's kind, and the source's kind when
/// the op fixes it. A drop on a combined pill names one of its two refs; the
/// row picked says which one it meant.
fn needed_kinds(op: DropOp) -> (Option<RefRowKind>, Option<RefRowKind>) {
    use RefRowKind::{Local, Remote};
    match op {
        DropOp::Merge | DropOp::Rebase | DropOp::FastForward => (Some(Local), None),
        DropOp::FastForwardSource | DropOp::MergeIntoSource => (None, Some(Local)),
        DropOp::InteractiveRebase => (Some(Local), Some(Local)),
        DropOp::Pull => (Some(Local), Some(Remote)),
        DropOp::MergeTagIntoBranch | DropOp::MergeBranchIntoTag => (Some(Local), None),
        DropOp::Push | DropOp::PushAndPullRequest => (Some(Remote), Some(Local)),
        DropOp::PullRequest => (Some(Remote), None),
        DropOp::MoveTag | DropOp::MoveTagForced => (None, None),
    }
}

/// The pair `op` runs on when the dropped-on (or dragged) pill is combined:
/// each side swaps to its twin when `op` needs the other kind and the twin
/// exists. Unchanged otherwise, so a plain row behaves as it always did.
pub fn resolve_pair(
    op: DropOp,
    source: &str,
    source_kind: RefRowKind,
    target: &str,
    target_kind: RefRowKind,
    refs: &[Ref],
) -> (String, RefRowKind, String, RefRowKind) {
    let (want_target, want_source) = needed_kinds(op);
    let swap = |name: &str, kind: RefRowKind, want: Option<RefRowKind>| match want {
        Some(w) if w != kind => pill_twin(refs, kind, name).filter(|(_, k)| *k == w),
        _ => None,
    };
    let (target, target_kind) =
        swap(target, target_kind, want_target).unwrap_or((target.to_string(), target_kind));
    let (source, source_kind) =
        swap(source, source_kind, want_source).unwrap_or((source.to_string(), source_kind));
    (source, source_kind, target, target_kind)
}

/// What `op` does for this drop. `Err` is a status line saying why not.
/// `remotes` are the repository's remote names (to split `origin/x`),
/// `pull_mode` the Pull button's mode (a dropped remote branch pulls with it).
#[allow(clippy::too_many_arguments)]
pub fn plan_drop(
    op: DropOp,
    source: &str,
    source_kind: RefRowKind,
    target: &str,
    target_kind: RefRowKind,
    refs: &[Ref],
    graph: Option<&CommitGraph>,
    remotes: &[String],
    pull_mode: PullButtonMode,
) -> Result<DropPlan, String> {
    use gitpoulpi_app::ref_rules::{find_ref, tag_remotes};
    let (source, source_kind, target, target_kind) =
        resolve_pair(op, source, source_kind, target, target_kind, refs);
    let (source, target) = (source.as_str(), target.as_str());
    let src = find_ref(refs, source_kind, source).ok_or_else(|| gone(source))?;
    let tgt = find_ref(refs, target_kind, target).ok_or_else(|| gone(target))?;
    let head = head_branch(refs);
    match (op, source_kind, target_kind) {
        // Both directions merge `src` into the local branch `target`.
        (DropOp::Merge, _, RefRowKind::Local) => Ok(DropPlan::Submit(
            after_checkout(target, head.as_ref(), Action::Merge(src.clone())),
            msg::merging(source, target),
        )),
        (DropOp::Rebase, RefRowKind::Local, RefRowKind::Local) => Ok(DropPlan::Submit(
            after_checkout(source, head.as_ref(), Action::Rebase(tgt.clone())),
            msg::rebasing_source(source, target),
        )),
        (DropOp::Rebase, RefRowKind::Remote, RefRowKind::Local) => Ok(DropPlan::Submit(
            after_checkout(target, head.as_ref(), Action::Rebase(src.clone())),
            msg::rebasing_target(target, source),
        )),
        (DropOp::InteractiveRebase, RefRowKind::Local, RefRowKind::Local) => {
            graph.ok_or(msg::NO_HISTORY.get())?;
            let checkout = (head.as_ref().map(|h| h.name.as_str()) != Some(source))
                .then(|| source.to_string());
            Ok(DropPlan::Rebase(RebaseDrop {
                source: source.to_string(),
                source_tip: src.target,
                target_tip: tgt.target,
                checkout,
                target: target.to_string(),
            }))
        }
        (DropOp::MoveTag | DropOp::MoveTagForced, RefRowKind::Tag, _) => {
            // Where the tag lives besides here: the remote keeps its old
            // position until the owner pushes (the tag turns `differs`).
            let remotes = tag_remotes(src);
            let said = if remotes.is_empty() {
                msg::moving_tag(source, target)
            } else {
                msg::moving_tag_remote(source, target, remotes.join(", "))
            };
            Ok(DropPlan::Submit(
                Action::TagMove {
                    name: source.to_string(),
                    target: tgt.target,
                    force: op == DropOp::MoveTagForced,
                    target_label: target.to_string(),
                    remotes,
                },
                said,
            ))
        }
        (DropOp::MergeTagIntoBranch, RefRowKind::Tag, RefRowKind::Local) => Ok(DropPlan::Submit(
            after_checkout(target, head.as_ref(), Action::Merge(src.clone())),
            msg::merging(source, target),
        )),
        (DropOp::MergeBranchIntoTag, RefRowKind::Tag, RefRowKind::Local) => Ok(DropPlan::Submit(
            Action::TagMergeBranch {
                name: source.to_string(),
                branch: target.to_string(),
            },
            msg::merging_into_tag(target, source),
        )),
        (DropOp::FastForward, _, RefRowKind::Local) => Ok(DropPlan::Submit(
            Action::FastForward {
                branch: target.to_string(),
                target: src.target,
                target_label: source.to_string(),
                checkout: false,
                commits: 0,
            },
            gitpoulpi_i18n::msg::menu_ref::fast_forwarding(target, source),
        )),
        (DropOp::FastForwardSource, RefRowKind::Local, RefRowKind::Local | RefRowKind::Remote) => {
            Ok(DropPlan::Submit(
                Action::FastForward {
                    branch: source.to_string(),
                    target: tgt.target,
                    target_label: target.to_string(),
                    checkout: false,
                    commits: 0,
                },
                gitpoulpi_i18n::msg::menu_ref::fast_forwarding(source, target),
            ))
        }
        (DropOp::MergeIntoSource, RefRowKind::Local, RefRowKind::Local | RefRowKind::Remote) => {
            Ok(DropPlan::Submit(
                after_checkout(source, head.as_ref(), Action::Merge(tgt.clone())),
                msg::merging(target, source),
            ))
        }
        (DropOp::PullRequest, _, RefRowKind::Remote) => {
            pull_request_drop(source, source_kind, target, target_kind, refs, remotes)
                .ok_or_else(|| msg::cannot_drop(source, target))?
                .map(DropPlan::PullRequest)
        }
        (DropOp::PushAndPullRequest, RefRowKind::Local, RefRowKind::Remote) => {
            let pr = push_pull_request_drop(source, target, refs, remotes)
                .ok_or_else(|| msg::cannot_drop(source, target))?;
            let branch = HeadBranch {
                name: source.to_string(),
                upstream: src.upstream.clone(),
            };
            Ok(DropPlan::PushThenPullRequest(
                push_action(&pr.remote, &branch, false),
                gitpoulpi_i18n::msg::menu_ref::pushing(source, &pr.remote),
                pr,
            ))
        }
        (DropOp::Push, RefRowKind::Local, RefRowKind::Remote) => {
            let (remote, _) = gitpoulpi_core::domain::split_remote_ref(target, remotes)
                .ok_or_else(|| msg::not_on_remote(target))?;
            let branch = HeadBranch {
                name: source.to_string(),
                upstream: src.upstream.clone(),
            };
            Ok(DropPlan::Submit(
                push_action(&remote, &branch, false),
                gitpoulpi_i18n::msg::menu_ref::pushing(source, &remote),
            ))
        }
        (DropOp::Pull, RefRowKind::Remote, RefRowKind::Local) => {
            let branch = HeadBranch {
                name: target.to_string(),
                upstream: tgt.upstream.clone(),
            };
            let (pull, said) = pull_action(pull_mode, Some(&branch), None)?;
            Ok(DropPlan::Submit(
                after_checkout(target, head.as_ref(), pull),
                said,
            ))
        }
        _ => Err(msg::cannot_drop(source, target)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::RefVisibility;

    fn branch(name: &str, n: u8, is_head: bool) -> Ref {
        Ref {
            kind: RefKind::LocalBranch { name: name.into() },
            target: Oid([n; 20]),
            visibility: RefVisibility::Shown,
            is_head,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn plan(op: DropOp, source: &str, target: &str, refs: &[Ref]) -> Result<DropPlan, String> {
        plan_drop(
            op,
            source,
            RefRowKind::Local,
            target,
            RefRowKind::Local,
            refs,
            None,
            &[],
            PullButtonMode::Merge,
        )
    }

    fn at(kind: RefKind, n: u8) -> Ref {
        Ref {
            kind,
            ..branch("x", n, false)
        }
    }

    /// The refs of a multi-ref Log row a drop can land on: the dropped-on
    /// pill first, the rest in pill order, a combined pill once, refs that
    /// cannot take the drop (the dragged ref itself) left out.
    #[test]
    fn a_multi_ref_row_lists_its_drop_targets_dropped_on_pill_first() {
        let remote = |r: &str, n: &str| RefKind::RemoteBranch {
            remote: r.into(),
            name: n.into(),
        };
        let mut refs = vec![
            branch("fix_mentions", 5, false),
            branch("master", 5, false),
            branch("test", 4, false),
            at(remote("origin", "master"), 5),
            at(remote("origin", "other"), 5),
            at(RefKind::Tag { name: "v1".into() }, 5),
        ];
        refs[1].upstream = Some("origin/master".into());
        let names = |source: (&str, RefRowKind, bool)| -> Vec<(String, RefRowKind, bool)> {
            row_drop_targets(&refs, ("fix_mentions", RefRowKind::Local), source)
                .into_iter()
                .map(|t| (t.name, t.kind, t.combined))
                .collect()
        };
        assert_eq!(
            names(("test", RefRowKind::Local, false)),
            vec![
                ("fix_mentions".to_string(), RefRowKind::Local, false),
                ("master".to_string(), RefRowKind::Local, true),
                ("origin/other".to_string(), RefRowKind::Remote, false),
            ],
            "a branch cannot drop on a tag; origin/master is master's pill"
        );
        // A tag can land on every one of them, the other tag included.
        assert_eq!(names(("v0", RefRowKind::Tag, false)).len(), 4);
        // Dragging one of the row's own refs: never a target of itself.
        assert!(!names(("master", RefRowKind::Local, false))
            .iter()
            .any(|(n, k, _)| n == "master" && *k == RefRowKind::Local));
    }

    #[test]
    fn merging_into_a_branch_checks_it_out_first_unless_it_is_checked_out() {
        let refs = vec![branch("main", 1, true), branch("feat", 2, false)];
        let Ok(DropPlan::Submit(Action::Merge(_), _)) = plan(DropOp::Merge, "feat", "main", &refs)
        else {
            panic!("main is checked out: a plain merge");
        };
        let Ok(DropPlan::Submit(Action::CheckoutThen { branch, .. }, _)) =
            plan(DropOp::Merge, "main", "feat", &refs)
        else {
            panic!("feat is not checked out: a checkout first");
        };
        assert_eq!(branch, "feat");
    }

    /// The dragged branch moves: fast-forwarded to the target without a
    /// checkout, or the target merged into it after checking it out.
    #[test]
    fn the_source_side_ops_move_the_dragged_branch() {
        let refs = vec![branch("main", 1, true), branch("test", 2, false)];
        let Ok(DropPlan::Submit(
            Action::FastForward {
                branch,
                target,
                target_label,
                checkout,
                ..
            },
            _,
        )) = plan(DropOp::FastForwardSource, "test", "main", &refs)
        else {
            panic!("a fast-forward of the dragged branch");
        };
        assert_eq!(
            (branch.as_str(), target, target_label.as_str(), checkout),
            ("test", Oid([1; 20]), "main", false)
        );
        let Ok(DropPlan::Submit(Action::CheckoutThen { branch, then }, _)) =
            plan(DropOp::MergeIntoSource, "test", "main", &refs)
        else {
            panic!("test is not checked out: a checkout first");
        };
        assert_eq!(branch, "test");
        assert!(matches!(*then, Action::Merge(r) if r.target == Oid([1; 20])));
        // The dragged branch checked out: a plain merge into it.
        let Ok(DropPlan::Submit(Action::Merge(r), _)) =
            plan(DropOp::MergeIntoSource, "main", "test", &refs)
        else {
            panic!("main is checked out: a plain merge");
        };
        assert_eq!(r.target, Oid([2; 20]));
    }

    #[test]
    fn a_vanished_ref_and_an_impossible_pair_are_refused() {
        let refs = vec![branch("main", 1, true)];
        assert!(plan(DropOp::Merge, "gone", "main", &refs).is_err());
        assert!(plan(DropOp::Push, "main", "main", &refs).is_err());
    }

    #[test]
    fn an_interactive_rebase_needs_the_loaded_history() {
        let refs = vec![branch("main", 1, true), branch("feat", 2, false)];
        assert!(plan(DropOp::InteractiveRebase, "feat", "main", &refs).is_err());
    }

    #[test]
    fn push_goes_direct_asks_or_refuses() {
        let new_branch = HeadBranch {
            name: "feature".into(),
            upstream: None,
        };
        match push_plan(
            PushBehavior::Direct,
            Some(&new_branch),
            Some("origin"),
            true,
        ) {
            PushPlan::Direct(Action::Push { remote, opts }, _) => {
                assert_eq!(remote, "origin");
                assert!(opts.set_upstream, "a first push sets the upstream");
                assert!(!opts.force_with_lease);
                assert_eq!(opts.branch.as_deref(), Some("feature"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            push_plan(PushBehavior::Ask, Some(&new_branch), Some("origin"), true),
            PushPlan::Ask
        );
        assert_eq!(
            push_plan(PushBehavior::Direct, Some(&new_branch), None, true),
            PushPlan::Ask,
            "no default remote: ask rather than guess"
        );
        assert!(matches!(
            push_plan(PushBehavior::Direct, None, Some("origin"), true),
            PushPlan::Refuse(_)
        ));
        assert!(matches!(
            push_plan(PushBehavior::Direct, Some(&new_branch), None, false),
            PushPlan::Refuse(_)
        ));
    }

    fn remote_branch(remote: &str, name: &str, n: u8) -> Ref {
        Ref {
            kind: RefKind::RemoteBranch {
                remote: remote.into(),
                name: name.into(),
            },
            target: Oid([n; 20]),
            visibility: RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn pr(
        source: &str,
        source_kind: RefRowKind,
        target: &str,
        refs: &[Ref],
    ) -> Option<Result<PrDrop, String>> {
        let remotes = ["origin".to_string(), "fork".to_string()];
        pull_request_drop(
            source,
            source_kind,
            target,
            RefRowKind::Remote,
            refs,
            &remotes,
        )
    }

    #[test]
    fn a_remote_branch_on_another_branch_of_its_remote_starts_a_request() {
        let refs = vec![
            remote_branch("origin", "main", 1),
            remote_branch("origin", "desktop", 2),
            remote_branch("fork", "main", 3),
            remote_branch("origin", "HEAD", 1),
        ];
        let Some(Ok(found)) = pr("origin/main", RefRowKind::Remote, "origin/desktop", &refs) else {
            panic!("same remote, two branches: a request");
        };
        assert_eq!(found.remote, "origin");
        assert_eq!(found.source_branch, "main");
        assert_eq!(found.target_branch, "desktop");
        assert_eq!(found.local_branch, None);
        // Another remote, the same branch, a HEAD pointer: nothing.
        assert!(pr("origin/main", RefRowKind::Remote, "fork/main", &refs).is_none());
        assert!(pr("origin/main", RefRowKind::Remote, "origin/main", &refs).is_none());
        assert!(pr("origin/main", RefRowKind::Remote, "origin/HEAD", &refs).is_none());
        // A tag or a local target is not a request target.
        assert!(pull_request_drop(
            "origin/main",
            RefRowKind::Remote,
            "desktop",
            RefRowKind::Local,
            &refs,
            &["origin".to_string()]
        )
        .is_none());
    }

    #[test]
    fn a_local_branch_needs_its_upstream_on_the_targets_remote() {
        let mut feat = branch("feat", 5, false);
        let refs_unpushed = vec![feat.clone(), remote_branch("origin", "main", 1)];
        let Some(Err(why)) = pr("feat", RefRowKind::Local, "origin/main", &refs_unpushed) else {
            panic!("no upstream: offered but refused with the reason");
        };
        assert!(why.contains("feat"), "{why}");

        feat.upstream = Some("origin/feat".into());
        let refs = vec![feat.clone(), remote_branch("origin", "main", 1)];
        let Some(Ok(found)) = pr("feat", RefRowKind::Local, "origin/main", &refs) else {
            panic!("pushed: a request");
        };
        assert_eq!(found.source_branch, "feat");
        assert_eq!(found.target_branch, "main");
        assert_eq!(found.local_branch.as_deref(), Some("feat"));
        // Dropped on its own upstream (the same remote branch): nothing.
        assert!(pr("feat", RefRowKind::Local, "origin/feat", &refs).is_none());
        // Its upstream is on another remote: nothing offered.
        assert!(pr("feat", RefRowKind::Local, "fork/main", &refs).is_none());
        // Local on local has no request here.
        assert!(pull_request_drop(
            "feat",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &refs,
            &["origin".to_string()]
        )
        .is_none());
    }

    #[test]
    fn the_request_drop_plans_to_the_form_and_refuses_other_pairs() {
        let refs = vec![
            remote_branch("origin", "main", 1),
            remote_branch("origin", "desktop", 2),
        ];
        let remotes = ["origin".to_string()];
        let planned = plan_drop(
            DropOp::PullRequest,
            "origin/main",
            RefRowKind::Remote,
            "origin/desktop",
            RefRowKind::Remote,
            &refs,
            None,
            &remotes,
            PullButtonMode::Merge,
        );
        assert!(matches!(planned, Ok(DropPlan::PullRequest(p)) if p.target_branch == "desktop"));
        assert!(plan_drop(
            DropOp::PullRequest,
            "origin/main",
            RefRowKind::Remote,
            "origin/main",
            RefRowKind::Remote,
            &refs,
            None,
            &remotes,
            PullButtonMode::Merge,
        )
        .is_err());
    }

    #[test]
    fn push_and_request_pushes_to_the_targets_remote_then_names_the_pair() {
        let refs = vec![
            branch("feature/x", 5, false),
            remote_branch("origin", "main", 1),
        ];
        let remotes = ["origin".to_string()];
        let planned = plan_drop(
            DropOp::PushAndPullRequest,
            "feature/x",
            RefRowKind::Local,
            "origin/main",
            RefRowKind::Remote,
            &refs,
            None,
            &remotes,
            PullButtonMode::Merge,
        );
        let Ok(DropPlan::PushThenPullRequest(Action::Push { remote, opts }, _, pr)) = planned
        else {
            panic!("{planned:?}");
        };
        assert_eq!(remote, "origin");
        assert!(opts.set_upstream, "no upstream yet: the push sets it");
        assert_eq!(pr.source_branch, "feature/x");
        assert_eq!(pr.target_branch, "main");
        // The branch itself as the target, or a vanished source: refused.
        assert!(push_pull_request_drop("main", "origin/main", &refs, &remotes).is_none());
        assert!(push_pull_request_drop("gone", "origin/main", &refs, &remotes).is_none());
    }

    #[test]
    fn a_combined_pill_resolves_to_the_half_the_row_needs() {
        // `main` and `origin/main` on one commit (one pill), `feat` elsewhere.
        let refs = vec![
            branch("main", 1, true),
            remote_branch("origin", "main", 1),
            branch("feat", 5, false),
        ];
        let remotes = ["origin".to_string()];
        assert_eq!(
            pill_twin(&refs, RefRowKind::Local, "main"),
            Some(("origin/main".into(), RefRowKind::Remote))
        );
        assert_eq!(
            pill_twin(&refs, RefRowKind::Remote, "origin/main"),
            Some(("main".into(), RefRowKind::Local))
        );
        assert_eq!(pill_twin(&refs, RefRowKind::Local, "feat"), None);
        // The pill arrives as the local half: a push row runs on its remote
        // half, a merge row on the local one.
        let pushed = plan_drop(
            DropOp::Push,
            "feat",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &refs,
            None,
            &remotes,
            PullButtonMode::Merge,
        );
        let Ok(DropPlan::Submit(Action::Push { remote, .. }, _)) = pushed else {
            panic!("{pushed:?}");
        };
        assert_eq!(remote, "origin");
        let merged = plan_drop(
            DropOp::Merge,
            "feat",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &refs,
            None,
            &remotes,
            PullButtonMode::Merge,
        );
        assert!(matches!(merged, Ok(DropPlan::Submit(Action::Merge(_), _))));
        // Without a twin at the same commit nothing is swapped: still refused.
        let diverged = vec![
            branch("main", 1, true),
            remote_branch("origin", "main", 2),
            branch("feat", 5, false),
        ];
        assert!(plan_drop(
            DropOp::Push,
            "feat",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &diverged,
            None,
            &remotes,
            PullButtonMode::Merge,
        )
        .is_err());
    }
}
