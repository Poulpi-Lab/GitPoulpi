//! Drag and drop of refs: what dropping one ref on another offers, and what each offer does. The table is
//! the terminal UI's (`ref_drop.rs`), over the shared decisions (`gitpoulpi_link::ref_drop`):
//!
//! | dragged -> target | rows |
//! |---|---|
//! | local X -> local Y | Merge X into Y, Rebase X onto Y, Interactive rebase X onto Y, Fast-forward Y to X |
//! | local X -> remote R | Push X to R's remote |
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
/// remote branch on a local one, a tag on any ref; never a ref on itself.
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
            | (RefRowKind::Remote, RefRowKind::Local)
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
            vec![DropRow::offer(DropOp::Push, "\u{21E7}", m::push_to(&s, &t))]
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
        // The pull-request rows are not offered by the desktop drop menu yet (D-1.4.0 e).
        Ok(DropPlan::PullRequest(_)) | Ok(DropPlan::PushThenPullRequest(..)) => {
            Plan::Say(msg::menu_drop::cannot_drop(&s, &t))
        }
        Err(why) => Plan::Say(why),
    }
}
