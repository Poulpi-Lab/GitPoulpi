//! Drag and drop of refs: what dropping one ref on another offers, and what each offer does. The table is
//! the terminal UI's (`ref_drop.rs`), over the shared decisions (`gitpoulpi_link::ref_drop`):
//!
//! | dragged -> target | rows |
//! |---|---|
//! | local X -> local Y | Merge X into Y, Rebase X onto Y, Interactive rebase X onto Y, Fast-forward Y to X |
//! | local X -> remote R | Push X to R's remote; Start a pull request into R from X (R on X's remote); Push X and start a pull request |
//! | remote A -> remote B (one remote) | Start a pull request into B from A |
//! | remote R -> local Y | Merge R into Y, Rebase Y onto R, Fast-forward Y to R, Pull (when R is Y's upstream) |
//! | tag T -> any ref | Move T here (or the same row marked "not a fast-forward") |
//! | tag T -> local Y | also Merge T into Y, and (below a rule) Merge Y into T and move T |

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
    if source == target {
        return false;
    }
    let (Some(from), Some(to)) = (source.kind(), target.kind()) else {
        return false;
    };
    matches!(
        (from, to),
        (RefRowKind::Local, RefRowKind::Local | RefRowKind::Remote)
            | (RefRowKind::Remote, RefRowKind::Local | RefRowKind::Remote)
            | (RefRowKind::Tag, _)
    )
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
    // Fast-forward grays out with the reason, like the ref menu's rows.
    let verdict = match (graph, tgt, src) {
        (Some(g), Some(t), Some(s)) => ff_verdict(g, t.target, s.target),
        _ => FfVerdict::Unknown,
    };
    // The Merge row says what the fast-forward policy will make of this pair.
    let merge_row = || {
        let label = match MergeLabel::of(policy, verdict) {
            MergeLabel::Plain => m::merge_into(&s, &t),
            MergeLabel::NewCommit => m::merge_into_commit(&s, &t),
            MergeLabel::FastForwards => m::merge_into_ff(&s, &t),
            MergeLabel::FastForwardOnly => m::merge_into_ff_only(&s, &t),
        };
        match verdict {
            FfVerdict::Diverged if policy == MergeFastForward::Only => DropRow::refused(
                DropOp::Merge,
                "\u{21C6}",
                label,
                verdict.refusal(&t).unwrap_or_default(),
            ),
            _ => DropRow::offer(DropOp::Merge, "\u{21C6}", label),
        }
    };
    let fast_forward = || {
        let label = msg::menu_ref::fast_forward(&t, &s);
        match verdict.refusal(&t) {
            Some(why) => DropRow::refused(DropOp::FastForward, "\u{21A0}", label, why),
            None => DropRow::offer(DropOp::FastForward, "\u{21A0}", label),
        }
    };
    match (from, to) {
        (RefRowKind::Tag, _) => {
            // Is the tag's commit an ancestor of the target? Then moving it is a fast-forward and the row is
            // plain; otherwise the row is still there, flagged, because moving it anyway is the owner's call.
            // A tag already on the target's commit has nothing to move.
            let move_verdict = match (graph, tgt, src) {
                (Some(g), Some(t), Some(s)) => ff_verdict(g, s.target, t.target),
                _ => FfVerdict::Unknown,
            };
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
        (RefRowKind::Local, RefRowKind::Local) => vec![
            merge_row(),
            DropRow::offer(DropOp::Rebase, "\u{27F3}", m::rebase_onto(&s, &t)),
            DropRow::offer(
                DropOp::InteractiveRebase,
                "\u{2261}",
                m::rebase_interactive(&s, &t),
            ),
            fast_forward(),
        ],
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
