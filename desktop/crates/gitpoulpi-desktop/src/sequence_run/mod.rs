//! Running a user's sequence in the desktop window: the window's half of the shared state machine
//! (`gitpoulpi_link::sequence_machine`, the one the terminal UI runs too).
//!
//! One run at a time, process-wide. A driver task on the window ticks the run every 100 ms: it turns
//! what it sees (the cancel and continue requests, the ticket outcomes of the step's action, the AI's
//! end, a closed dialog, the clock) into [`RunEvent`]s and carries out the [`RunEffect`]s the machine
//! answers with. Executing a step runs the step's palette command through the one dispatcher with the
//! step's ticket *armed* (`gitpoulpi_link::arm`): the action the command submits reports under that
//! ticket, so the machine knows when the step ended and the journal marks its entries as the run's.
//!
//! What the progress shows is the run strip above the panes (words, Continue and a cross that cancels, see
//! [`strip`]) and the status line; `Sequence: Continue` and `Sequence: Cancel` are palette rows with the keys
//! of the registry. The Jobs panel entry of the terminal UI is not drawn here.
//! A run is not persisted: closing the window leaves one log line for an interrupted run.
//!
//! `repo` holds the repository's own `sequences.toml` and its trust.

pub mod repo;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gitpoulpi_app::palette::bindings::command_id;
use gitpoulpi_app::palette::{unavailable_reason, PaletteCommand, PALETTE_COMMANDS};
use gitpoulpi_app::sequences as registry;
use gitpoulpi_config::sequences::SequenceDef;
use gitpoulpi_config::AiAction;
use gitpoulpi_i18n::msg::sequence_run as m;
use gitpoulpi_link::sequence_machine::{
    DialogKind, ExecResult, PauseKind, Run, RunEffect, RunEvent, StepState,
};
use gitpoulpi_link::{Action, Ticket};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Window};

use crate::commands::{self, status, Command};

/// How often the driver looks at the run.
const TICK: Duration = Duration::from_millis(100);

struct Slot {
    run: Option<Run>,
    /// The tick holds the run (taken with [`take`], put back with [`put_back`]).
    taken: bool,
    cancel: bool,
    cont: bool,
}

static SLOT: Mutex<Slot> = Mutex::new(Slot {
    run: None,
    taken: false,
    cancel: false,
    cont: false,
});

fn with<R>(f: impl FnOnce(&mut Slot) -> R) -> R {
    f(&mut SLOT.lock().unwrap_or_else(|e| e.into_inner()))
}

/// A sequence is running (or the tick has it for this moment). A failed one still shown does not count.
pub fn active() -> bool {
    with(|s| s.taken || s.run.as_ref().is_some_and(|r| !r.is_over()))
}

/// A run is on screen: running, or failed and waiting to be dismissed.
pub fn visible() -> bool {
    with(|s| s.taken || s.run.is_some())
}

/// The run can be continued right now.
pub fn can_continue() -> bool {
    with(|s| s.run.as_ref().is_some_and(Run::can_continue))
}

/// What the run is at, for the status line and the tests.
pub fn progress() -> Option<(String, usize, usize, StepState)> {
    with(|s| {
        s.run.as_ref().map(|r| {
            let (k, n) = r.position();
            (r.name.clone(), k, n, r.state.clone())
        })
    })
}

/// The Cancel request the next tick carries out (also dismisses a failed run).
pub fn request_cancel() {
    with(|s| s.cancel = true);
}

/// The Continue request.
pub fn request_continue() {
    with(|s| s.cont = true);
}

fn take() -> Option<Run> {
    with(|s| {
        let run = s.run.take()?;
        s.taken = true;
        Some(run)
    })
}

/// Puts the run back. One that ended well or was canceled leaves; a failed one stays until dismissed.
fn put_back(run: Run) {
    let finished = run.is_over();
    let keep = !finished || matches!(run.state, StepState::Failed { .. });
    with(|s| {
        s.taken = false;
        s.run = keep.then_some(run);
    });
    if finished {
        gitpoulpi_link::disarm();
    }
}

/// Follows the active repository's own `sequences.toml`: a change of the file, its trust or the tab
/// rebuilds the keymap (a trusted file's sequences get rows and shortcuts), and a file that waits for
/// an answer says so once in the status line.
pub fn follow_repository(cx: &mut App) {
    crate::launch::drain_late(cx);
    let changed = match crate::settings::active_root(cx) {
        Some(root) => repo::sync(&root),
        None => repo::forget(),
    };
    if !changed {
        return;
    }
    crate::prefs::PrefsStore::reinstall_keymap(cx);
    if let Some(notice) = repo::notice() {
        status::set(cx, repo::notice_text(&notice));
    }
}

/// The palette command of a step id and its label in the UI language.
pub fn resolve(id: &str) -> (Option<PaletteCommand>, String) {
    match PALETTE_COMMANDS
        .iter()
        .find(|e| command_id(&e.command) == id)
    {
        Some(entry) => (Some(entry.command), entry.display_label().into_owned()),
        None => (None, id.replace('_', " ")),
    }
}

/// Starts `def` from the repository the active tab shows. A refusal is the status line's sentence.
pub fn start(def: &SequenceDef, cx: &mut App) -> Result<(), String> {
    let root = crate::settings::active_root(cx)
        .ok_or_else(|| crate::strings::OPEN_A_REPOSITORY_FIRST.to_string())?;
    if let Some(problem) = gitpoulpi_config::sequences::validate(def)
        .into_iter()
        .next()
    {
        return Err(gitpoulpi_i18n::msg::settings_sequences::cannot_run(
            problem.reason,
        ));
    }
    let run = Run::new(def, &root, Instant::now(), resolve);
    let refusal = with(|s| {
        if s.taken || s.run.as_ref().is_some_and(|r| !r.is_over()) {
            let (name, k, n) = s
                .run
                .as_ref()
                .map(|r| {
                    let (k, n) = r.position();
                    (r.name.clone(), k, n)
                })
                .unwrap_or_default();
            return Some(m::say_running(name, k as u64, n as u64));
        }
        s.run = Some(run);
        s.cancel = false;
        s.cont = false;
        None
    });
    if let Some(text) = refusal {
        return Err(text);
    }
    Ok(())
}

/// Starts the sequence in keymap `slot`: this installation's own, else the repository's trusted one,
/// read again right now (what runs is what is trusted at this moment).
pub fn start_slot(slot: u16, window: &mut Window, cx: &mut App) {
    let Some(info) = registry::info(slot) else {
        return;
    };
    let def = find_def(info.slug, cx);
    let Some(def) = def else {
        status::set_error(cx, m::def_gone(&info.name));
        return;
    };
    match start(&def, cx) {
        Ok(()) => drive(window, cx),
        Err(why) => status::set_error(cx, why),
    }
}

/// Starts `def` (the Sequences page's "Run now").
pub fn start_def(def: &SequenceDef, window: &mut Window, cx: &mut App) -> Result<(), String> {
    start(def, cx)?;
    drive(window, cx);
    Ok(())
}

fn find_def(slug: &str, cx: &App) -> Option<SequenceDef> {
    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    gitpoulpi_config::sequences::visible_sequences(&config, crate::commands::keys::INSTALL_ID, None)
        .into_iter()
        .map(|(d, _)| d)
        .find(|d| d.id == slug)
        .or_else(|| {
            let root = crate::settings::active_root(cx)?;
            repo::fresh_trusted(&root)
                .into_iter()
                .find(|d| d.id == slug)
        })
}

/// The driver: one task per run that ticks until the run is over. A second call while one drives is a
/// harmless extra task that ends with the first tick that finds nothing to do.
fn drive(window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(TICK).await;
        let more = handle
            .update(cx, |_, window, cx| tick(window, cx))
            .unwrap_or(false);
        if !more {
            break;
        }
    })
    .detach();
}

/// One step of the driver. `true` while the run goes on.
pub fn tick(window: &mut Window, cx: &mut App) -> bool {
    let (cancel, cont) = with(|s| (std::mem::take(&mut s.cancel), std::mem::take(&mut s.cont)));
    let Some(mut run) = take() else {
        return false;
    };
    let mut queue: VecDeque<RunEvent> = VecDeque::new();
    if cancel {
        queue.push_back(RunEvent::Cancel);
    }
    if cont {
        queue.push_back(RunEvent::Continue);
    }
    if !run.is_over() {
        gather(&run, &mut queue, window, cx);
    }
    while let Some(event) = queue.pop_front() {
        for effect in run.on(event) {
            carry_out(&mut run, effect, &mut queue, window, cx);
        }
    }
    let keep_going = !run.is_over();
    show(&run, cx);
    put_back(run);
    keep_going
}

/// What this moment has to tell the machine besides the requests.
fn gather(run: &Run, queue: &mut VecDeque<RunEvent>, window: &mut Window, cx: &mut App) {
    if let Some(ticket) = run.ticket {
        for outcome in gitpoulpi_link::take_for(ticket) {
            queue.push_back(RunEvent::StepDone { ticket, outcome });
        }
    }
    let idle = !window.has_active_dialog(cx) && commands::picker::current(cx).is_none();
    if run.state == StepState::AwaitingAi {
        if let Some(kind) = run.current().and_then(|s| ai_kind(&s.id)) {
            if let Some(end) = gitpoulpi_app::ai_state::take_finished(kind) {
                queue.push_back(RunEvent::AiDone(end));
            }
        }
    }
    // A dialog nobody holds a ticket for closed without an answer.
    if matches!(
        run.state,
        StepState::Paused(PauseKind::ComposeReview | PauseKind::Dialog(DialogKind::Other))
    ) {
        let waiting = run
            .ticket
            .is_some_and(|t| gitpoulpi_link::armed() == Some(t));
        if waiting && idle {
            queue.push_back(RunEvent::DialogClosed);
        }
    }
    let (active_root, refreshes) = match crate::app::workspace_of(cx) {
        Some(ws) => {
            let ws = ws.read(cx);
            (ws.backend().repo_root(), ws.live_refreshes())
        }
        None => (PathBuf::new(), 0),
    };
    queue.push_back(RunEvent::Tick {
        now: Instant::now(),
        active_root,
        input_idle: idle,
        refreshes,
        target_open: true,
    });
}

fn carry_out(
    run: &mut Run,
    effect: RunEffect,
    queue: &mut VecDeque<RunEvent>,
    window: &mut Window,
    cx: &mut App,
) {
    match effect {
        // The failure is on the status line (`Say`); the Activity Log entry is the terminal UI's.
        RunEffect::ShowStrip | RunEffect::ApplyCompose | RunEffect::LogFailure(_) => {}
        RunEffect::Say(text) => status::set(cx, text),
        RunEffect::CancelJob => {
            if let Some(ticket) = run.ticket {
                gitpoulpi_link::cancel_ticket(ticket);
            }
            #[cfg(feature = "ai")]
            if crate::ai::running() {
                crate::ai::cancel();
            }
            status::set(cx, m::SAY_STOPPING.get());
        }
        RunEffect::Finish => gitpoulpi_link::disarm(),
        RunEffect::Execute {
            step,
            ticket,
            command,
            ..
        } => {
            let label = run.steps[step].label.clone();
            let result = execute(command, &label, ticket, window, cx);
            queue.push_front(RunEvent::Executed(result));
        }
    }
}

/// The words of the run strip for the state of the run, and whether it is a failure. `None` for a run that
/// ended (the effects of the end said it).
fn strip_text(run: &Run) -> Option<(String, bool)> {
    let (k, n) = run.position();
    let (k, n) = (k as u64, n as u64);
    let step = run.step_label();
    let text = match &run.state {
        StepState::Ready | StepState::Submitted(_) | StepState::AwaitingAi => {
            m::strip_running(&run.name, k, n, step)
        }
        StepState::WaitingForWindow => {
            m::strip_waiting_tab(&run.name, k, n, run.ctx.target_root.display().to_string())
        }
        StepState::Paused(PauseKind::BeforeStep) => m::strip_next(&run.name, k, n, step),
        StepState::Paused(PauseKind::ReviewMessage) => m::strip_review(&run.name, k, n),
        StepState::Paused(PauseKind::EmptyCommit) => m::strip_commit_message(&run.name, k, n),
        StepState::Paused(PauseKind::Dialog(_) | PauseKind::ComposeReview) => {
            m::strip_dialog(&run.name, k, n)
        }
        StepState::WaitingForUser(_) => m::strip_user(&run.name, k, n),
        StepState::Failed { text, .. } => {
            return Some((m::strip_failed(&run.name, k, n, step, text), true));
        }
        StepState::Done | StepState::Canceled => return None,
    };
    Some((text, false))
}

/// What the run strip above the panes shows while a run is on screen.
pub struct Strip {
    pub text: String,
    /// The run failed and waits to be dismissed.
    pub failed: bool,
    /// Continue applies right now.
    pub can_continue: bool,
}

/// The run strip (`None`: no run on screen). Its Continue is `Sequence: Continue`, its cross
/// `Sequence: Cancel` (which also dismisses a failed run): the same requests as their keys and rows.
pub fn strip() -> Option<Strip> {
    with(|s| {
        let run = s.run.as_ref()?;
        let (text, failed) = strip_text(run)?;
        Some(Strip {
            text,
            failed,
            can_continue: run.can_continue(),
        })
    })
}

/// The line of the status line for the state of the run.
fn show(run: &Run, cx: &mut App) {
    match strip_text(run) {
        Some((text, true)) => status::set_notice(cx, status::Notice::error(text)),
        Some((text, false)) if status::current(cx).as_deref() != Some(text.as_str()) => {
            status::set(cx, text);
        }
        _ => {}
    }
}

fn ai_kind(id: &str) -> Option<AiAction> {
    match id {
        "ai_generate_commit_message" => Some(AiAction::CommitMessage),
        _ => None,
    }
}

/// Which submitted action counts as the step's own (a stray stage click during a pause must not take
/// the ticket of a commit).
fn accepts(id: &str) -> fn(&Action) -> bool {
    match id {
        "stage_all" => |a| matches!(a, Action::StageAll),
        "commit" | "commit_now" => |a| matches!(a, Action::Commit { .. }),
        "push" | "force_push_with_lease" => {
            |a| matches!(a, Action::Push { .. } | Action::PullThenPush { .. })
        }
        _ => |_| true,
    }
}

/// Steps that return at once, with nothing to wait for (opening a terminal or a folder).
fn is_instant(id: &str) -> bool {
    matches!(id, "tab_dir_terminal" | "tab_open_in_default")
}

/// Executes one step: its command runs with `ticket` armed for the action it submits.
fn execute(
    command: Option<PaletteCommand>,
    label: &str,
    ticket: Ticket,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    let Some(command) = command else {
        return ExecResult::Refused(m::step_unknown(label));
    };
    let id = command_id(&command);
    let ctx = commands::context::window_state(window, cx).palette_context();
    if let Some(reason) = unavailable_reason(command, ctx) {
        return ExecResult::Refused(m::step_unavailable(label, reason));
    }
    if commands::ops::op_for(Command::Palette(command)).is_none() {
        return ExecResult::Refused(crate::strings::not_available_yet(label));
    }
    gitpoulpi_link::disarm();
    status::clear(cx);
    let ai = ai_kind(&id);
    if ai.is_some() {
        // An end left over from an earlier request is not this step's.
        while gitpoulpi_app::ai_state::take_finished(AiAction::CommitMessage).is_some() {}
    }
    gitpoulpi_link::arm(ticket, accepts(&id));
    commands::run(Command::Palette(command), window, cx);
    let used = gitpoulpi_link::armed() != Some(ticket);
    if ai.is_some() {
        gitpoulpi_link::disarm();
        #[cfg(feature = "ai")]
        if crate::ai::running() {
            return ExecResult::AiStarted;
        }
        return refusal(label, cx);
    }
    if is_instant(&id) {
        gitpoulpi_link::disarm();
        return ExecResult::Instant;
    }
    if used {
        return ExecResult::Submitted;
    }
    // Not submitted: a form or prompt of the command (its submit takes the armed ticket), or a commit
    // without a message (the person gives one, and the commit takes the ticket).
    if matches!(id.as_str(), "commit" | "commit_now") {
        return ExecResult::EmptyCommit;
    }
    if window.has_active_dialog(cx) || commands::picker::current(cx).is_some() {
        return ExecResult::Dialog(DialogKind::Other);
    }
    gitpoulpi_link::disarm();
    refusal(label, cx)
}

fn refusal(label: &str, cx: &App) -> ExecResult {
    ExecResult::Refused(
        status::current(cx)
            .map(|s| s.to_string())
            .unwrap_or_else(|| m::step_failed_start(label)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_resolves_to_its_palette_command() {
        let (command, label) = resolve("stage_all");
        assert_eq!(command, Some(PaletteCommand::StageAll));
        assert!(!label.is_empty());
        assert_eq!(resolve("no_such_step").0, None);
    }

    #[test]
    fn only_the_steps_own_action_takes_the_ticket() {
        assert!(accepts("stage_all")(&Action::StageAll));
        assert!(!accepts("commit")(&Action::StageAll));
        assert!(accepts("fetch")(&Action::StageAll));
    }
}
