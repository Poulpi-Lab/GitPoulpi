//! The "Write with AI" run: resolves the job (profile, key, global +
//! workspace + repository instructions), asks the model through
//! `gitpoulpi_ai::hosting_reply` (or, for a pull request description, reads
//! the commits and the diff from the daemon first) and returns the text.
//!
//! [`run`] blocks the calling thread, which is the frontend's worker thread
//! (one per run, with its own small runtime). Stop sets the flag: the
//! `select!` drops the request, which kills a local agent's process. The run
//! never touches a host: the answer is a text and nothing else. The "What is
//! sent" dialog is the job's send gate (`AiGates`), so it appears here like
//! for every other AI request.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gitpoulpi_config::AiAction;
use gitpoulpi_core::domain::RepoRef;

use super::{AiScope, AiTask, Answer, Fake};
use crate::ai_request::{prepare_for_root, prepare_remote, pull_request_hinted, AiGates};

/// One run's input.
pub struct Input {
    pub scope: AiScope,
    pub task: AiTask,
    pub cancel: Arc<AtomicBool>,
    /// "Let the AI read the repository" was ticked for this draft.
    pub read_repo: bool,
    /// Where the run says what it read (the panel shows it).
    pub context: Arc<Mutex<Option<String>>>,
    /// The frontend's dialogs (limit and "What is sent").
    pub gates: Arc<dyn AiGates>,
    /// A test's stand-in for the model, in place of the whole run.
    pub fake: Option<Fake>,
}

/// The job a task is resolved under.
pub fn action_of(task: &AiTask) -> AiAction {
    match task {
        AiTask::Reply(request) => request.target.action(),
        AiTask::PullRequest { .. } => AiAction::PullRequestDescription,
    }
}

/// Runs the request to its answer. An empty error means it was stopped.
pub fn run(input: Input) -> Answer {
    if let Some(fake) = &input.fake {
        return fake(&input.task);
    }
    let settings = gitpoulpi_config::Settings::resolve_ambient().map_err(|e| e.to_string())?;
    let config = settings.config().ai.clone();
    if !config.enabled {
        return Err(gitpoulpi_i18n::msg::ai_ui::OFF.get().to_string());
    }
    let action = action_of(&input.task);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let cancel = input.cancel.clone();
    let scope = input.scope;
    let task = input.task;
    let read_repo = input.read_repo;
    let context = input.context.clone();
    let gates = input.gates;
    let answer = runtime.block_on(async {
        let ask = async {
            let job = match &scope.root {
                Some(root) => prepare_for_root(&*gates, &config, &scope.session, root, action),
                None => prepare_remote(&*gates, &config, action),
            }?;
            match task {
                // The repository is read only when the box was ticked, and the
                // AI still only drafts.
                AiTask::Reply(request) if read_repo => {
                    let draft =
                        super::context::draft_reading(job, *request, &scope, &config).await?;
                    if let Ok(mut slot) = context.lock() {
                        *slot = super::context::line(&draft.context);
                    }
                    Ok(draft.text)
                }
                AiTask::Reply(request) => gitpoulpi_ai::hosting_reply::draft(&job, &request)
                    .await
                    .map(|d| d.text)
                    .map_err(|e| e.to_string()),
                AiTask::PullRequest {
                    source,
                    target,
                    hint,
                    draft,
                } => {
                    let Some(root) = scope.root.as_deref() else {
                        return Err(gitpoulpi_i18n::msg::md_editor::AI_NEEDS_REPOSITORY
                            .get()
                            .to_string());
                    };
                    pull_request_hinted(
                        &*gates,
                        &config,
                        &scope.session,
                        &RepoRef::from_root(root),
                        &source,
                        &target,
                        &hint,
                        draft.as_deref(),
                    )
                    .await
                    .map(|t| t.description)
                }
            }
        };
        let canceled = async {
            while !cancel.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::select! {
            result = ask => result,
            _ = canceled => Err(String::new()),
        }
    });
    runtime.shutdown_background();
    answer
}
