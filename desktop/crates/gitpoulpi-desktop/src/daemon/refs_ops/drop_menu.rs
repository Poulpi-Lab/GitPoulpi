//! Drag and drop of refs: what dropping one ref on another offers, and what each offer does. The table is
//! the terminal UI's (`ref_drop.rs`), over the shared decisions (`gitpoulpi_link::ref_drop`):
//!
//! | dragged -> target | rows |
//! |---|---|
//! | local X -> local Y | Merge X into Y, Rebase X onto Y, Interactive rebase X onto Y, Fast-forward Y to X, Merge Y into X, Fast-forward X to Y |
//! | local X -> remote R | Push X to R's remote; Start a pull request into R from X (R on X's remote); Push X and start a pull request; Merge R into X, Fast-forward X to R |
//! | remote A -> remote B (one remote) | Start a pull request into B from A |
//! | remote R -> local Y | Merge R into Y, Rebase Y onto R, Fast-forward Y to R, Pull (when R is Y's upstream) |
//! | tag T -> any ref | Move T here (or the same row marked "not a fast-forward") |
//! | tag T -> local Y | also Merge T into Y, and (below a rule) Merge Y into T and move T |
//!
//! Which side moves comes from the ancestry of the pair: when the dragged branch is behind the target, the
//! rows that move the *dragged* branch (Fast-forward X to Y, Merge Y into X) come first; otherwise the rows
//! that move the target do. A row that cannot apply stays, grayed out with its reason (diverged, already
//! ahead, already contains, nothing to replay), never hidden.

use gitpoulpi_app::ref_rules::{ff_verdict, FfVerdict, MergeLabel};
use gitpoulpi_config::PullButtonMode;
use gitpoulpi_core::domain::MergeFastForward;

use super::*;

pub use gitpoulpi_link::ref_drop::DropOp;

/// One row of the menu a drop opens (`op: None` is a rule).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropRow {
    pub op: Option<DropOp>,
    pub glyph: &'static str,
    pub label: String,
    /// Why the row is grayed out.
    pub why: Option<String>,
}

impl DropRow {
    fn offer(op: DropOp, glyph: &'static str, label: String) -> Self {
        Self {
            op: Some(op),
            glyph,
            label,
            why: None,
        }
    }

    fn refused(op: DropOp, glyph: &'static str, label: String, why: String) -> Self {
        Self {
            why: Some(why),
            ..Self::offer(op, glyph, label)
        }
    }

    fn rule() -> Self {
        Self {
            op: None,
            glyph: "",
            label: String::new(),
            why: None,
        }
    }
}

/// Whether `source` dropped on `target` offers anything: a local branch on a local or remote one, a
/// remote branch on a local one or (to start a pull request) on another remote one, a tag on any ref; never a ref on itself.
pub fn drop_is_valid(source: &RefTarget, target: &RefTarget) -> bool {
    let (Some(from), Some(to)) = (source.kind(), target.kind()) else {
        return false;
    };
    gitpoulpi_link::ref_drop::drop_is_valid(&source.name(), from, &target.name(), to)
}

/// The rows a drop offers, in the terminal UI's order; empty when the pair is not a valid drop.
pub fn drop_rows(snap: &Snapshot, source: &RefTarget, target: &RefTarget) -> Vec<DropRow> {
    use msg::menu_drop as m;
    if !drop_is_valid(source, target) {
        return Vec::new();
    }
    let (Some(from), Some(to)) = (source.kind(), target.kind()) else {
        return Vec::new();
    };
    let (s, t) = (source.name(), target.name());
    let (src, tgt) = (snap.find(source), snap.find(target));
    let graph = snap.graph.as_ref();
    let policy = snap.merge_ff;
    // Fast-forward grays out with the reason, like the ref menu's rows. `verdict`: can the target move
    // forward to the dragged ref; `back`: can the dragged ref move forward to the target.
    let (verdict, back) = match (graph, tgt, src) {
        (Some(g), Some(t), Some(s)) => (
            ff_verdict(g, t.target, s.target),
            ff_verdict(g, s.target, t.target),
        ),
        _ => (FfVerdict::Unknown, FfVerdict::Unknown),
    };
    // A Merge row into `into` of `from`, worded for what the fast-forward policy makes of it (`v`: can
    // `into` move forward to `from`), grayed out when `into` already has every commit of `from`.
    let merge_entry = |from: &str, into: &str, v: FfVerdict, op: DropOp| {
        let label = match MergeLabel::of(policy, v) {
            MergeLabel::Plain => m::merge_into(from, into),
            MergeLabel::NewCommit => m::merge_into_commit(from, into),
            MergeLabel::FastForwards => m::merge_into_ff(from, into),
            MergeLabel::FastForwardOnly => m::merge_into_ff_only(from, into),
        };
        match v {
            FfVerdict::Ahead | FfVerdict::AlreadyThere => {
                DropRow::refused(op, "\u{21C6}", label, m::already_merged(into, from))
            }
            FfVerdict::Diverged if policy == MergeFastForward::Only => {
                DropRow::refused(op, "\u{21C6}", label, v.refusal(into).unwrap_or_default())
            }
            _ => DropRow::offer(op, "\u{21C6}", label),
        }
    };
    // The Merge row says what the fast-forward policy will make of this pair.
    let merge_row = || merge_entry(&s, &t, verdict, DropOp::Merge);
    let fast_forward = || {
        let label = msg::menu_ref::fast_forward(&t, &s);
        match verdict.refusal(&t) {
            Some(why) => DropRow::refused(DropOp::FastForward, "\u{21A0}", label, why),
            None => DropRow::offer(DropOp::FastForward, "\u{21A0}", label),
        }
    };
    // The rows that move the dragged local branch instead of the target.
    let merge_into_source = || merge_entry(&t, &s, back, DropOp::MergeIntoSource);
    let ff_source = || {
        let label = msg::menu_ref::fast_forward(&s, &t);
        match back.refusal(&s) {
            Some(why) => DropRow::refused(DropOp::FastForwardSource, "\u{21A0}", label, why),
            None => DropRow::offer(DropOp::FastForwardSource, "\u{21A0}", label),
        }
    };
    // The dragged branch is behind the target: moving it is the point.
    let source_behind = back == FfVerdict::Possible;
    match (from, to) {
        (RefRowKind::Tag, _) => {
            // Is the tag's commit an ancestor of the target? Then moving it is a fast-forward and the row is
            // plain; otherwise the row is still there, flagged, because moving it anyway is the owner's call.
            // A tag already on the target's commit has nothing to move.
            let move_verdict = back;
            let mut rows = vec![match move_verdict {
                FfVerdict::AlreadyThere => DropRow::refused(
                    DropOp::MoveTag,
                    "\u{21A0}",
                    m::move_tag_here(&s),
                    move_verdict.refusal(&t).unwrap_or_default(),
                ),
                FfVerdict::Ahead | FfVerdict::Diverged => {
                    DropRow::offer(DropOp::MoveTagForced, "\u{21A0}", m::move_tag_not_ff(&s))
                }
                FfVerdict::Possible | FfVerdict::Unknown => {
                    DropRow::offer(DropOp::MoveTag, "\u{21A0}", m::move_tag_here(&s))
                }
            }];
            if to == RefRowKind::Local {
                rows.push(DropRow::offer(
                    DropOp::MergeTagIntoBranch,
                    "\u{21C6}",
                    m::merge_tag_into(&s, &t),
                ));
                rows.push(DropRow::rule());
                rows.push(DropRow::offer(
                    DropOp::MergeBranchIntoTag,
                    "\u{21C6}",
                    m::merge_into_tag(&t, &s),
                ));
            }
            rows
        }
        (RefRowKind::Local, RefRowKind::Local) => {
            let rebase = DropRow::offer(DropOp::Rebase, "\u{27F3}", m::rebase_onto(&s, &t));
            let interactive_label = m::rebase_interactive(&s, &t);
            // Nothing of the dragged branch is missing from the target.
            let interactive = match back {
                FfVerdict::Possible | FfVerdict::AlreadyThere => DropRow::refused(
                    DropOp::InteractiveRebase,
                    "\u{2261}",
                    interactive_label,
                    m::nothing_to_replay(&s),
                ),
                _ => DropRow::offer(DropOp::InteractiveRebase, "\u{2261}", interactive_label),
            };
            if source_behind {
                vec![
                    ff_source(),
                    merge_into_source(),
                    rebase,
                    interactive,
                    DropRow::rule(),
                    merge_row(),
                    fast_forward(),
                ]
            } else {
                vec![
                    merge_row(),
                    rebase,
                    interactive,
                    fast_forward(),
                    DropRow::rule(),
                    merge_into_source(),
                    ff_source(),
                ]
            }
        }
        (RefRowKind::Local, RefRowKind::Remote) => {
            let mut rows = vec![DropRow::offer(DropOp::Push, "\u{21E7}", m::push_to(&s, &t))];
            let mut requests: Vec<DropRow> =
                pull_request_row(snap, source, target).into_iter().collect();
            let names = remote_names_of(snap);
            if let Some(pr) =
                gitpoulpi_link::ref_drop::push_pull_request_drop(&s, &t, &snap.refs, &names)
            {
                let label = m::push_start_pr(&s, &t);
                requests.push(match drop_reason(snap, &pr) {
                    Some(why) => {
                        DropRow::refused(DropOp::PushAndPullRequest, "\u{21E7}", label, why)
                    }
                    None => DropRow::offer(DropOp::PushAndPullRequest, "\u{21E7}", label),
                });
            }
            if !requests.is_empty() {
                rows.push(DropRow::rule());
                rows.extend(requests);
            }
            // Bring the dragged branch up to the remote one: first when it is behind, after the push and
            // requests otherwise.
            let moves = [ff_source(), merge_into_source()];
            if source_behind {
                rows.splice(0..0, moves.into_iter().chain([DropRow::rule()]));
            } else {
                rows.push(DropRow::rule());
                rows.extend(moves.into_iter().rev());
            }
            rows
        }
        // Two branches of one remote: the only thing to do is ask the host to merge one into the other.
        (RefRowKind::Remote, RefRowKind::Remote) => {
            pull_request_row(snap, source, target).into_iter().collect()
        }
        (RefRowKind::Remote, RefRowKind::Local) => {
            let mut rows = vec![
                merge_row(),
                DropRow::offer(DropOp::Rebase, "\u{27F3}", m::rebase_target_onto(&t, &s)),
                fast_forward(),
            ];
            // A pull only means something from the branch's own upstream.
            if tgt.and_then(|r| r.upstream.as_deref()) == Some(s.as_str()) {
                rows.push(DropRow::offer(
                    DropOp::Pull,
                    "\u{21E9}",
                    m::pull_into(&s, &t),
                ));
            }
            rows
        }
        _ => Vec::new(),
    }
}

/// The repository's remote names: the Refs pane's remotes when known, else those the refs mention.
fn remote_names_of(snap: &Snapshot) -> Vec<String> {
    match &snap.remotes {
        Some(remotes) => remotes.iter().map(|r| r.name.clone()).collect(),
        None => snap.remote_names(),
    }
}

/// Why the request a drop starts is blocked (host not recognized, remote gone), or `None`.
fn drop_reason(snap: &Snapshot, pr: &gitpoulpi_link::ref_drop::PrDrop) -> Option<String> {
    // Remotes not read yet: nothing to refuse on (the ref menu's rule for its own request row).
    let remotes = snap.remotes.as_ref()?;
    gitpoulpi_link::pr_seed::drop_pull_request_reason(
        pr,
        remotes,
        &gitpoulpi_link::pr_seed::load_integrations(),
    )
}

/// The "Start a pull request" row of a drop, when the pair has one: grayed with the reason when the
/// request cannot start (the terminal UI's `pull_request_row`).
fn pull_request_row(snap: &Snapshot, source: &RefTarget, target: &RefTarget) -> Option<DropRow> {
    let (from, to) = (source.kind()?, target.kind()?);
    let (s, t) = (source.name(), target.name());
    let found = gitpoulpi_link::ref_drop::pull_request_drop(
        &s,
        from,
        &t,
        to,
        &snap.refs,
        &remote_names_of(snap),
    )?;
    let label = msg::menu_drop::start_pr(&t, &s);
    Some(match found {
        Err(why) => DropRow::refused(DropOp::PullRequest, "\u{21F1}", label, why),
        Ok(pr) => match drop_reason(snap, &pr) {
            Some(why) => DropRow::refused(DropOp::PullRequest, "\u{21F1}", label, why),
            None => DropRow::offer(DropOp::PullRequest, "\u{21F1}", label),
        },
    })
}

/// What a chosen drop row does: the shared decision (`gitpoulpi_link::ref_drop::plan_drop`) as a [`Plan`].
pub fn drop_plan(
    snap: &Snapshot,
    op: DropOp,
    source: &RefTarget,
    target: &RefTarget,
    pull_mode: PullButtonMode,
) -> Plan {
    use gitpoulpi_link::ref_drop::{plan_drop, DropPlan};
    let (s, t) = (source.name(), target.name());
    let (Some(from), Some(to)) = (source.kind(), target.kind()) else {
        return Plan::Say(msg::menu_drop::cannot_drop(&s, &t));
    };
    match plan_drop(
        op,
        &s,
        from,
        &t,
        to,
        &snap.refs,
        snap.graph.as_ref(),
        &snap.remote_names(),
        pull_mode,
    ) {
        Ok(DropPlan::Submit(action, said)) => Plan::submit(action, said),
        Ok(DropPlan::Rebase(drop)) => Plan::InteractiveRebase(drop),
        Ok(DropPlan::PullRequest(pr)) => Plan::PullRequest(pr),
        Ok(DropPlan::PushThenPullRequest(action, said, pr)) => {
            Plan::PushThenPullRequest { action, said, pr }
        }
        Err(why) => Plan::Say(why),
    }
}

/// Whether either side of a drop is a combined Log pill (a local branch and its remote-tracking branch at
/// one commit, drawn as one pill), so the drop stands for both refs (the terminal UI's `Combined`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Combined {
    pub source: bool,
    pub target: bool,
}

/// Whether a pill for `target` is the combined one: a local branch with its remote-tracking branch at the
/// same commit (`gitpoulpi_link::ref_drop::pill_twin`).
pub fn pill_is_combined(snap: &Snapshot, target: &RefTarget) -> bool {
    matches!(target, RefTarget::Local(_)) && twin(snap, target).is_some()
}

/// The other half of a combined pill.
fn twin(snap: &Snapshot, target: &RefTarget) -> Option<RefTarget> {
    let kind = target.kind()?;
    gitpoulpi_link::ref_drop::pill_twin(&snap.refs, kind, &target.name())
        .map(|(name, kind)| RefTarget::of_kind(kind, &name))
}

/// [`drop_is_valid`] for pills that may be combined: valid when any pair the two pills stand for is, but
/// never a pill on itself (the terminal UI's `ref_drop_is_valid_combined`).
pub fn drop_is_valid_combined(
    snap: &Snapshot,
    source: &RefTarget,
    target: &RefTarget,
    combined: Combined,
) -> bool {
    if source == target {
        return false;
    }
    let half = |t: &RefTarget, on: bool| on.then(|| twin(snap, t)).flatten();
    let (st, ct) = (half(source, combined.source), half(target, combined.target));
    drop_is_valid(source, target)
        || st.as_ref().is_some_and(|s| drop_is_valid(s, target))
        || ct.as_ref().is_some_and(|c| drop_is_valid(source, c))
        || st.zip(ct).is_some_and(|(s, c)| drop_is_valid(&s, &c))
}

/// [`drop_rows`] for pills that may be combined: the rows of every (source, target) pair the pills stand
/// for, joined into one menu with a rule between the groups (local target rows first, then the remote
/// ones). A row that a pair repeats (the same operation, or the same grayed reason) is listed once, the
/// first pair's wording winning (the terminal UI's `drop_menu_entries_combined`).
pub fn drop_rows_combined(
    snap: &Snapshot,
    source: &RefTarget,
    target: &RefTarget,
    combined: Combined,
) -> Vec<DropRow> {
    if !combined.source && !combined.target {
        return drop_rows(snap, source, target);
    }
    let sides = |t: &RefTarget, on: bool| {
        let mut v = vec![t.clone()];
        if on {
            v.extend(twin(snap, t));
        }
        v
    };
    let mut targets = sides(target, combined.target);
    targets.sort_by_key(|t| t.kind() != Some(RefRowKind::Local));
    let sources = sides(source, combined.source);
    let mut seen_ops: Vec<DropOp> = Vec::new();
    let mut seen_labels: Vec<String> = Vec::new();
    let mut out: Vec<DropRow> = Vec::new();
    for t in &targets {
        let mut group: Vec<DropRow> = Vec::new();
        for (i, s) in sources.iter().enumerate() {
            for row in drop_rows(snap, s, t) {
                match (row.op, row.why.is_some()) {
                    (Some(op), false) => {
                        if seen_ops.contains(&op) {
                            continue;
                        }
                        seen_ops.push(op);
                    }
                    // A grayed row of the source's other half repeats the first half's (same request,
                    // same reason).
                    (Some(_), true) if i > 0 => continue,
                    (Some(_), true) => {
                        if seen_labels.contains(&row.label) {
                            continue;
                        }
                        seen_labels.push(row.label.clone());
                    }
                    (None, _) => {}
                }
                group.push(row);
            }
        }
        // The pushed half of a combined source can start the request now: the other half's grayed "push
        // first" row is then out of date.
        if group
            .iter()
            .any(|r| r.op == Some(DropOp::PullRequest) && r.why.is_none())
        {
            group.retain(|r| !(r.why.is_some() && r.glyph == "\u{21F1}"));
        }
        // Rules only between rows.
        while group.first().is_some_and(|r| r.op.is_none()) {
            group.remove(0);
        }
        while group.last().is_some_and(|r| r.op.is_none()) {
            group.pop();
        }
        if !group.is_empty() {
            if !out.is_empty() {
                out.push(DropRow::rule());
            }
            out.extend(group);
        }
    }
    out
}
