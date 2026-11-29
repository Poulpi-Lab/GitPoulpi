//! The "Write with AI" worker's thread: the run itself is
//! `gitpoulpi_link::md_ai::worker`; this starts it off the render thread, with
//! the terminal's dialogs as its gates, lists it in the jobs list (with its
//! Cancel) and wakes the loop when the answer is there. The panel polls the
//! channel.

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;

use super::ai::Answer;
use crate::redraw::NotifySend as _;

pub(super) use gitpoulpi_link::md_ai::worker::Input as RunInput;

/// What the panel hands the worker; the gates are the terminal's.
pub(super) struct Input {
    pub(super) scope: super::ai::AiScope,
    pub(super) task: super::ai::AiTask,
    pub(super) cancel: Arc<std::sync::atomic::AtomicBool>,
    /// "Let the AI read the repository" was ticked for this draft.
    pub(super) read_repo: bool,
    /// Where the worker says what it read (the panel shows it).
    pub(super) context: Arc<std::sync::Mutex<Option<String>>>,
    #[cfg(test)]
    pub(super) fake: Option<super::ai::Fake>,
}

/// Starts the run; the jobs list shows it (with its Cancel) until it ends.
pub(super) fn start(input: Input) -> mpsc::Receiver<Answer> {
    let (tx, rx) = mpsc::channel();
    let label = format!(
        "{} {}",
        crate::theme::AI_SPARK,
        gitpoulpi_i18n::msg::md_editor::AI_JOB.get()
    );
    let flag = input.cancel.clone();
    let job =
        crate::jobs_ui::local_start(label, Arc::new(move || flag.store(true, Ordering::Relaxed)));
    std::thread::spawn(move || {
        let cancel = input.cancel.clone();
        let answer = gitpoulpi_link::md_ai::worker::run(RunInput {
            scope: input.scope,
            task: input.task,
            cancel: input.cancel,
            read_repo: input.read_repo,
            context: input.context,
            gates: Arc::new(crate::ai_ui::TermGates),
            #[cfg(test)]
            fake: input.fake,
            #[cfg(not(test))]
            fake: None,
        });
        let state = match &answer {
            _ if cancel.load(Ordering::Relaxed) => gitpoulpi_ipc::JobState::Canceled,
            Ok(_) => gitpoulpi_ipc::JobState::Done,
            Err(_) => gitpoulpi_ipc::JobState::Failed,
        };
        crate::jobs_ui::local_finish(job, state);
        if !cancel.load(Ordering::Relaxed) {
            let _ = tx.send_notify(answer);
        }
    });
    rx
}
