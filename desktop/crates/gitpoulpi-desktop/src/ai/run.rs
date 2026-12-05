//! Starting a request: one `std::thread` per request owns a small `current_thread` runtime and reports
//! through a slot the window's task reads, so the render thread never waits for a model, a credential
//! helper or a local agent. Cancel sends on a `oneshot`; the worker's `select!` then drops the request
//! future, which also ends a local agent's process.
//!
//! The answer is applied by the window that asked: [`start`] takes the window and a callback, spawns a
//! task on that window, shows the questions (`questions.rs`) the worker puts to it and, when the request
//! ended, runs the callback once with the [`AiOutcome`]. A window that goes away takes its request with
//! it (the task ends and the worker is canceled).

use std::sync::{Arc, Mutex};
use std::time::Instant;

use gitpoulpi_i18n::msg::ai_ui as msg;
use gpui_kit::{App, Window};
use tokio::sync::oneshot;

use gitpoulpi_link::ai_request::execute;

use super::exec::{action_label, Gates};
use super::gates::Questions;
use super::request::{AiOutcome, AiRequest};
use super::state;
use crate::commands::status;
use crate::daemon::Shared;

/// Shared by the run and the cancel entry points.
pub type CancelSlot = Arc<Mutex<Option<oneshot::Sender<()>>>>;

/// Stops the request behind `slot` (a no-op once it ended).
pub fn stop(slot: &CancelSlot) {
    if let Some(cancel) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = cancel.send(());
    }
}

/// The glyph in front of every AI line of the status line.
pub const SPARK: &str = "\u{2726}";

/// Starts `request` for the repository `backend` shows. `Err` is a sentence for the status line (AI off,
/// no profile, a request already running). `then` runs once, in `window`, when the request ended.
pub fn start(
    request: AiRequest,
    backend: &Shared,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(AiOutcome, &mut Window, &mut App) + 'static,
) -> Result<String, String> {
    if !state::enabled() {
        return Err(msg::OFF.get().into());
    }
    if state::running() {
        return Err(msg::BUSY.get().into());
    }
    let config = state::config();
    // Resolved here only to fail fast and name the profile in the status line; the worker resolves again
    // with the repository's own override, which needs a file read.
    let profile = config
        .resolve(request.action(), None)
        .map_err(|e| e.to_string())?
        .profile;
    let label = msg::label_via(action_label(request.action()), profile.display_name());

    let notifier = backend.notifier().clone();
    let questions = Questions::new(notifier.clone());
    let slot: Arc<Mutex<Option<AiOutcome>>> = Arc::new(Mutex::new(None));
    let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
    let cancel: CancelSlot = Arc::new(Mutex::new(Some(cancel_tx)));
    let env = Env {
        config,
        session: backend.session().to_string(),
        repo: gitpoulpi_core::domain::RepoRef::from_root(&backend.repo_root()),
        gates: Gates {
            questions: questions.clone(),
        },
    };
    state::set_running(state::Running {
        label: label.clone(),
        started: Instant::now(),
        cancel: cancel.clone(),
    });
    // Listed with the daemon's jobs, as the terminal UI's (`ai_ui.rs`): a failed request stays there.
    let job = {
        let stopper = cancel.clone();
        crate::daemon::local_jobs::start(
            format!("{SPARK} {label}"),
            Arc::new(move || stop(&stopper)),
        )
    };
    let host = backend.host();
    let repo_root = backend.repo_root();
    {
        let (slot, request, notifier) = (slot.clone(), request.clone(), notifier.clone());
        std::thread::spawn(move || {
            let outcome = work(env, request, cancel_rx);
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(outcome);
            notifier.bump();
        });
    }
    let waiter = notifier.clone();
    window
        .spawn(cx, async move |cx| {
            let mut then = Some(then);
            loop {
                // Read before looking, so a bump that lands in between is not missed.
                let mut seen = waiter.epoch();
                let asked = questions.take();
                if !asked.is_empty() {
                    let shown = cx.update(|window, cx| {
                        for question in asked {
                            super::questions::ask(question, window, cx);
                        }
                    });
                    if shown.is_err() {
                        break;
                    }
                }
                let ended = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                if let Some(outcome) = ended {
                    state::clear_running();
                    let job_state = match &outcome {
                        AiOutcome::Done(_, Ok(_)) => gitpoulpi_ipc::JobState::Done,
                        AiOutcome::Done(_, Err(_)) => gitpoulpi_ipc::JobState::Failed,
                        _ => gitpoulpi_ipc::JobState::Canceled,
                    };
                    let job_error = match &outcome {
                        AiOutcome::Done(_, Err(why)) => Some(why.clone()),
                        _ => None,
                    };
                    crate::daemon::local_jobs::finish(job, job_state, job_error);
                    if let Some(then) = then.take() {
                        // A sequence run waiting for this request reads how it ended.
                        let ended_as = gitpoulpi_link::ai_request::finished_of(&outcome);
                        let _ = cx.update(|window, cx| {
                            if let AiOutcome::Done(_, Err(why)) = &outcome {
                                report_failure(&host, &repo_root, why, cx);
                            }
                            then(outcome, window, cx);
                            gitpoulpi_app::ai_state::record_finished(ended_as);
                        });
                    }
                    return;
                }
                waiter.changed(&mut seen).await;
            }
            // The window is gone: end the request with it.
            if let Some(run) = state::current() {
                stop(&run.cancel);
            }
            state::clear_running();
        })
        .detach();
    Ok(format!("{SPARK} {}", msg::working_start(&label)))
}

/// A failed request, as the terminal UI reports it (`activity_log::problem`, source AI): an error entry of
/// the Activity Log keeps the reason, the status line says "AI request failed: The AI request did not
/// succeed.".
fn report_failure(
    host: &crate::daemon::host::DesktopHost,
    repo: &std::path::Path,
    why: &str,
    cx: &mut App,
) {
    use gitpoulpi_i18n::msg::failure_card as f;
    let message = gitpoulpi_core::redact(&gitpoulpi_i18n::msg::window::ai_failed(why));
    host.note_problem(f::TITLE_AI.get().to_string(), message, repo);
    status::set_error(
        cx,
        gitpoulpi_i18n::msg::window::error_line(&format!(
            "{}: {}",
            f::TITLE_AI.get(),
            f::SUMMARY_AI.get()
        )),
    );
}

/// Everything one request needs on its thread.
struct Env {
    config: gitpoulpi_config::AiConfig,
    session: String,
    repo: gitpoulpi_core::domain::RepoRef,
    gates: Gates,
}

/// The thread's work: the request against its cancel.
fn work(env: Env, request: AiRequest, cancel: oneshot::Receiver<()>) -> AiOutcome {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => return AiOutcome::Done(request, Err(msg::runtime_failed(e))),
    };
    let outcome = runtime.block_on(async {
        tokio::select! {
            result = execute(&env.gates, env.config.clone(), env.session.clone(), env.repo.clone(), request.clone()) => AiOutcome::Done(request.clone(), result),
            _ = cancel => AiOutcome::Canceled(request.clone()),
        }
    });
    // Dropping a runtime waits for its blocking threads, and on Windows a child's pipe is read on one: a
    // canceled agent whose pipe something else still holds would keep the request "being canceled".
    runtime.shutdown_background();
    // The user read the request and chose Cancel: a cancel, not a failure.
    match outcome {
        AiOutcome::Done(request, Err(why)) if why == gitpoulpi_ai::Error::Declined.to_string() => {
            AiOutcome::Canceled(request)
        }
        other => other,
    }
}
