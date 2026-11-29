//! The data of the dialog's three steps and the pure decisions on it: which
//! action a row offers, the summary line, the rows a force confirmation
//! names, the request a Run sends. No painting and no I/O here, so the
//! rules are unit-tested without a terminal.

use std::cell::Cell;

use gitpoulpi_app::group_plan as gp;
pub(crate) use gitpoulpi_app::group_plan::{
    action_from_key, action_key, action_label, run_row_text, state_text, Phase, RunRow, RunState,
    StateTone,
};
use gitpoulpi_core::domain::{
    GroupAction, GroupMode, Oid, PlannedTarget, Remote, RemoteGroupPlan, RemoteGroupRunRequest,
    RemoteGroupStatus, TargetRef,
};

use crate::combo::{Combo, ComboOption};
use crate::daemon_link::Reply;
use crate::scrollbar::{BarDrag, Track};

/// The things a click or a key can land on, from the paint walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// A row band (select the row).
    Row(u8),
    /// A selection row's checkbox.
    Check(u8),
    /// A plan row's action combo field.
    Combo(u8),
    Remember,
    Tags,
    Button(Btn),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Btn {
    Next,
    Cancel,
    FetchAgain,
    SkipProblems,
    Run,
    Retry,
    Close,
}

/// The scrolling state of one table.
#[derive(Default)]
pub(crate) struct Scroll {
    pub top: Cell<usize>,
    pub viewport: Cell<usize>,
    pub bar: Cell<Option<Track>>,
    pub drag: BarDrag,
}

// ---------------------------------------------------------------------
// Step 1: which remotes
// ---------------------------------------------------------------------

pub(crate) struct SelRow {
    pub remote: String,
    /// The branch's name on that remote.
    pub dest: String,
    pub checked: bool,
    /// The branch's upstream: it cannot be dropped from the config by this
    /// dialog, it only is (un)ticked for this push.
    pub primary: bool,
}

pub(crate) struct Select {
    pub remotes: Option<Reply<Vec<Remote>>>,
    pub status: Option<Reply<RemoteGroupStatus>>,
    names: Option<Vec<Remote>>,
    got: Option<RemoteGroupStatus>,
    pub error: Option<String>,
    pub ready: bool,
    pub rows: Vec<SelRow>,
    pub remember: bool,
    pub cursor: usize,
    pub scroll: Scroll,
}

impl Select {
    pub fn new(remotes: Reply<Vec<Remote>>, status: Reply<RemoteGroupStatus>) -> Self {
        Self {
            remotes: Some(remotes),
            status: Some(status),
            names: None,
            got: None,
            error: None,
            ready: false,
            rows: Vec::new(),
            remember: false,
            cursor: 0,
            scroll: Scroll::default(),
        }
    }

    /// Takes the answers that came; `true` when the rows were built.
    pub fn poll(&mut self, branch: &str) -> bool {
        if let Some(answer) = self.remotes.as_ref().and_then(Reply::take) {
            self.remotes = None;
            match answer {
                Ok(names) => self.names = Some(names),
                Err(e) => self.error = Some(crate::daemon_link::error_text::error_text(&e)),
            }
        }
        if let Some(answer) = self.status.as_ref().and_then(Reply::take) {
            self.status = None;
            match answer {
                Ok(s) => self.got = Some(s),
                Err(e) => self.error = Some(crate::daemon_link::error_text::error_text(&e)),
            }
        }
        if self.ready || self.error.is_some() {
            return false;
        }
        let (Some(names), Some(status)) = (&self.names, &self.got) else {
            return false;
        };
        let configured = |name: &str| -> Option<&TargetRef> {
            status
                .remotes
                .primary
                .iter()
                .chain(status.remotes.push_to.iter())
                .find(|t| t.remote == name)
        };
        self.rows = names
            .iter()
            .map(|r| {
                let t = configured(&r.name);
                SelRow {
                    remote: r.name.clone(),
                    dest: t.map_or_else(|| branch.to_string(), |t| t.branch.clone()),
                    checked: t.is_some(),
                    primary: status
                        .remotes
                        .primary
                        .as_ref()
                        .is_some_and(|p| p.remote == r.name),
                }
            })
            .collect();
        // A branch with no configured remote at all starts with the only
        // remote there is, so Next is not a dead end.
        if self.rows.iter().all(|r| !r.checked) && self.rows.len() == 1 {
            self.rows[0].checked = true;
        }
        self.ready = true;
        true
    }

    pub fn targets(&self) -> Vec<TargetRef> {
        self.rows
            .iter()
            .filter(|r| r.checked)
            .map(|r| TargetRef {
                remote: r.remote.clone(),
                branch: r.dest.clone(),
            })
            .collect()
    }

    /// What "Remember for this branch" writes: the ticked remotes that are
    /// not the upstream become the push targets; the pull sources stay as
    /// they were.
    pub fn remember_action(&self, branch: &str) -> Option<crate::daemon_link::Action> {
        let status = self.got.as_ref()?;
        let push_to: Vec<String> = self
            .rows
            .iter()
            .filter(|r| r.checked && !r.primary)
            .map(|r| {
                TargetRef {
                    remote: r.remote.clone(),
                    branch: r.dest.clone(),
                }
                .to_value(branch)
            })
            .collect();
        let pull_from: Vec<String> = status
            .remotes
            .pull_from
            .iter()
            .map(|t| t.to_value(branch))
            .collect();
        Some(crate::daemon_link::Action::BranchSetRemotes {
            branch: branch.to_string(),
            upstream: None,
            push_to,
            pull_from,
        })
    }
}

// ---------------------------------------------------------------------
// Step 2: the plan
// ---------------------------------------------------------------------

pub(crate) struct PlanRow {
    pub t: PlannedTarget,
    pub chosen: GroupAction,
    pub combo: Combo,
}

impl PlanRow {
    fn new(t: PlannedTarget) -> Self {
        let mut combo = Combo::new("").with_click_picks();
        combo.set_options(
            t.allowed
                .iter()
                .map(|a| ComboOption::new(action_label(*a, &t.remote), action_key(*a)))
                .collect(),
        );
        let chosen = t.suggested;
        combo.select(Some(action_key(chosen).to_string()));
        Self { t, chosen, combo }
    }

    pub fn choose(&mut self, action: GroupAction) {
        if self.t.allowed.contains(&action) {
            self.chosen = action;
            self.combo.select(Some(action_key(action).to_string()));
        }
    }

    /// Steps the choice through the allowed actions (`delta` -1 / +1).
    pub fn step(&mut self, delta: isize) {
        if !self.t.allowed.is_empty() {
            self.choose(gp::step_choice(&self.t, self.chosen, delta));
        }
    }

    /// The conflict line under the row, when the chosen action integrates.
    pub fn conflict_line(&self) -> Option<String> {
        gp::conflict_line(&self.t, self.chosen)
    }

    pub fn lines(&self) -> u16 {
        1 + u16::from(self.conflict_line().is_some())
    }

    /// Whether this row is a problem "Skip problems" sets aside.
    pub fn is_problem(&self) -> bool {
        gp::is_problem(&self.t)
    }

    fn decision(&self) -> gp::Decision<'_> {
        gp::Decision {
            target: &self.t,
            chosen: self.chosen,
        }
    }
}

pub(crate) struct PlanView {
    /// `None` once the plan is in.
    pub reply: Option<Reply<RemoteGroupPlan>>,
    pub error: Option<String>,
    /// The explicit list this plan was asked for (Fetch again asks the
    /// same).
    pub targets: Option<Vec<TargetRef>>,
    pub local: Option<Oid>,
    pub rows: Vec<PlanRow>,
    pub tags: bool,
    pub cursor: usize,
    pub scroll: Scroll,
    /// `git.pull_mode` is rebase (read when the plan was asked).
    pub prefer_rebase: bool,
    pub mode: GroupMode,
    /// The Push button (and the Pull button with sources) asked for this
    /// plan: it runs by itself when every row is unattended, else the
    /// dialog stays to decide.
    pub auto_run: bool,
    /// `git.pull_mode` is fast-forward only (a pull group never merges).
    pub ff_only: bool,
}

impl PlanView {
    pub fn loading(
        reply: Reply<RemoteGroupPlan>,
        targets: Option<Vec<TargetRef>>,
        prefer_rebase: bool,
    ) -> Self {
        Self {
            reply: Some(reply),
            error: None,
            targets,
            local: None,
            rows: Vec::new(),
            tags: false,
            cursor: 0,
            scroll: Scroll::default(),
            prefer_rebase,
            mode: GroupMode::Push,
            auto_run: false,
            ff_only: false,
        }
    }

    /// A plan that is already there (a `needs_resolution` answer).
    pub fn from_plan(plan: RemoteGroupPlan, prefer_rebase: bool) -> Self {
        let mut view = Self {
            reply: None,
            error: None,
            targets: None,
            local: None,
            rows: Vec::new(),
            tags: false,
            cursor: 0,
            scroll: Scroll::default(),
            prefer_rebase,
            mode: plan.mode,
            auto_run: false,
            ff_only: false,
        };
        view.fill(plan);
        view
    }

    fn fill(&mut self, plan: RemoteGroupPlan) {
        self.local = Some(plan.local);
        self.rows = plan.targets.into_iter().map(PlanRow::new).collect();
        self.cursor = 0;
    }

    /// Takes the plan once it came; `true` when the rows changed.
    pub fn poll(&mut self) -> bool {
        let Some(answer) = self.reply.as_ref().and_then(Reply::take) else {
            return false;
        };
        self.reply = None;
        match answer {
            Ok(plan) => {
                self.error = None;
                self.fill(plan);
            }
            Err(e) => self.error = Some(crate::daemon_link::error_text::error_text(&e)),
        }
        true
    }

    pub fn ready(&self) -> bool {
        self.reply.is_none() && self.error.is_none() && !self.rows.is_empty()
    }

    fn decisions(&self) -> Vec<gp::Decision<'_>> {
        self.rows.iter().map(PlanRow::decision).collect()
    }

    /// Whether every row's default is one that needs no decision.
    pub fn unattended(&self) -> bool {
        self.ready() && gp::unattended(self.mode, self.ff_only, &self.decisions())
    }

    pub fn skip_problems(&mut self) {
        for row in self.rows.iter_mut().filter(|r| r.is_problem()) {
            row.choose(GroupAction::Skip);
        }
    }

    /// The remotes a force push replaces commits on, and how many.
    pub fn force_rows(&self) -> Vec<(&str, u32)> {
        gp::force_rows(&self.decisions())
    }

    /// Remotes that already hold the local commits while a row rebases.
    pub fn rebase_warning(&self) -> Vec<&str> {
        gp::rebase_warning(&self.decisions())
    }

    /// The "Then: ..." line.
    pub fn then_line(&self) -> String {
        gp::then_line(self.mode, &self.decisions())
    }

    /// The request a Run sends: the decisions in plan order.
    pub fn request(&self, branch: &str) -> RemoteGroupRunRequest {
        gp::run_request(
            branch,
            self.mode,
            self.tags,
            self.prefer_rebase,
            &self.decisions(),
        )
    }
}
