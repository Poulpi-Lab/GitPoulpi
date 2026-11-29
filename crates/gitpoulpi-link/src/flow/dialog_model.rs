//! The model under the Flow dialogs (Start / Finish / Sync / Promote / Set
//! parent / Resume): what a dialog is for, the request its answers make, the
//! progress of a running action, and the words that name them. A frontend
//! keeps the widgets (combo boxes, focus, painting) and asks this module what
//! to send and what a daemon event did to the run.

use std::collections::BTreeMap;
use std::time::Instant;

use gitpoulpi_app::flow::view::FlowView;
use gitpoulpi_core::workflow::{FinishMode, HooksTrust, MergeRequestSpec};
use gitpoulpi_i18n::msg::flow as msg;

use super::actions::{FlowEvent, FlowOp, FlowPreview, FlowRequest, FlowStep, StepKind};

/// What the dialog is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowKind {
    /// Start a topic branch; `Some(i)` fixes the type (the i-th of the
    /// workflow), `None` lets the form's first row choose.
    Start(Option<usize>),
    Finish,
    Sync,
    Promote,
    SetParent,
    /// Continue or abort an action a conflict stopped (reopened after the
    /// conflicts were resolved in the usual tools).
    Resume,
}

/// Whether the preview's hooks must be trusted before they may run.
pub fn untrusted(preview: &FlowPreview) -> bool {
    matches!(preview.trust, HooksTrust::Untrusted { .. }) && !preview.hook_lines.is_empty()
}

/// Whether the branch's type leaves the finish mode to the user.
pub fn finish_asks(view: &FlowView, branch: &str) -> bool {
    let Some(type_id) = view.branch(branch).and_then(|b| b.type_id.clone()) else {
        return false;
    };
    view.topics()
        .iter()
        .any(|t| t.id == type_id && t.finish_mode == Some(FinishMode::Ask))
}

/// The plain title of a dialog (no decoration).
pub fn plain_title(kind: FlowKind, view: &FlowView, topic: usize, branch: &str) -> String {
    match kind {
        FlowKind::Start(_) => view
            .topics()
            .get(topic)
            .map(|t| msg::start_type(t.display_label()))
            .unwrap_or_default(),
        FlowKind::Finish => msg::title_finish(branch),
        FlowKind::Sync => msg::title_sync(branch),
        FlowKind::Promote => msg::TITLE_PROMOTE.get().to_string(),
        FlowKind::SetParent => msg::title_set_parent(branch),
        FlowKind::Resume => msg::TITLE_RESUME.get().to_string(),
    }
}

/// What the dialog's widgets hold, as plain data, when the request is made.
pub struct RequestInputs<'a> {
    pub view: &'a FlowView,
    /// The Start form's topic type (index into the workflow's topics).
    pub topic: usize,
    /// The pattern's token values the form collected.
    pub fields: BTreeMap<String, String>,
    /// The branch name the pattern renders, or why it cannot.
    pub name: &'a dyn Fn() -> Result<String, String>,
    /// Where a Start begins: the chosen reference, else the current branch.
    pub start_point: Option<String>,
    pub publish: bool,
    /// The branch Finish / Sync / Set parent act on.
    pub branch: &'a str,
    /// Finish asks how: the form has the mode row.
    pub finish_asks: bool,
    /// The target row's selection (a finish mode key, a base or a parent).
    pub target: Option<&'a str>,
    pub with_children: bool,
    pub run_hooks: bool,
    /// The concrete branch standing for a base reference.
    pub concrete: &'a dyn Fn(&str) -> Option<String>,
}

/// The request the answers make, or why there is none (an empty reason for a
/// Resume, which has nothing to ask).
pub fn build_request(kind: FlowKind, i: &RequestInputs<'_>) -> Result<FlowRequest, String> {
    let op = match kind {
        FlowKind::Start(_) => {
            let topic = i
                .view
                .topics()
                .get(i.topic)
                .ok_or_else(|| msg::WHY_NO_SUCH_TYPE.get().to_string())?;
            let name = (i.name)()?;
            let start_point = i
                .start_point
                .clone()
                .ok_or_else(|| msg::WHY_NO_START_POINT.get().to_string())?;
            FlowOp::Start {
                type_id: topic.id.clone(),
                fields: i.fields.clone(),
                name,
                start_point,
                publish: i.publish,
            }
        }
        FlowKind::Finish => FlowOp::Finish {
            branch: i.branch.to_string(),
            mode: match i.target.filter(|_| i.finish_asks) {
                Some("merge-request") => Some(FinishMode::MergeRequest),
                Some(_) => Some(FinishMode::LocalMerge),
                None => None,
            },
        },
        FlowKind::Resume => return Err(String::new()),
        FlowKind::Sync => FlowOp::Sync {
            branch: i.branch.to_string(),
            with_children: i.with_children,
        },
        FlowKind::Promote => {
            let to = i
                .target
                .ok_or_else(|| msg::WHY_NO_TARGET.get().to_string())?
                .to_string();
            let parent = i
                .view
                .report
                .workflow
                .bases
                .iter()
                .find(|b| b.name == to)
                .and_then(|b| b.parent.clone())
                .ok_or_else(|| msg::WHY_NO_TARGET.get().to_string())?;
            let from = (i.concrete)(&parent).unwrap_or(parent);
            let to = (i.concrete)(&to).unwrap_or(to);
            FlowOp::Promote { from, to }
        }
        FlowKind::SetParent => FlowOp::SetParent {
            branch: i.branch.to_string(),
            parent: i
                .target
                .ok_or_else(|| msg::WHY_NO_TARGET.get().to_string())?
                .to_string(),
        },
    };
    Ok(FlowRequest {
        op,
        run_hooks: i.run_hooks,
    })
}

/// A step's place in the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Pending,
    Running(Instant),
    Done,
    Failed,
}

/// What one event did to the run.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    /// Progress; keep reading.
    Progress,
    /// The daemon pushed the branch: open this merge request (keep reading).
    MergeRequest(MergeRequestSpec),
    /// A step stopped the run. With `conflict` the repository is mid-merge
    /// and the user may Continue or Abort.
    Failed {
        message: String,
        conflict: bool,
    },
    Finished,
}

/// The steps of a run and where each one stands.
#[derive(Debug, Clone, PartialEq)]
pub struct RunProgress {
    pub steps: Vec<FlowStep>,
    pub state: Vec<StepState>,
}

impl RunProgress {
    /// Every step pending.
    pub fn new(steps: Vec<FlowStep>) -> Self {
        let state = vec![StepState::Pending; steps.len()];
        Self { steps, state }
    }

    /// The steps of a previewed action as they will run: hooks only when
    /// they may.
    pub fn from_preview(preview: &FlowPreview, run_hooks: bool) -> Self {
        Self::new(
            preview
                .steps
                .iter()
                .filter(|s| s.kind != StepKind::Hook || run_hooks)
                .cloned()
                .collect(),
        )
    }

    /// A stopped run reopened: the steps before `failed` are done, that one
    /// failed, the rest pending.
    pub fn stopped_at(steps: Vec<FlowStep>, failed: usize) -> Self {
        let state = (0..steps.len())
            .map(|i| match i.cmp(&failed) {
                std::cmp::Ordering::Less => StepState::Done,
                std::cmp::Ordering::Equal => StepState::Failed,
                std::cmp::Ordering::Greater => StepState::Pending,
            })
            .collect();
        Self { steps, state }
    }

    /// Takes one daemon event into the run.
    pub fn apply(&mut self, event: FlowEvent) -> Applied {
        match event {
            FlowEvent::StepStarted(i) => {
                if let Some(s) = self.state.get_mut(i) {
                    *s = StepState::Running(Instant::now());
                }
                Applied::Progress
            }
            FlowEvent::StepDone(i) => {
                if let Some(s) = self.state.get_mut(i) {
                    *s = StepState::Done;
                }
                Applied::Progress
            }
            FlowEvent::StepFailed {
                index,
                message,
                conflict,
            } => {
                if let Some(s) = self.state.get_mut(index) {
                    *s = StepState::Failed;
                }
                Applied::Failed { message, conflict }
            }
            FlowEvent::Steps(steps) => {
                *self = Self::new(steps);
                Applied::Progress
            }
            FlowEvent::MergeRequest(spec) => Applied::MergeRequest(spec),
            FlowEvent::Finished => {
                for s in &mut self.state {
                    if matches!(s, StepState::Pending | StepState::Running(_)) {
                        *s = StepState::Done;
                    }
                }
                Applied::Finished
            }
        }
    }

    /// The failed step goes back to pending (a retry after Continue).
    pub fn retry_failed(&mut self) {
        for s in &mut self.state {
            if *s == StepState::Failed {
                *s = StepState::Pending;
            }
        }
    }
}

/// `1. text`, `1. $ hook`, `1. ! destructive step`: a step's line and its
/// kind (the frontend picks the emphasis).
pub fn step_text(index: usize, step: &FlowStep) -> (String, StepKind) {
    let text = match step.kind {
        StepKind::Normal => format!("{}. {}", index + 1, step.text),
        StepKind::Hook => format!("{}. $ {}", index + 1, step.text),
        StepKind::Destructive => format!("{}. ! {}", index + 1, step.text),
    };
    (text, step.kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> Vec<FlowStep> {
        vec![
            FlowStep::new("a", StepKind::Normal),
            FlowStep::new("b", StepKind::Hook),
            FlowStep::new("c", StepKind::Destructive),
        ]
    }

    #[test]
    fn events_move_the_steps_and_a_failure_stops_the_run() {
        let mut run = RunProgress::new(steps());
        assert_eq!(run.apply(FlowEvent::StepStarted(0)), Applied::Progress);
        assert!(matches!(run.state[0], StepState::Running(_)));
        run.apply(FlowEvent::StepDone(0));
        assert_eq!(run.state[0], StepState::Done);
        let stop = run.apply(FlowEvent::StepFailed {
            index: 1,
            message: "no".into(),
            conflict: true,
        });
        assert_eq!(
            stop,
            Applied::Failed {
                message: "no".into(),
                conflict: true
            }
        );
        assert_eq!(run.state[1], StepState::Failed);
        run.retry_failed();
        assert_eq!(run.state[1], StepState::Pending);
        run.apply(FlowEvent::Finished);
        assert!(run.state.iter().all(|s| *s == StepState::Done));
    }

    #[test]
    fn a_new_step_list_replaces_the_guess_and_hooks_follow_the_checkbox() {
        let mut run = RunProgress::new(steps());
        run.apply(FlowEvent::Steps(vec![FlowStep::new("x", StepKind::Normal)]));
        assert_eq!(run.steps.len(), 1);
        assert_eq!(run.state, [StepState::Pending]);
        let preview = FlowPreview {
            steps: steps(),
            ..Default::default()
        };
        assert_eq!(RunProgress::from_preview(&preview, false).steps.len(), 2);
        assert_eq!(RunProgress::from_preview(&preview, true).steps.len(), 3);
        let stopped = RunProgress::stopped_at(steps(), 1);
        assert_eq!(
            stopped.state,
            [StepState::Done, StepState::Failed, StepState::Pending]
        );
    }

    #[test]
    fn step_lines_mark_hooks_and_destructive_steps() {
        let s = steps();
        assert_eq!(step_text(0, &s[0]).0, "1. a");
        assert_eq!(step_text(1, &s[1]).0, "2. $ b");
        assert_eq!(
            step_text(2, &s[2]),
            ("3. ! c".to_string(), StepKind::Destructive)
        );
    }
}
