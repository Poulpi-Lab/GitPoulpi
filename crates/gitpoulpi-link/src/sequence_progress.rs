//! A sequence run's progress as plain data: what a frontend shows in its run
//! strip (words at two lengths, the Continue / Go there / Details buttons, and
//! whether the close control cancels or dismisses). The terminal draws it as a
//! row over the Log; a desktop frontend draws its own widget from the same
//! values.

use crate::sequence_machine::{PauseKind, Run, StepState};
use crate::UserWait;
use gitpoulpi_i18n::msg::sequence_run as m;

/// What the run is doing, as the strip words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressKind {
    /// A step is executing.
    Running,
    /// "Next: <step>": waits for a go-ahead before the step.
    Next,
    /// The AI wrote the message: look at it first.
    ReviewMessage,
    /// The commit needs a message.
    CommitMessage,
    /// A dialog of the step's own is up.
    Dialog,
    /// A push was rejected and a person decides.
    PushRejected,
    /// Another dialog of the action waits for a person.
    WaitingUser,
    /// The step acts on a tab that is not on screen.
    WaitingTab { tab: String },
    /// The run stopped on an error.
    Failed { text: String },
}

/// The strip's buttons (the close control is [`Progress::close_dismisses`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressButton {
    Continue,
    GoThere,
    Details,
}

impl ProgressButton {
    /// The button's label in the UI language.
    pub fn label(self) -> String {
        match self {
            ProgressButton::Continue => m::BUTTON_CONTINUE.get().to_string(),
            ProgressButton::GoThere => m::BUTTON_GO_THERE.get().to_string(),
            ProgressButton::Details => m::BUTTON_DETAILS.get().to_string(),
        }
    }
}

/// One snapshot of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub name: String,
    /// 1-based position of the current step, and the total.
    pub k: usize,
    pub n: usize,
    /// The current step's label.
    pub step: String,
    pub kind: ProgressKind,
    pub buttons: Vec<ProgressButton>,
}

impl Progress {
    /// The words of the strip at every length they can be drawn at, longest
    /// first (without any leading marker).
    pub fn texts(&self) -> Vec<String> {
        let (name, k, n, step) = (&self.name, self.k, self.n, &self.step);
        let long = match &self.kind {
            ProgressKind::Failed { text } => m::strip_failed(name, k, n, step, text),
            ProgressKind::Next => m::strip_next(name, k, n, step),
            ProgressKind::ReviewMessage => m::strip_review(name, k, n),
            ProgressKind::CommitMessage => m::strip_commit_message(name, k, n),
            ProgressKind::Dialog => m::strip_dialog(name, k, n),
            ProgressKind::PushRejected => m::strip_push_rejected(name, k, n),
            ProgressKind::WaitingUser => m::strip_user(name, k, n),
            ProgressKind::WaitingTab { tab } => m::strip_waiting_tab(name, k, n, tab.clone()),
            ProgressKind::Running => m::strip_running(name, k, n, step),
        };
        let short = match &self.kind {
            ProgressKind::Failed { .. } => m::strip_stopped(name, k, n, step),
            _ => m::strip_running(name, k, n, step),
        };
        vec![long, short]
    }

    /// The close control dismisses a failed run instead of canceling a live
    /// one.
    pub fn close_dismisses(&self) -> bool {
        matches!(self.kind, ProgressKind::Failed { .. })
    }
}

impl Run {
    /// The run as the strip shows it.
    pub fn progress(&self) -> Progress {
        let (k, n) = self.position();
        let kind = match &self.state {
            StepState::Failed { text, .. } => ProgressKind::Failed { text: text.clone() },
            StepState::Paused(PauseKind::BeforeStep) => ProgressKind::Next,
            StepState::Paused(PauseKind::ReviewMessage) => ProgressKind::ReviewMessage,
            StepState::Paused(PauseKind::EmptyCommit) => ProgressKind::CommitMessage,
            StepState::Paused(PauseKind::ComposeReview | PauseKind::Dialog(_)) => {
                ProgressKind::Dialog
            }
            StepState::WaitingForUser(UserWait::PushRejected) => ProgressKind::PushRejected,
            StepState::WaitingForUser(_) => ProgressKind::WaitingUser,
            StepState::WaitingForWindow => ProgressKind::WaitingTab {
                tab: self
                    .ctx
                    .target_root
                    .file_name()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
            },
            _ => ProgressKind::Running,
        };
        let mut buttons = Vec::new();
        if self.can_continue() {
            buttons.push(ProgressButton::Continue);
        }
        match self.state {
            StepState::WaitingForWindow => buttons.push(ProgressButton::GoThere),
            StepState::Failed { .. } => buttons.push(ProgressButton::Details),
            _ => {}
        }
        Progress {
            name: self.name.clone(),
            k,
            n,
            step: self.step_label(),
            kind,
            buttons,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::sequences::{SequenceDef, StepSpec};
    use std::path::Path;
    use std::time::Instant;

    fn run() -> Run {
        let def = SequenceDef {
            id: "s".into(),
            name: "Ship".into(),
            steps: vec![StepSpec {
                run: "stage_all".into(),
                ..StepSpec::default()
            }],
            ..SequenceDef::default()
        };
        Run::new(&def, Path::new("/r"), Instant::now(), |id| {
            (None, id.to_string())
        })
    }

    #[test]
    fn a_ready_run_is_running_with_two_lengths_and_no_buttons() {
        let p = run().progress();
        assert_eq!((p.k, p.n), (1, 1));
        assert_eq!(p.kind, ProgressKind::Running);
        assert!(p.buttons.is_empty());
        assert_eq!(p.texts().len(), 2);
        assert!(!p.close_dismisses());
    }

    #[test]
    fn a_failed_run_offers_details_and_dismisses() {
        let mut r = run();
        r.state = StepState::Failed {
            step: 0,
            text: "boom".into(),
        };
        let p = r.progress();
        assert_eq!(p.buttons, vec![ProgressButton::Details]);
        assert!(p.close_dismisses());
        assert!(p.texts()[0].contains("boom"));
    }

    #[test]
    fn a_before_step_pause_offers_continue() {
        let mut r = run();
        r.state = StepState::Paused(PauseKind::BeforeStep);
        let p = r.progress();
        assert_eq!(p.kind, ProgressKind::Next);
        assert_eq!(p.buttons, vec![ProgressButton::Continue]);
    }
}
