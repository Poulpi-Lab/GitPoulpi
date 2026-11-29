//! The pure decisions of the push/pull group dialog (one row per target, one
//! action chosen for each, a force-push preflight, the run request) and the
//! words of its plan and run rows. No painting and no I/O: a frontend keeps
//! the widgets (combo boxes, scroll state, the daemon reply) and asks this
//! module what a row offers, what the summary says and what a Run sends.

use gitpoulpi_core::domain::{
    GroupAction, GroupMode, GroupRunStatus, PlannedTarget, RemoteClass, RemoteGroupRunRequest,
    RemoteRelation, RunTarget, TargetStatus,
};
use gitpoulpi_i18n::msg::push_group as msg;

/// One plan row's decision: the planned target and the action chosen for it.
#[derive(Debug, Clone, Copy)]
pub struct Decision<'a> {
    pub target: &'a PlannedTarget,
    pub chosen: GroupAction,
}

/// The action `delta` (-1 / +1) steps away from `chosen` through the allowed
/// ones, wrapping.
pub fn step_choice(t: &PlannedTarget, chosen: GroupAction, delta: isize) -> GroupAction {
    let at = t.allowed.iter().position(|a| *a == chosen).unwrap_or(0) as isize;
    let n = t.allowed.len() as isize;
    if n > 0 {
        t.allowed[(at + delta).rem_euclid(n) as usize]
    } else {
        chosen
    }
}

/// The conflict line under a row, when the chosen action integrates.
pub fn conflict_line(t: &PlannedTarget, chosen: GroupAction) -> Option<String> {
    let integrates = matches!(chosen, GroupAction::MergeFrom | GroupAction::RebaseOnto);
    (integrates && !t.conflicts.is_empty()).then(|| {
        msg::conflicts(
            t.conflicts.len() as u64,
            t.conflicts
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        )
    })
}

/// Whether a row is a problem "Skip problems" sets aside.
pub fn is_problem(t: &PlannedTarget) -> bool {
    t.error.is_some()
        || t.missing
        || matches!(
            t.relation,
            RemoteRelation::Diverged { .. } | RemoteRelation::Unrelated
        )
        || (t.allowed == [GroupAction::Skip] && t.relation != RemoteRelation::UpToDate)
}

/// Commits a force push takes off the remote: the ones it has and local
/// lacks (for a rewritten branch they are older copies of local commits).
pub fn replaced(t: &PlannedTarget) -> u32 {
    t.behind
}

/// Whether every row's choice needs no decision: a plain push (or the twin of
/// an earlier row, skipped); for a pull, a fast-forward, a merge or rebase
/// (never with `ff_only`) or nothing. The same rule as the CLI's
/// `default_is_unattended`. `false` for no rows.
pub fn unattended(mode: GroupMode, ff_only: bool, rows: &[Decision<'_>]) -> bool {
    !rows.is_empty()
        && rows.iter().all(|r| {
            if r.target.error.is_some() || r.target.missing {
                return false;
            }
            match mode {
                GroupMode::Push => {
                    r.chosen == GroupAction::Push
                        || (r.chosen == GroupAction::Skip && r.target.same_url_as.is_some())
                }
                GroupMode::Pull => match r.chosen {
                    GroupAction::MergeFrom | GroupAction::RebaseOnto => !ff_only,
                    GroupAction::FastForwardFrom | GroupAction::Skip => true,
                    _ => false,
                },
            }
        })
}

/// The remotes a force push replaces commits on, and how many.
pub fn force_rows<'a>(rows: &[Decision<'a>]) -> Vec<(&'a str, u32)> {
    rows.iter()
        .filter(|r| r.chosen == GroupAction::ForceWithLease)
        .map(|r| (r.target.remote.as_str(), replaced(r.target)))
        .collect()
}

/// Remotes that already hold the local commits while a row rebases: the
/// rebase rewrites them, so those remotes will need a force push.
pub fn rebase_warning<'a>(rows: &[Decision<'a>]) -> Vec<&'a str> {
    if !rows.iter().any(|r| r.chosen == GroupAction::RebaseOnto) {
        return Vec::new();
    }
    rows.iter()
        .filter(|r| r.chosen != GroupAction::Skip && r.chosen != GroupAction::RebaseOnto)
        .filter(|r| {
            RemoteClass {
                relation: r.target.relation,
                rewritten: r.target.rewritten,
            }
            .holds_local(r.target.local_unmatched)
        })
        .map(|r| r.target.remote.as_str())
        .collect()
}

/// The "Then: ..." line.
pub fn then_line(mode: GroupMode, rows: &[Decision<'_>]) -> String {
    let mut steps: Vec<String> = Vec::new();
    for r in rows {
        let remote = &r.target.remote;
        match r.chosen {
            GroupAction::FastForwardFrom => steps.push(msg::step_fast_forward(remote)),
            GroupAction::MergeFrom => steps.push(msg::step_merge(remote)),
            GroupAction::RebaseOnto => steps.push(msg::step_rebase(remote)),
            _ => {}
        }
    }
    let sends = rows
        .iter()
        .filter(|r| r.chosen != GroupAction::Skip)
        .count();
    if sends > 0 && mode == GroupMode::Push {
        steps.push(msg::step_push(sends as u64));
    }
    if steps.is_empty() {
        return msg::THEN_NOTHING.get().to_string();
    }
    msg::then_line(steps.join(msg::THEN_JOIN.get()))
}

/// The request a Run sends: the decisions in plan order.
pub fn run_request(
    branch: &str,
    mode: GroupMode,
    tags: bool,
    prefer_rebase: bool,
    rows: &[Decision<'_>],
) -> RemoteGroupRunRequest {
    RemoteGroupRunRequest {
        branch: branch.to_string(),
        mode,
        targets: rows
            .iter()
            .map(|r| RunTarget::from_planned(r.target, r.chosen))
            .collect(),
        tags,
        prefer_rebase,
        ..Default::default()
    }
}

pub fn action_key(a: GroupAction) -> &'static str {
    match a {
        GroupAction::Push => "push",
        GroupAction::FastForwardFrom => "ff",
        GroupAction::MergeFrom => "merge",
        GroupAction::RebaseOnto => "rebase",
        GroupAction::ForceWithLease => "force",
        GroupAction::Skip => "skip",
    }
}

pub fn action_from_key(key: &str) -> Option<GroupAction> {
    [
        GroupAction::Push,
        GroupAction::FastForwardFrom,
        GroupAction::MergeFrom,
        GroupAction::RebaseOnto,
        GroupAction::ForceWithLease,
        GroupAction::Skip,
    ]
    .into_iter()
    .find(|a| action_key(*a) == key)
}

pub fn action_label(a: GroupAction, remote: &str) -> String {
    match a {
        GroupAction::Push => msg::ACTION_PUSH.get().to_string(),
        GroupAction::FastForwardFrom => msg::action_fast_forward(remote),
        GroupAction::MergeFrom => msg::action_merge(remote),
        GroupAction::RebaseOnto => msg::action_rebase(remote),
        GroupAction::ForceWithLease => msg::ACTION_FORCE.get().to_string(),
        GroupAction::Skip => msg::ACTION_SKIP.get().to_string(),
    }
}

/// The state cell of a plan row: its words and what colour says about it.
pub fn state_text(t: &PlannedTarget) -> (String, StateTone) {
    let counts = |a: u32, b: u32| {
        let mut out = String::new();
        if a > 0 {
            out.push_str(&format!("\u{2191}{a}"));
        }
        if b > 0 {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&format!("\u{2193}{b}"));
        }
        out
    };
    if t.missing {
        return (msg::STATE_MISSING.get().to_string(), StateTone::Bad);
    }
    if t.error.is_some() {
        return (msg::STATE_UNREACHABLE.get().to_string(), StateTone::Bad);
    }
    let (words, tone) = match t.relation {
        RemoteRelation::UpToDate => (msg::STATE_UP_TO_DATE.get().to_string(), StateTone::Good),
        RemoteRelation::LocalAhead(n) => {
            let word = if t.allowed == [GroupAction::Skip] {
                (msg::STATE_REFUSED.get(), StateTone::Bad)
            } else {
                (msg::STATE_READY.get(), StateTone::Warn)
            };
            return (format!("\u{2191}{n} {}", word.0), word.1);
        }
        RemoteRelation::RemoteAhead(n) => {
            return (
                format!("\u{2193}{n} {}", msg::STATE_BEHIND.get()),
                StateTone::Warn,
            )
        }
        RemoteRelation::Diverged { ahead, behind } => {
            let word = if t.rewritten {
                msg::STATE_REWRITTEN.get()
            } else {
                msg::STATE_DIVERGED.get()
            };
            return (
                format!("{} {word}", counts(ahead, behind)),
                if t.rewritten {
                    StateTone::Warn
                } else {
                    StateTone::Bad
                },
            );
        }
        RemoteRelation::Absent => (msg::STATE_NEW.get().to_string(), StateTone::Muted),
        RemoteRelation::Unrelated => (msg::STATE_UNRELATED.get().to_string(), StateTone::Bad),
    };
    (words, tone)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateTone {
    Good,
    Warn,
    Bad,
    Muted,
}

// ---------------------------------------------------------------------
// Step 3: the run
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct RunRow {
    pub remote: String,
    pub branch: String,
    /// `None` until the first progress report: waiting.
    pub status: Option<TargetStatus>,
    pub detail: Option<String>,
    /// What the integration did (a merge, a rebase, a fast-forward).
    pub integrated: Option<gitpoulpi_core::domain::Integration>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Going,
    Ended(GroupRunStatus),
    /// The run request itself was refused (a pending run elsewhere ...).
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunState {
    pub branch: String,
    pub mode: GroupMode,
    pub run_id: Option<String>,
    pub request: RemoteGroupRunRequest,
    pub rows: Vec<RunRow>,
    pub phase: Phase,
    pub message: String,
}

impl RunState {
    pub fn from_request(request: &RemoteGroupRunRequest) -> Self {
        Self {
            branch: request.branch.clone(),
            mode: request.mode,
            run_id: None,
            request: request.clone(),
            rows: request
                .targets
                .iter()
                .map(|t| RunRow {
                    remote: t.remote.clone(),
                    branch: t.branch.clone(),
                    status: None,
                    detail: None,
                    integrated: None,
                })
                .collect(),
            phase: Phase::Going,
            message: String::new(),
        }
    }

    pub fn going(&self) -> bool {
        self.phase == Phase::Going
    }

    /// Some target failed, was rejected, or is unknown.
    pub fn has_retryable(&self) -> bool {
        self.rows.iter().any(|r| {
            matches!(
                r.status,
                Some(
                    TargetStatus::Failed { .. }
                        | TargetStatus::Rejected { .. }
                        | TargetStatus::Unknown
                        | TargetStatus::NotAttempted
                )
            )
        }) || (matches!(
            self.phase,
            Phase::Ended(GroupRunStatus::Problems | GroupRunStatus::Canceled)
        ))
    }
}

/// One progress row's words: (glyph, text, tone).
pub fn run_row_text(row: &RunRow) -> (&'static str, String, StateTone) {
    let (glyph, text, tone) = run_row_base(row);
    match row.integrated {
        Some(i) if tone == StateTone::Good && row.status != Some(TargetStatus::UpToDate) => {
            (glyph, format!("{}, {text}", integrated_text(i)), tone)
        }
        _ => (glyph, text, tone),
    }
}

fn run_row_base(row: &RunRow) -> (&'static str, String, StateTone) {
    let why = |d: &Option<String>| d.clone().unwrap_or_default();
    match &row.status {
        None | Some(TargetStatus::NotAttempted) => (
            "\u{00B7}",
            msg::RUN_WAITING.get().to_string(),
            StateTone::Muted,
        ),
        Some(TargetStatus::Integrating) => (
            "\u{2026}",
            msg::RUN_MERGING.get().to_string(),
            StateTone::Warn,
        ),
        Some(TargetStatus::Pushing) => (
            "\u{2026}",
            msg::RUN_PUSHING.get().to_string(),
            StateTone::Warn,
        ),
        Some(TargetStatus::Integrated) => (
            "\u{2713}",
            msg::RUN_INTEGRATED.get().to_string(),
            StateTone::Good,
        ),
        Some(TargetStatus::Pushed { created: true }) => (
            "\u{2713}",
            msg::RUN_CREATED.get().to_string(),
            StateTone::Good,
        ),
        Some(TargetStatus::Pushed { created: false }) => (
            "\u{2713}",
            msg::RUN_PUSHED.get().to_string(),
            StateTone::Good,
        ),
        Some(TargetStatus::UpToDate) => (
            "\u{2713}",
            msg::RUN_UP_TO_DATE.get().to_string(),
            StateTone::Good,
        ),
        Some(TargetStatus::Skipped) => (
            "\u{00B7}",
            msg::RUN_SKIPPED.get().to_string(),
            StateTone::Muted,
        ),
        Some(TargetStatus::Rejected { reason }) => (
            "\u{2717}",
            msg::run_rejected(row.detail.clone().unwrap_or_else(|| format!("{reason:?}"))),
            StateTone::Bad,
        ),
        Some(TargetStatus::Failed { kind }) => (
            "\u{2717}",
            msg::run_failed(row.detail.clone().unwrap_or_else(|| format!("{kind:?}"))),
            StateTone::Bad,
        ),
        Some(TargetStatus::RemoteMissing) => (
            "\u{2717}",
            msg::RUN_MISSING.get().to_string(),
            StateTone::Bad,
        ),
        Some(TargetStatus::Unknown) => (
            "?",
            format!(
                "{}{}",
                msg::RUN_UNKNOWN.get(),
                if why(&row.detail).is_empty() {
                    String::new()
                } else {
                    format!(" - {}", why(&row.detail))
                }
            ),
            StateTone::Warn,
        ),
    }
}

/// The integration word for a final status where the target was combined
/// (a merge, a rebase, a fast-forward) rather than only pushed.
pub fn integrated_text(i: gitpoulpi_core::domain::Integration) -> String {
    use gitpoulpi_core::domain::Integration as I;
    match i {
        I::FastForwarded => msg::RUN_FAST_FORWARDED.get().to_string(),
        I::Merged => msg::RUN_MERGED.get().to_string(),
        I::Rebased => msg::RUN_REBASED.get().to_string(),
        I::UpToDate => msg::RUN_UP_TO_DATE.get().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Oid, TargetRole};

    fn target(remote: &str, relation: RemoteRelation, allowed: &[GroupAction]) -> PlannedTarget {
        PlannedTarget {
            remote: remote.into(),
            branch: "feature".into(),
            role: TargetRole::PushTo,
            relation,
            rewritten: false,
            ahead: 0,
            behind: 3,
            local_unmatched: None,
            remote_unmatched: None,
            suggested: allowed[0],
            allowed: allowed.to_vec(),
            lease: Some(Oid([3; 20])),
            conflicts: Vec::new(),
            same_url_as: None,
            checked: true,
            fetched: false,
            error: None,
            missing: false,
        }
    }

    #[test]
    fn stepping_wraps_through_the_allowed_actions() {
        let t = target(
            "o",
            RemoteRelation::UpToDate,
            &[GroupAction::Push, GroupAction::ForceWithLease],
        );
        assert_eq!(
            step_choice(&t, GroupAction::Push, 1),
            GroupAction::ForceWithLease
        );
        assert_eq!(
            step_choice(&t, GroupAction::Push, -1),
            GroupAction::ForceWithLease
        );
    }

    #[test]
    fn a_force_choice_is_listed_with_what_it_replaces_and_a_plain_push_is_unattended() {
        let t = target(
            "o",
            RemoteRelation::Diverged {
                ahead: 1,
                behind: 3,
            },
            &[GroupAction::Skip, GroupAction::ForceWithLease],
        );
        let force = [Decision {
            target: &t,
            chosen: GroupAction::ForceWithLease,
        }];
        assert_eq!(force_rows(&force), [("o", 3)]);
        assert!(!unattended(GroupMode::Push, false, &force));
        assert!(is_problem(&t));
        let ok = target("p", RemoteRelation::LocalAhead(1), &[GroupAction::Push]);
        let rows = [Decision {
            target: &ok,
            chosen: GroupAction::Push,
        }];
        assert!(unattended(GroupMode::Push, false, &rows));
        assert!(!unattended(GroupMode::Push, false, &[]));
        let req = run_request("feature", GroupMode::Push, true, false, &rows);
        assert_eq!(req.targets.len(), 1);
        assert!(req.tags);
    }
}
