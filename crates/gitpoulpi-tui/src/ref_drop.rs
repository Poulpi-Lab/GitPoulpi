//! Drag and drop of refs: what dropping one ref on
//! another *offers* (`drop_menu_entries`) and what each offer *does*
//! (`plan_drop`).
//!
//! The gesture itself (arming, the open-hand pointer, the lit target, the
//! footer banner) lives in `refs_sidebar` (`RefDrag`,
//! `ref_drop_is_valid`); a release on a valid target opens this module's
//! menu at the pointer. Its rows are ordinary `RefContextAction::Drop(..)`
//! rows so the existing menu machinery (keyboard, mouse, hover) serves
//! them unchanged, and every one is also reachable without a mouse: the
//! palette's `Refs: Drop selected ref on the checked-out branch...` opens
//! the same menu, and the ref menu's own rows cover the HEAD-relative
//! subset.
//!
//! | dragged -> target | rows |
//! |---|---|
//! | local X -> local Y | Merge X into Y, Rebase X onto Y, Interactive rebase X onto Y, Fast-forward Y to X, Merge Y into X, Fast-forward X to Y |
//! | local X -> remote R | Push X to R's remote; Start a pull request into R from X (R on X's remote); Merge R into X, Fast-forward X to R |
//! | remote A -> remote B (one remote) | Start a pull request into B from A |
//! | remote R -> local Y | Merge R into Y, Rebase Y onto R, Fast-forward Y to R, Pull (when R is Y's upstream) |
//! | tag T -> any ref | Move T here (or the same row marked "not a fast-forward") |
//! | tag T -> local Y | also Merge T into Y, and (rarer, below a rule) Merge Y into T and move T |
//!
//! Which side moves comes from the ancestry of the pair: when the dragged
//! branch is behind the target, the rows that move the *dragged* branch
//! (Fast-forward X to Y, Merge Y into X) come first; otherwise the rows
//! that move the target do. A row that cannot apply stays, grayed out with
//! its reason (diverged, already ahead, already contains, nothing to
//! replay), never hidden.
//!
//! A drop on a Log pill whose commit carries several refs (the `+N` badge)
//! first asks which of them is the target ([`row_drop_targets`]): the pill
//! only shows one name, and the drop must not silently pick it.
//!
//! Anything that changes a branch other than the checked-out one first
//! checks it out (`Action::CheckoutThen`, which stops if the checkout is
//! refused), the same as a click on the menu entry.

use gitpoulpi_config::PullButtonMode;
use gitpoulpi_core::domain::{CommitGraph, Ref};

use super::*;
use crate::log_menu::FfVerdict;
use context_menu::glyph_label;
use gitpoulpi_i18n::msg::{menu_drop as msg, menu_ref};

/// The glyph that tags the ref marked for a keyboard drop (`Refs: Mark as
/// Drop Source`): the black diamond, text presentation in every monospace
/// font measured for this project, so it never flips under a bold style.
pub(crate) const MARK_GLYPH: char = '\u{25C6}';

pub(crate) use gitpoulpi_link::ref_drop::DropOp;

/// What a chosen `DropOp` turns into.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DropPlan {
    /// Submit this action and say this on the status line.
    Submit(Action, String),
    /// Open the interactive rebase popup.
    Rebase(Box<RebaseForm>),
    /// Open the create pull / merge request form for this pair.
    PullRequest(gitpoulpi_link::ref_drop::PrDrop),
    /// Submit the push; open the form once it succeeded.
    PushThenPullRequest(Action, String, gitpoulpi_link::ref_drop::PrDrop),
}

use gitpoulpi_app::ref_rules::find_ref;

pub(crate) use gitpoulpi_app::ref_rules::tag_remotes;

/// What the pull-request row of a drop needs besides the refs: the
/// repository's remotes and the configured hosting profiles.
pub(crate) struct DropHosting<'a> {
    pub(crate) remotes: &'a [gitpoulpi_core::domain::Remote],
    pub(crate) integrations: Vec<gitpoulpi_hosting::Integration>,
}

impl<'a> DropHosting<'a> {
    /// Reads `config.toml`: call it when a drop menu opens, never per frame.
    pub(crate) fn load(remotes: &'a [gitpoulpi_core::domain::Remote]) -> Self {
        Self {
            remotes,
            integrations: crate::pull_request::load_integrations(),
        }
    }
}

/// The "Start a pull request" row of a drop, when the pair has one: grayed
/// with the reason when the request cannot start.
fn pull_request_row(
    source: &str,
    source_kind: RefRowKind,
    target: &str,
    target_kind: RefRowKind,
    refs: &[Ref],
    hosting: &DropHosting<'_>,
) -> Option<context_menu::Entry<RefContextAction>> {
    use context_menu::Entry;
    let names: Vec<String> = hosting.remotes.iter().map(|r| r.name.clone()).collect();
    let found = gitpoulpi_link::ref_drop::pull_request_drop(
        source,
        source_kind,
        target,
        target_kind,
        refs,
        &names,
    )?;
    let label = glyph_label("\u{21F1}", msg::start_pr(target, source));
    Some(match found {
        Err(reason) => Entry::disabled(label, &reason),
        Ok(pr) => {
            match crate::pull_request::drop_pull_request_reason(
                &pr,
                refs,
                hosting.remotes,
                &hosting.integrations,
            ) {
                Some(reason) => Entry::disabled(label, &reason),
                None => Entry::action(label, RefContextAction::Drop(DropOp::PullRequest)),
            }
        }
    })
}

/// The rows a drop of `source` on `target` offers. Empty when the pair
/// is not a valid drop (`ref_drop_is_valid` is the gate the gesture
/// itself uses; this repeats no rule but reads the same table).
#[allow(clippy::too_many_arguments)]
pub(crate) fn drop_menu_entries(
    source: &str,
    source_kind: RefRowKind,
    target: &str,
    target_kind: RefRowKind,
    refs: &[Ref],
    graph: Option<&CommitGraph>,
    merge_ff: gitpoulpi_core::domain::MergeFastForward,
    hosting: &DropHosting<'_>,
) -> Vec<context_menu::Entry<RefContextAction>> {
    use context_menu::Entry;
    if !ref_drop_is_valid(source, source_kind, target, target_kind) {
        return Vec::new();
    }
    let src = find_ref(refs, source_kind, source);
    let tgt = find_ref(refs, target_kind, target);
    let row = |label: String, op: DropOp| Entry::action(label, RefContextAction::Drop(op));
    // Fast-forward grays out with the reason, like the ref menu's rows.
    // `verdict`: can the target move forward to the dragged ref;
    // `back`: can the dragged ref move forward to the target.
    let (verdict, back) = match (graph, tgt, src) {
        (Some(g), Some(t), Some(s)) => (
            ff_verdict(g, t.target, s.target),
            ff_verdict(g, s.target, t.target),
        ),
        _ => (FfVerdict::Unknown, FfVerdict::Unknown),
    };
    // A Merge row into `into` of `from`, worded for what the fast-forward
    // policy makes of it (`v`: can `into` move forward to `from`), grayed
    // out when `into` already has every commit of `from`.
    let merge_entry = |from: &str, into: &str, v: FfVerdict, op: DropOp| {
        let text = match crate::log_menu::MergeLabel::of(merge_ff, v) {
            crate::log_menu::MergeLabel::Plain => msg::merge_into(from, into),
            crate::log_menu::MergeLabel::NewCommit => msg::merge_into_commit(from, into),
            crate::log_menu::MergeLabel::FastForwards => msg::merge_into_ff(from, into),
            crate::log_menu::MergeLabel::FastForwardOnly => msg::merge_into_ff_only(from, into),
        };
        let label = glyph_label("\u{21C6}", text);
        match v {
            FfVerdict::Ahead | FfVerdict::AlreadyThere => {
                Entry::disabled(label, &msg::already_merged(into, from))
            }
            FfVerdict::Diverged if merge_ff == gitpoulpi_core::domain::MergeFastForward::Only => {
                Entry::disabled(label, &v.refusal(into).unwrap_or_default())
            }
            _ => row(label, op),
        }
    };
    // The Merge row says what the fast-forward policy will make of this pair.
    let merge_row = || merge_entry(source, target, verdict, DropOp::Merge);
    let ff = |label: String| match verdict.refusal(target) {
        Some(why) => Entry::disabled(label, &why),
        None => row(label, DropOp::FastForward),
    };
    // The rows that move the dragged local branch instead of the target.
    let merge_into_source = || merge_entry(target, source, back, DropOp::MergeIntoSource);
    let ff_source = || {
        let label = glyph_label("\u{21A0}", menu_ref::fast_forward(source, target));
        match back.refusal(source) {
            Some(why) => Entry::disabled(label, &why),
            None => row(label, DropOp::FastForwardSource),
        }
    };
    // The dragged branch is behind the target: moving it is the point.
    let source_behind = back == FfVerdict::Possible;
    match (source_kind, target_kind) {
        (RefRowKind::Tag, _) => {
            // Is the tag's commit an ancestor of the target? Then moving it
            // is a fast-forward and the row is plain; otherwise the row is
            // still there, flagged, because moving it anyway is the owner's
            // call. A tag already on the target's commit has nothing to move.
            let move_verdict = back;
            let move_label = |text: String| glyph_label("\u{21A0}", text);
            let mut rows = vec![match move_verdict {
                FfVerdict::AlreadyThere => Entry::disabled(
                    move_label(msg::move_tag_here(source)),
                    &move_verdict.refusal(target).unwrap_or_default(),
                ),
                FfVerdict::Ahead | FfVerdict::Diverged => row(
                    move_label(msg::move_tag_not_ff(source)),
                    DropOp::MoveTagForced,
                ),
                FfVerdict::Possible | FfVerdict::Unknown => {
                    row(move_label(msg::move_tag_here(source)), DropOp::MoveTag)
                }
            }];
            if target_kind == RefRowKind::Local {
                rows.push(row(
                    glyph_label("\u{21C6}", msg::merge_tag_into(source, target)),
                    DropOp::MergeTagIntoBranch,
                ));
                rows.push(Entry::Separator);
                rows.push(row(
                    glyph_label("\u{21C6}", msg::merge_into_tag(target, source)),
                    DropOp::MergeBranchIntoTag,
                ));
            }
            rows
        }
        (RefRowKind::Local, RefRowKind::Local) => {
            let rebase = row(
                glyph_label("\u{27F3}", msg::rebase_onto(source, target)),
                DropOp::Rebase,
            );
            let interactive_label =
                glyph_label("\u{2261}", msg::rebase_interactive(source, target));
            // Nothing of the dragged branch is missing from the target.
            let interactive = match back {
                FfVerdict::Possible | FfVerdict::AlreadyThere => {
                    Entry::disabled(interactive_label, &msg::nothing_to_replay(source))
                }
                _ => row(interactive_label, DropOp::InteractiveRebase),
            };
            let ff_target = ff(glyph_label(
                "\u{21A0}",
                menu_ref::fast_forward(target, source),
            ));
            if source_behind {
                vec![
                    ff_source(),
                    merge_into_source(),
                    rebase,
                    interactive,
                    Entry::Separator,
                    merge_row(),
                    ff_target,
                ]
            } else {
                vec![
                    merge_row(),
                    rebase,
                    interactive,
                    ff_target,
                    Entry::Separator,
                    merge_into_source(),
                    ff_source(),
                ]
            }
        }
        (RefRowKind::Local, RefRowKind::Remote) => {
            let mut rows = vec![row(
                glyph_label("\u{21E7}", msg::push_to(source, target)),
                DropOp::Push,
            )];
            let mut requests: Vec<Entry<RefContextAction>> =
                pull_request_row(source, source_kind, target, target_kind, refs, hosting)
                    .into_iter()
                    .collect();
            let names: Vec<String> = hosting.remotes.iter().map(|r| r.name.clone()).collect();
            if let Some(pr) =
                gitpoulpi_link::ref_drop::push_pull_request_drop(source, target, refs, &names)
            {
                let label = glyph_label("\u{21E7}", msg::push_start_pr(source, target));
                requests.push(
                    match crate::pull_request::drop_pull_request_reason(
                        &pr,
                        refs,
                        hosting.remotes,
                        &hosting.integrations,
                    ) {
                        Some(reason) => Entry::disabled(label, &reason),
                        None => row(label, DropOp::PushAndPullRequest),
                    },
                );
            }
            if !requests.is_empty() {
                rows.push(Entry::Separator);
                rows.extend(requests);
            }
            // Bring the dragged branch up to the remote one: first when it
            // is behind, after the push and requests otherwise.
            let moves = vec![ff_source(), merge_into_source()];
            if source_behind {
                rows.splice(0..0, moves.into_iter().chain([Entry::Separator]));
            } else {
                rows.push(Entry::Separator);
                rows.extend(moves.into_iter().rev());
            }
            rows
        }
        // Two branches of one remote: the only thing to do is ask the host
        // to merge one into the other.
        (RefRowKind::Remote, RefRowKind::Remote) => {
            pull_request_row(source, source_kind, target, target_kind, refs, hosting)
                .into_iter()
                .collect()
        }
        (RefRowKind::Remote, RefRowKind::Local) => {
            let mut rows = vec![
                merge_row(),
                row(
                    glyph_label("\u{27F3}", msg::rebase_target_onto(target, source)),
                    DropOp::Rebase,
                ),
                ff(glyph_label(
                    "\u{21A0}",
                    menu_ref::fast_forward(target, source),
                )),
            ];
            // A pull only means something from the branch's own upstream.
            if tgt.and_then(|t| t.upstream.as_deref()) == Some(source) {
                rows.push(row(
                    glyph_label("\u{21E9}", msg::pull_into(source, target)),
                    DropOp::Pull,
                ));
            }
            rows
        }
        _ => Vec::new(),
    }
}

/// Whether either side of a drop is a combined Log pill (a local branch and
/// its remote-tracking branch at one commit, drawn as one pill), so the drop
/// stands for both refs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Combined {
    pub(crate) source: bool,
    pub(crate) target: bool,
}

/// The sides of a drop: the ref itself, then its twin when the pill is
/// combined.
fn sides(refs: &[Ref], name: &str, kind: RefRowKind, combined: bool) -> Vec<(String, RefRowKind)> {
    let mut sides = vec![(name.to_string(), kind)];
    if combined {
        if let Some(twin) = gitpoulpi_link::ref_drop::pill_twin(refs, kind, name) {
            sides.push(twin);
        }
    }
    sides
}

/// [`drop_menu_entries`] for pills that may be combined: the menus of every
/// (source, target) pair the pills stand for, joined into one with a rule
/// between the groups (local target rows first, then the remote ones). A row
/// that a pair repeats (the same operation, or the same grayed reason) is
/// listed once, the first pair's wording winning, so a combined source adds
/// only what its remote half alone can do.
#[allow(clippy::too_many_arguments)]
pub(crate) fn drop_menu_entries_combined(
    source: &str,
    source_kind: RefRowKind,
    target: &str,
    target_kind: RefRowKind,
    refs: &[Ref],
    graph: Option<&CommitGraph>,
    merge_ff: gitpoulpi_core::domain::MergeFastForward,
    hosting: &DropHosting<'_>,
    combined: Combined,
) -> Vec<context_menu::Entry<RefContextAction>> {
    use context_menu::Entry;
    let one =
        |s: &str, sk, t: &str, tk| drop_menu_entries(s, sk, t, tk, refs, graph, merge_ff, hosting);
    if !combined.source && !combined.target {
        return one(source, source_kind, target, target_kind);
    }
    let mut targets = sides(refs, target, target_kind, combined.target);
    targets.sort_by_key(|(_, k)| *k != RefRowKind::Local);
    let sources = sides(refs, source, source_kind, combined.source);
    let mut seen_ops: Vec<DropOp> = Vec::new();
    let mut seen_labels: Vec<String> = Vec::new();
    let mut out: Vec<Entry<RefContextAction>> = Vec::new();
    for (t, tk) in &targets {
        let mut group: Vec<Entry<RefContextAction>> = Vec::new();
        for (i, (s, sk)) in sources.iter().enumerate() {
            for entry in one(s, *sk, t, *tk) {
                match &entry {
                    Entry::Action {
                        action: RefContextAction::Drop(op),
                        ..
                    } => {
                        if seen_ops.contains(op) {
                            continue;
                        }
                        seen_ops.push(*op);
                    }
                    // A grayed row of the source's other half repeats the
                    // first half's (same request, same reason).
                    Entry::Disabled { .. } if i > 0 => continue,
                    Entry::Disabled { label } => {
                        if seen_labels.contains(label) {
                            continue;
                        }
                        seen_labels.push(label.clone());
                    }
                    _ => {}
                }
                group.push(entry);
            }
        }
        // The pushed half of a combined source can start the request now:
        // the other half's grayed "push first" row is then out of date.
        let has_request = group.iter().any(|e| {
            matches!(
                e,
                Entry::Action {
                    action: RefContextAction::Drop(DropOp::PullRequest),
                    ..
                }
            )
        });
        if has_request {
            group.retain(
                |e| !matches!(e, Entry::Disabled { label } if label.starts_with('\u{21F1}')),
            );
        }
        // Rules only between rows.
        while matches!(group.first(), Some(Entry::Separator)) {
            group.remove(0);
        }
        while matches!(group.last(), Some(Entry::Separator)) {
            group.pop();
        }
        if !group.is_empty() {
            if !out.is_empty() {
                out.push(Entry::Separator);
            }
            out.extend(group);
        }
    }
    out
}

/// One ref a drop on a Log row can land on: what [`row_drop_targets`]
/// lists when the row carries several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DropTarget {
    /// The sidebar name (`master`, `origin/master`, `v1.0`).
    pub(crate) name: String,
    pub(crate) kind: RefRowKind,
    /// A local branch and its remote-tracking twin at this commit, drawn
    /// as one pill: the drop stands for both.
    pub(crate) combined: bool,
    pub(crate) checked_out: bool,
}

impl DropTarget {
    /// The picker row: the checkout mark, the name, then the pill's icons.
    pub(crate) fn label(&self) -> String {
        let marker = if self.checked_out { "\u{2713} " } else { "" };
        let (_, icon) = ref_style(self.kind);
        let icons = if self.combined {
            format!("{icon} {REMOTE_ICON}")
        } else {
            icon.to_string()
        };
        format!("{marker}{} {icons}", self.name)
    }
}

/// The refs of the commit that the Log pill `primary` sits on, as drop
/// targets for `source` (name, kind, combined pill): only those that can
/// take the drop, the pill dropped on first, then the Log's own pill order
/// (checked-out branch, branches, remote branches, tags). A combined pill
/// is one entry. More than one entry means the drop must ask which ref it
/// meant: the row shows one name and a `+N` badge.
pub(crate) fn row_drop_targets(
    refs: &[Ref],
    primary: (&str, RefRowKind),
    source: (&str, RefRowKind, bool),
) -> Vec<DropTarget> {
    use gitpoulpi_core::domain::RefKind;
    let Some(commit) = find_ref(refs, primary.1, primary.0).map(|r| r.target) else {
        return Vec::new();
    };
    let twins: Vec<String> = refs
        .iter()
        .filter(|r| r.target == commit)
        .filter_map(|r| match &r.kind {
            RefKind::LocalBranch { name } => {
                gitpoulpi_link::ref_drop::pill_twin(refs, RefRowKind::Local, name).map(|t| t.0)
            }
            _ => None,
        })
        .collect();
    let mut out: Vec<DropTarget> = refs
        .iter()
        .filter(|r| r.target == commit)
        .filter_map(|r| match &r.kind {
            RefKind::LocalBranch { name } => Some(DropTarget {
                combined: crate::refs_sidebar::pill_is_combined(refs, name, RefRowKind::Local),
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
        .filter(|t| {
            crate::refs_sidebar::ref_drop_is_valid_combined(
                refs,
                source,
                (&t.name, t.kind, t.combined),
            )
        })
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

/// A drop waiting for its target to be picked (the first step's menu is
/// open): the dragged ref and the refs of the row it was released on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DropPick {
    pub(crate) source: String,
    pub(crate) source_kind: RefRowKind,
    pub(crate) source_combined: bool,
    pub(crate) targets: Vec<DropTarget>,
}

/// The first step of a drop on a multi-ref Log row: one row per target,
/// each running `RefContextAction::DropPick(i)` (`i` into `targets`).
pub(crate) fn pick_target_entries(
    targets: &[DropTarget],
) -> Vec<context_menu::Entry<RefContextAction>> {
    targets
        .iter()
        .enumerate()
        .take(usize::from(u8::MAX))
        .map(|(i, t)| context_menu::Entry::action(t.label(), RefContextAction::DropPick(i as u8)))
        .collect()
}

/// The first step's title: "Drop test on which ref?".
pub(crate) fn pick_target_title(source: &str) -> String {
    msg::pick_target(source)
}

/// The menu's title.
pub(crate) fn drop_menu_title(source: &str, target: &str) -> String {
    format!("{source} \u{25B8} {target}")
}

/// What `op` does for this drop. `Err` is a status line saying why not.
/// The decision lives in `gitpoulpi_link::ref_drop::plan_drop`; the
/// interactive rebase's form is built here, from the loaded graph.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_drop(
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
    use gitpoulpi_link::ref_drop::{plan_drop as plan, DropPlan as Plan};
    match plan(
        op,
        source,
        source_kind,
        target,
        target_kind,
        refs,
        graph,
        remotes,
        pull_mode,
    )? {
        Plan::Submit(action, said) => Ok(DropPlan::Submit(action, said)),
        Plan::PullRequest(pr) => Ok(DropPlan::PullRequest(pr)),
        Plan::PushThenPullRequest(action, said, pr) => {
            Ok(DropPlan::PushThenPullRequest(action, said, pr))
        }
        Plan::Rebase(r) => {
            let graph = graph.ok_or(msg::NO_HISTORY.get())?;
            rebase_form_onto(graph, &r.source, r.source_tip, r.target_tip, r.checkout).map(
                |mut form| {
                    form.onto_label = Some(r.target);
                    DropPlan::Rebase(Box::new(form))
                },
            )
        }
    }
}

/// The interactive-rebase popup for `source`'s commits that `target`
/// lacks, replayed onto `target` (see
/// `gitpoulpi_link::rebase_seed::rebase_seed_onto` for the walk and its
/// refusals).
pub(crate) fn rebase_form_onto(
    graph: &CommitGraph,
    source: &str,
    source_tip: Oid,
    target_tip: Oid,
    checkout: Option<String>,
) -> Result<RebaseForm, String> {
    gitpoulpi_link::rebase_seed::rebase_seed_onto(graph, source, source_tip, target_tip, checkout)
        .map(RebaseForm::from_seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_hosting() -> DropHosting<'static> {
        DropHosting {
            remotes: &[],
            integrations: Vec::new(),
        }
    }
    use crate::test_support::*;

    fn remote_at(remote: &str, name: &str, target: Oid) -> Ref {
        Ref {
            kind: RefKind::RemoteBranch {
                remote: remote.into(),
                name: name.into(),
            },
            target,
            visibility: gitpoulpi_core::domain::RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    /// 1 <- 2 <- 3 (main at 2, feature at 3), and 4 branching from 1.
    fn fixture() -> (Vec<Ref>, CommitGraph) {
        let mut main = local_branch_at("main", oid(2));
        main.is_head = true;
        main.upstream = Some("origin/main".into());
        let refs = vec![
            main,
            local_branch_at("feature", oid(3)),
            local_branch_at("side", oid(4)),
            remote_at("origin", "main", oid(1)),
        ];
        let graph = CommitGraph {
            nodes: vec![
                commit(4, &[1]),
                commit(3, &[2]),
                commit(2, &[1]),
                commit(1, &[]),
            ],
        };
        (refs, graph)
    }

    fn labels(entries: &[context_menu::Entry<RefContextAction>]) -> Vec<String> {
        entries
            .iter()
            .filter_map(|e| match e {
                context_menu::Entry::Action { label, .. } => Some(label.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_local_on_a_local_offers_merge_rebase_interactive_and_a_fast_forward() {
        let (refs, graph) = fixture();
        let entries = drop_menu_entries(
            "feature",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        );
        let text = entries_text(&entries);
        assert!(text.contains("Merge feature into main"), "{text}");
        assert!(text.contains("Rebase feature onto main"), "{text}");
        assert!(
            text.contains("Interactive rebase feature onto main"),
            "{text}"
        );
        // main (2) is an ancestor of feature (3): a real fast-forward.
        assert!(text.contains("Fast-forward main to feature"), "{text}");
        assert!(
            labels(&entries).iter().any(|l| l.contains("Fast-forward")),
            "offered, not grayed: {text}"
        );
    }

    fn entries_text(entries: &[context_menu::Entry<RefContextAction>]) -> String {
        format!("{entries:?}")
    }

    /// What each row of a local-on-local drop is: its op when offered, its
    /// text either way, in menu order (separators left out).
    fn rows_of(source: &str, target: &str) -> Vec<(String, Option<DropOp>)> {
        let (refs, graph) = fixture();
        drop_menu_entries(
            source,
            RefRowKind::Local,
            target,
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        )
        .into_iter()
        .filter_map(|e| match e {
            context_menu::Entry::Action {
                label,
                action: RefContextAction::Drop(op),
                ..
            } => Some((label, Some(op))),
            context_menu::Entry::Disabled { label } => Some((label, None)),
            _ => None,
        })
        .collect()
    }

    /// `main` (2) is behind `feature` (3): dragging main onto feature moves
    /// main. The rows that do it come first and are offered; the ones that
    /// would move feature stay, grayed with the reason.
    #[test]
    fn a_branch_dragged_onto_one_it_is_behind_offers_to_move_the_dragged_branch() {
        let rows = rows_of("main", "feature");
        assert_eq!(
            rows[0],
            (
                "\u{21A0} Fast-forward main to feature".to_string(),
                Some(DropOp::FastForwardSource)
            ),
            "{rows:?}"
        );
        assert_eq!(rows[1].1, Some(DropOp::MergeIntoSource), "{rows:?}");
        assert!(rows[1].0.contains("Merge feature into main"), "{rows:?}");
        assert!(rows.iter().any(|r| r.1 == Some(DropOp::Rebase)), "{rows:?}");
        let grayed: Vec<&str> = rows
            .iter()
            .filter(|r| r.1.is_none())
            .map(|r| r.0.as_str())
            .collect();
        assert!(
            grayed.contains(&"\u{21A0} Fast-forward feature to main (feature is already ahead)"),
            "{grayed:?}"
        );
        assert!(
            grayed.contains(&"\u{21C6} Merge main into feature (feature already contains main)"),
            "{grayed:?}"
        );
        assert!(
            grayed.iter().any(
                |l| l.starts_with("\u{2261} Interactive rebase main onto feature")
                    && l.contains("nothing to replay")
            ),
            "{grayed:?}"
        );
    }

    /// The other way round (`feature` ahead of `main`): the rows that move
    /// the target lead, the dragged branch's own moves are grayed.
    #[test]
    fn a_branch_dragged_onto_one_behind_it_offers_to_move_the_target() {
        let rows = rows_of("feature", "main");
        assert_eq!(rows[0].1, Some(DropOp::Merge), "{rows:?}");
        assert!(rows
            .iter()
            .any(|r| r.1 == Some(DropOp::FastForward)
                && r.0.ends_with("Fast-forward main to feature")));
        assert!(rows.iter().any(|r| r.1.is_none()
            && r.0
                .ends_with("Fast-forward feature to main (feature is already ahead)")));
        assert!(rows.iter().any(|r| r.1.is_none()
            && r.0
                .contains("Merge main into feature (feature already contains main)")));
    }

    /// Diverged (`side` vs `main`): both merges and both rebases are
    /// offered, both fast-forwards grayed as diverged.
    #[test]
    fn diverged_branches_offer_both_merges_and_gray_both_fast_forwards() {
        let rows = rows_of("side", "main");
        for op in [
            DropOp::Merge,
            DropOp::MergeIntoSource,
            DropOp::Rebase,
            DropOp::InteractiveRebase,
        ] {
            assert!(rows.iter().any(|r| r.1 == Some(op)), "{op:?}: {rows:?}");
        }
        let diverged = rows
            .iter()
            .filter(|r| r.1.is_none() && r.0.contains("Fast-forward") && r.0.contains("diverged"))
            .count();
        assert_eq!(diverged, 2, "{rows:?}");
    }

    /// A local branch behind a remote one: fast-forward and merge into the
    /// dragged branch first, then the push.
    #[test]
    fn a_local_branch_behind_a_remote_one_offers_its_fast_forward_first() {
        let (mut refs, graph) = fixture();
        refs.push(remote_at("origin", "feature", oid(3)));
        let entries = drop_menu_entries(
            "main",
            RefRowKind::Local,
            "origin/feature",
            RefRowKind::Remote,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        );
        assert_eq!(
            labels(&entries),
            vec![
                "\u{21A0} Fast-forward main to origin/feature",
                "\u{21C6} Merge origin/feature into main (merge commit)",
                "\u{21E7} Push main to origin/feature",
            ]
        );
    }

    /// The refs of a multi-ref Log row a drop can land on: the dropped-on
    /// pill first, the rest in pill order, a combined pill once, refs that
    /// cannot take the drop (the dragged ref itself) left out.
    #[test]
    fn a_multi_ref_row_lists_its_drop_targets_dropped_on_pill_first() {
        let mut refs = vec![
            local_branch_at("fix_mentions", oid(5)),
            local_branch_at("master", oid(5)),
            local_branch_at("test", oid(4)),
            remote_at("origin", "master", oid(5)),
            remote_at("origin", "other", oid(5)),
            tag_at("v1", oid(5)),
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

    #[cfg(feature = "github")]
    fn hosted(url: &str) -> Vec<gitpoulpi_core::domain::Remote> {
        vec![gitpoulpi_core::domain::Remote {
            name: "origin".into(),
            fetch_url: url.into(),
            push_url: None,
        }]
    }

    #[cfg(feature = "github")]
    fn pr_rows(
        source: &str,
        source_kind: RefRowKind,
        refs: &[Ref],
        remotes: &[gitpoulpi_core::domain::Remote],
    ) -> Vec<context_menu::Entry<RefContextAction>> {
        drop_menu_entries(
            source,
            source_kind,
            if source_kind == RefRowKind::Remote {
                "origin/desktop"
            } else {
                "origin/main"
            },
            RefRowKind::Remote,
            refs,
            None,
            Default::default(),
            &DropHosting {
                remotes,
                integrations: Vec::new(),
            },
        )
    }

    // Needs a recognized host, so a build with GitHub.
    #[cfg(feature = "github")]
    #[test]
    fn two_remote_branches_of_one_remote_offer_a_pull_request_row() {
        let refs = vec![
            remote_at("origin", "main", oid(1)),
            remote_at("origin", "desktop", oid(2)),
        ];
        let rows = pr_rows(
            "origin/main",
            RefRowKind::Remote,
            &refs,
            &hosted("https://github.com/acme/app.git"),
        );
        assert_eq!(
            labels(&rows),
            vec!["\u{21F1} Start a pull request to origin/desktop from origin/main..."]
        );
        assert!(
            matches!(
                rows[0],
                context_menu::Entry::Action {
                    action: RefContextAction::Drop(DropOp::PullRequest),
                    ..
                }
            ),
            "{rows:?}"
        );
        // An unknown host: the row stays, grayed with the existing reason.
        let rows = pr_rows(
            "origin/main",
            RefRowKind::Remote,
            &refs,
            &hosted("https://git.example.invalid/acme/app.git"),
        );
        assert!(!matches!(rows[0], context_menu::Entry::Action { .. }));
        assert!(
            entries_text(&rows).contains("remote host not recognized"),
            "{rows:?}"
        );
    }

    // Needs a recognized host, so a build with GitHub.
    #[cfg(feature = "github")]
    #[test]
    fn a_local_branch_on_a_remote_branch_adds_the_request_after_the_push() {
        let mut feature = local_branch_at("feature", oid(3));
        let refs_unpushed = vec![feature.clone(), remote_at("origin", "main", oid(1))];
        let remotes = hosted("https://github.com/acme/app.git");
        let rows = pr_rows("feature", RefRowKind::Local, &refs_unpushed, &remotes);
        let text = entries_text(&rows);
        assert!(text.contains("Push feature to origin/main"), "{text}");
        assert!(text.contains("push feature first"), "grayed: {text}");
        feature.upstream = Some("origin/feature".into());
        let refs = vec![feature, remote_at("origin", "main", oid(1))];
        let rows = pr_rows("feature", RefRowKind::Local, &refs, &remotes);
        assert!(
            matches!(rows[1], context_menu::Entry::Separator),
            "{rows:?}"
        );
        assert!(
            matches!(
                rows[2],
                context_menu::Entry::Action {
                    action: RefContextAction::Drop(DropOp::PullRequest),
                    ..
                }
            ),
            "{rows:?}"
        );
    }

    /// The Merge row says what the policy will make of a pair that could
    /// fast-forward (`feature` is ahead of `main`), and the explicit
    /// Fast-forward row stays beside it under every policy.
    #[test]
    fn the_merge_row_names_what_the_fast_forward_policy_does() {
        use gitpoulpi_core::domain::MergeFastForward as P;
        let (refs, graph) = fixture();
        let rows = |policy: P, source: &str, target: &str| {
            labels(&drop_menu_entries(
                source,
                RefRowKind::Local,
                target,
                RefRowKind::Local,
                &refs,
                Some(&graph),
                policy,
                &no_hosting(),
            ))
        };
        let merge_row = |policy: P| {
            rows(policy, "feature", "main")
                .into_iter()
                .find(|l| l.contains("Merge feature"))
                .unwrap()
        };
        assert!(merge_row(P::Never).ends_with("Merge feature into main (merge commit)"));
        assert!(merge_row(P::Allowed).ends_with("Merge feature into main (fast-forwards)"));
        assert!(merge_row(P::Only).ends_with("Merge feature into main (fast-forward only)"));
        for policy in P::ALL {
            assert!(
                rows(*policy, "feature", "main")
                    .iter()
                    .any(|l| l.ends_with("Fast-forward main to feature")),
                "{policy:?}: the explicit fast-forward stays one gesture away"
            );
        }
        // A pair that cannot fast-forward: nothing to explain.
        for policy in [P::Never, P::Allowed] {
            let diverged = rows(policy, "side", "main");
            assert!(
                diverged.iter().any(|l| l.ends_with("Merge side into main")),
                "{policy:?}: {diverged:?}"
            );
        }
        // Only on a diverged pair: grayed out with the reason, not offered live.
        let only = rows(P::Only, "side", "main");
        assert!(
            !only.iter().any(|l| l.contains("Merge side")),
            "a live row would fail after the click: {only:?}"
        );
    }

    #[test]
    fn a_diverged_fast_forward_is_grayed_out_not_offered() {
        let (refs, graph) = fixture();
        let entries = drop_menu_entries(
            "side",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        );
        assert!(
            !labels(&entries).iter().any(|l| l.contains("Fast-forward")),
            "diverged branches must not offer a live fast-forward: {}",
            entries_text(&entries)
        );
        assert!(entries_text(&entries).contains("diverged"));
    }

    #[test]
    fn a_local_on_a_remote_offers_only_push_and_an_invalid_pair_nothing() {
        let (refs, graph) = fixture();
        let push = drop_menu_entries(
            "main",
            RefRowKind::Local,
            "origin/main",
            RefRowKind::Remote,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        );
        assert_eq!(labels(&push), vec!["\u{21E7} Push main to origin/main"]);
        assert!(drop_menu_entries(
            "main",
            RefRowKind::Local,
            "main",
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        )
        .is_empty());
    }

    #[test]
    fn a_remote_on_its_local_also_offers_pull_but_not_on_an_unrelated_one() {
        let (refs, graph) = fixture();
        let onto_main = labels(&drop_menu_entries(
            "origin/main",
            RefRowKind::Remote,
            "main",
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        ));
        assert!(onto_main.iter().any(|l| l.contains("Pull origin/main")));
        // main (2) already has origin/main (1): the Merge row stays, grayed.
        assert!(!onto_main.iter().any(|l| l.contains("Merge origin/main")));
        let all = entries_text(&drop_menu_entries(
            "origin/main",
            RefRowKind::Remote,
            "main",
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        ));
        assert!(
            all.contains("Merge origin/main into main (main already contains origin/main)"),
            "{all}"
        );
        let onto_feature = labels(&drop_menu_entries(
            "origin/main",
            RefRowKind::Remote,
            "feature",
            RefRowKind::Local,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        ));
        assert!(!onto_feature.iter().any(|l| l.contains("Pull")));
    }

    fn plan(
        op: DropOp,
        s: &str,
        sk: RefRowKind,
        t: &str,
        tk: RefRowKind,
    ) -> Result<DropPlan, String> {
        let (refs, graph) = fixture();
        plan_drop(
            op,
            s,
            sk,
            t,
            tk,
            &refs,
            Some(&graph),
            &["origin".to_string()],
            PullButtonMode::Merge,
        )
    }

    #[test]
    fn merging_into_a_branch_that_is_not_checked_out_checks_it_out_first() {
        use RefRowKind::Local;
        // Into main (HEAD): straight merge.
        match plan(DropOp::Merge, "feature", Local, "main", Local) {
            Ok(DropPlan::Submit(Action::Merge(from), _)) => {
                assert_eq!(
                    from.kind,
                    RefKind::LocalBranch {
                        name: "feature".into()
                    }
                )
            }
            other => panic!("{other:?}"),
        }
        // Into feature (not HEAD): checkout feature, *then* merge.
        match plan(DropOp::Merge, "main", Local, "feature", Local) {
            Ok(DropPlan::Submit(Action::CheckoutThen { branch, then }, _)) => {
                assert_eq!(branch, "feature");
                assert!(matches!(*then, Action::Merge(_)));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rebasing_x_onto_y_checks_x_out_and_replays_it_on_y() {
        use RefRowKind::Local;
        match plan(DropOp::Rebase, "feature", Local, "main", Local) {
            Ok(DropPlan::Submit(Action::CheckoutThen { branch, then }, said)) => {
                assert_eq!(branch, "feature");
                match *then {
                    Action::Rebase(onto) => {
                        assert_eq!(
                            onto.kind,
                            RefKind::LocalBranch {
                                name: "main".into()
                            }
                        )
                    }
                    other => panic!("{other:?}"),
                }
                assert!(said.contains("feature") && said.contains("main"), "{said}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn fast_forward_moves_the_target_to_the_dragged_ref() {
        use RefRowKind::Local;
        match plan(DropOp::FastForward, "feature", Local, "main", Local) {
            Ok(DropPlan::Submit(
                Action::FastForward {
                    branch,
                    target,
                    target_label,
                    ..
                },
                _,
            )) => {
                assert_eq!(
                    (branch.as_str(), target, target_label.as_str()),
                    ("main", oid(3), "feature")
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn pushing_names_the_remote_split_from_the_dropped_ref() {
        use RefRowKind::{Local, Remote};
        match plan(DropOp::Push, "feature", Local, "origin/main", Remote) {
            Ok(DropPlan::Submit(Action::Push { remote, opts }, _)) => {
                assert_eq!(remote, "origin");
                assert_eq!(opts.branch.as_deref(), Some("feature"));
                // No upstream yet: the first push sets it.
                assert!(opts.set_upstream);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_pull_drop_on_the_checked_out_branch_pulls_without_a_checkout() {
        use RefRowKind::{Local, Remote};
        match plan(DropOp::Pull, "origin/main", Remote, "main", Local) {
            Ok(DropPlan::Submit(Action::Pull(_), said)) => {
                assert!(said.contains("main"), "{said}")
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn interactive_rebase_replays_only_the_commits_the_target_lacks_onto_it() {
        use RefRowKind::Local;
        // side (4) vs main (2): 4 is the only commit main lacks; base 1.
        match plan(DropOp::InteractiveRebase, "side", Local, "main", Local) {
            Ok(DropPlan::Rebase(form)) => {
                assert_eq!(form.upstream, Some(oid(1)));
                assert_eq!(form.onto, Some(oid(2)));
                assert_eq!(form.steps().len(), 1);
                assert_eq!(form.steps()[0].commit, oid(4));
                // side is not checked out: the popup must check it out.
                assert_eq!(form.checkout.as_deref(), Some("side"));
            }
            other => panic!("{other:?}"),
        }
        // feature (3) vs main (2): one commit, no `--onto` needed.
        match plan(DropOp::InteractiveRebase, "feature", Local, "main", Local) {
            Ok(DropPlan::Rebase(form)) => {
                assert_eq!(form.upstream, Some(oid(2)));
                assert_eq!(form.onto, None);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn interactive_rebase_refuses_an_empty_range_and_a_merge_in_the_way() {
        use RefRowKind::Local;
        // main is contained in feature: nothing to replay.
        let err = plan(DropOp::InteractiveRebase, "main", Local, "feature", Local)
            .expect_err("nothing to replay");
        assert!(err.contains("nothing"), "{err}");
        // A merge commit in the range.
        let (refs, _) = fixture();
        let graph = CommitGraph {
            nodes: vec![
                commit(3, &[2, 4]),
                commit(2, &[1]),
                commit(4, &[1]),
                commit(1, &[]),
            ],
        };
        let err = plan_drop(
            DropOp::InteractiveRebase,
            "feature",
            Local,
            "side",
            Local,
            &refs,
            Some(&graph),
            &[],
            PullButtonMode::Merge,
        );
        assert!(
            matches!(&err, Err(e) if e.contains("merge commit")),
            "{err:?}"
        );
    }

    fn tag_at(name: &str, target: Oid) -> Ref {
        Ref {
            kind: RefKind::Tag { name: name.into() },
            target,
            visibility: gitpoulpi_core::domain::RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    /// `fixture()` plus `old` (a tag on commit 1) and `new` (on commit 3).
    fn with_tags() -> (Vec<Ref>, CommitGraph) {
        let (mut refs, graph) = fixture();
        refs.push(tag_at("old", oid(1)));
        refs.push(tag_at("new", oid(3)));
        (refs, graph)
    }

    fn tag_rows(source: &str, target: &str, kind: RefRowKind) -> Vec<String> {
        let (refs, graph) = with_tags();
        labels(&drop_menu_entries(
            source,
            RefRowKind::Tag,
            target,
            kind,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        ))
    }

    #[test]
    fn a_tag_on_a_descendant_branch_offers_a_plain_move_and_both_merges() {
        // `feature` (3) descends from `old` (1): a fast-forward of the tag.
        let rows = tag_rows("old", "feature", RefRowKind::Local);
        assert_eq!(
            rows,
            vec![
                "\u{21A0} Move tag old here",
                "\u{21C6} Merge tag old into feature",
                "\u{21C6} Merge feature into tag old and move the tag (rare: adds a merge commit)",
            ]
        );
    }

    #[test]
    fn a_move_that_is_not_a_fast_forward_is_offered_with_the_warning() {
        // `new` (3) is not an ancestor of `side` (4).
        let rows = tag_rows("new", "side", RefRowKind::Local);
        assert!(
            rows[0].ends_with(
                "Move tag new here (not a fast-forward: new would no longer be an ancestor)"
            ),
            "{rows:?}"
        );
        // Moving back to an ancestor is not a fast-forward either.
        let back = tag_rows("new", "main", RefRowKind::Local);
        assert!(back[0].contains("not a fast-forward"), "{back:?}");
    }

    #[test]
    fn a_tag_dropped_on_a_remote_branch_or_a_tag_only_moves_and_never_merges() {
        let remote = tag_rows("new", "origin/main", RefRowKind::Remote);
        assert_eq!(remote.len(), 1, "{remote:?}");
        assert!(remote[0].contains("not a fast-forward"), "{remote:?}");
        let onto_tag = tag_rows("old", "new", RefRowKind::Tag);
        assert_eq!(onto_tag, vec!["\u{21A0} Move tag old here"]);
        // Already on the target's commit: grayed out, not offered.
        let (mut refs, graph) = with_tags();
        refs.push(tag_at("twin", oid(1)));
        let entries = drop_menu_entries(
            "old",
            RefRowKind::Tag,
            "twin",
            RefRowKind::Tag,
            &refs,
            Some(&graph),
            Default::default(),
            &no_hosting(),
        );
        assert!(labels(&entries).is_empty(), "{}", entries_text(&entries));
        assert!(entries_text(&entries).contains("already there"));
    }

    #[test]
    fn moving_a_tag_plans_a_move_to_the_targets_commit_and_names_remotes_that_keep_the_old_one() {
        use RefRowKind::{Local, Tag};
        let (mut refs, graph) = with_tags();
        if let Some(t) = refs.iter_mut().find(|r| r.tag_name() == Some("old")) {
            t.tag_sync = Some(gitpoulpi_core::domain::TagSync {
                pushed_to: vec!["origin".into()],
                differs_on: vec![],
                local: true,
                deleted_on: Box::default(),
            });
        }
        let plan = |op| {
            plan_drop(
                op,
                "old",
                Tag,
                "feature",
                Local,
                &refs,
                Some(&graph),
                &["origin".to_string()],
                PullButtonMode::Merge,
            )
        };
        match plan(DropOp::MoveTag) {
            Ok(DropPlan::Submit(
                Action::TagMove {
                    name,
                    target,
                    force,
                    remotes,
                    ..
                },
                said,
            )) => {
                assert_eq!((name.as_str(), target, force), ("old", oid(3), false));
                assert_eq!(remotes, vec!["origin".to_string()]);
                assert!(said.contains("origin keeps the old position"), "{said}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            plan(DropOp::MoveTagForced),
            Ok(DropPlan::Submit(Action::TagMove { force: true, .. }, _))
        ));
        // The classic merge checks the branch out first (`feature` is not HEAD).
        match plan(DropOp::MergeTagIntoBranch) {
            Ok(DropPlan::Submit(Action::CheckoutThen { branch, then }, _)) => {
                assert_eq!(branch, "feature");
                assert!(matches!(*then, Action::Merge(r) if r.tag_name() == Some("old")));
            }
            other => panic!("{other:?}"),
        }
        // The detached merge touches no branch: no checkout.
        assert!(matches!(
            plan(DropOp::MergeBranchIntoTag),
            Ok(DropPlan::Submit(Action::TagMergeBranch { name, branch }, _))
                if name == "old" && branch == "feature"
        ));
    }

    #[test]
    fn a_vanished_ref_is_reported_not_acted_on() {
        use RefRowKind::Local;
        let err = plan(DropOp::Merge, "gone", Local, "main", Local).expect_err("gone");
        assert!(err.contains("gone"), "{err}");
    }
}
