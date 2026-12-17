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
mod steps;

use gitpoulpi_i18n::msg;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gitpoulpi_app::sequences as registry;
use gitpoulpi_config::sequences::SequenceDef;
use gitpoulpi_config::AiAction;
use gitpoulpi_i18n::msg::sequence_run as m;
pub use gitpoulpi_link::sequence_exec::resolve;
use gitpoulpi_link::sequence_exec::{self as exec, Plan};
use gitpoulpi_link::sequence_machine::{
    DialogKind, PauseKind, Run, RunEffect, RunEvent, StepState,
};
pub use gitpoulpi_link::sequence_progress::{Progress, ProgressButton, ProgressKind};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Window};

use crate::commands::{self, status};

/// How often the driver looks at the run.
const TICK: Duration = Duration::from_millis(100);

struct Slot {
    run: Option<Run>,
    /// The tick holds the run (taken with [`take`], put back with [`put_back`]).
    taken: bool,
    cancel: bool,
    cont: bool,
    go_there: bool,
    details: bool,
}

static SLOT: Mutex<Slot> = Mutex::new(Slot {
    run: None,
    taken: false,
    cancel: false,
    cont: false,
    go_there: false,
    details: false,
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

/// The origin mark of the step that executes now (set while the step's command runs): a command that
/// submits under its own ticket (the composer's commit) gives it to that ticket, so the journal entries
/// it makes carry the run's mark like every other step's.
static ORIGIN: Mutex<Option<gitpoulpi_core::domain::SequenceOrigin>> = Mutex::new(None);

pub fn current_origin() -> Option<gitpoulpi_core::domain::SequenceOrigin> {
    ORIGIN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_current_origin(origin: Option<gitpoulpi_core::domain::SequenceOrigin>) {
    *ORIGIN.lock().unwrap_or_else(|e| e.into_inner()) = origin;
}

/// The Continue request. While the run waits for its tab to be on screen, Continue goes there (the
/// keyboard twin of the strip's "Go there").
pub fn request_continue() {
    with(|s| s.cont = true);
}

/// The "Details" request of a failed run: its full text in a dialog.
pub fn request_details() {
    with(|s| s.details = true);
}

/// The "Go there" request: brings the tab the run acts on to the front.
pub fn request_go_there() {
    with(|s| s.go_there = true);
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

/// Starts `def` from the repository the active tab shows. A refusal is the status line's sentence.
pub fn start(def: &SequenceDef, cx: &mut App) -> Result<(), String> {
    let root = crate::settings::active_root(cx)
        .ok_or_else(|| msg::desktop::OPEN_A_REPOSITORY_FIRST.get().to_string())?;
    if let Some(problem) = gitpoulpi_config::sequences::validate(def)
        .into_iter()
        .next()
    {
        return Err(gitpoulpi_i18n::msg::settings_sequences::cannot_run(
            problem.reason,
        ));
    }
    let run = Run::new(def, &root, Instant::now(), exec::resolve);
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

pub fn find_def(slug: &str, cx: &App) -> Option<SequenceDef> {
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
    let (cancel, cont, go_there, details) = with(|s| {
        (
            std::mem::take(&mut s.cancel),
            std::mem::take(&mut s.cont),
            std::mem::take(&mut s.go_there),
            std::mem::take(&mut s.details),
        )
    });
    let Some(mut run) = take() else {
        return false;
    };
    let mut queue: VecDeque<RunEvent> = VecDeque::new();
    if details {
        if let StepState::Failed { text, .. } = &run.state {
            show_details(text, window, cx);
        }
    }
    if cancel {
        queue.push_back(RunEvent::Cancel);
    }
    // Continue while the run waits for its tab goes to the tab.
    let waiting_tab = run.state == StepState::WaitingForWindow;
    if cont && !waiting_tab {
        queue.push_back(RunEvent::Continue);
    }
    if go_there || (cont && waiting_tab) {
        crate::app::tabs::open_in_tab(run.ctx.target_root.clone(), cx);
    }
    if !run.is_over() {
        gather(&run, &mut queue, window, cx);
    }
    while let Some(event) = queue.pop_front() {
        let before = run.state.clone();
        for effect in run.on(event) {
            carry_out(&mut run, effect, &mut queue, window, cx);
        }
        // A review the compose AI opened is answered through its dialog: its Create submits under the
        // step's ticket.
        if run.state != before && run.state == StepState::Paused(PauseKind::ComposeReview) {
            if let Some(ticket) = run.ticket {
                gitpoulpi_link::arm(ticket, exec::accepts(Plan::Compose));
            }
        }
    }
    let keep_going = !run.is_over();
    show(&run, cx);
    put_back(run);
    keep_going
}

fn show_details(text: &str, window: &mut Window, cx: &mut App) {
    use crate::dialogs::{self, Choice, Spec};
    dialogs::open(
        window,
        cx,
        Spec {
            title: ProgressButton::Details.label(),
            lines: text.lines().map(str::to_string).collect(),
            choices: vec![Choice::new(
                gitpoulpi_i18n::msg::sequence_run::REPO_REVIEW_CLOSE.get(),
            )],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        },
        |_, _| {},
        || {},
    );
}

/// The AI request a step waits for, if it is one.
fn ai_kind(run: &Run) -> Option<AiAction> {
    match run.current().map(|s| exec::plan(&s.id)) {
        Some(Plan::Ai(kind)) => Some(kind),
        Some(Plan::Compose) => Some(AiAction::CommitComposer),
        _ => None,
    }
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
        if let Some(kind) = ai_kind(run) {
            if let Some(end) = gitpoulpi_app::ai_state::take_finished(kind) {
                queue.push_back(RunEvent::AiDone(end));
            }
        }
    }
    // A dialog nobody holds a ticket for closed without an answer.
    if matches!(
        run.state,
        StepState::Paused(
            PauseKind::ComposeReview | PauseKind::Dialog(DialogKind::Other | DialogKind::Confirm)
        )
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
    // The tab the run acts on: open, or (the run just made it) opened now.
    let target = run.ctx.target_root.clone();
    let open_tabs = crate::app::tabs::shell_of(cx)
        .map(|s| s.read(cx).tab_paths())
        .unwrap_or_default();
    let target_open = open_tabs
        .iter()
        .any(|p| gitpoulpi_link::sequence_machine::same_dir(p, &target));
    if run.state == StepState::WaitingForWindow
        && !run.ctx.target_seen
        && !target_open
        && target.is_dir()
    {
        crate::app::tabs::open_in_tab(target, cx);
    }
    queue.push_back(RunEvent::Tick {
        now: Instant::now(),
        active_root,
        input_idle: idle,
        refreshes,
        target_open,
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
        RunEffect::ShowStrip | RunEffect::ApplyCompose => {}
        // A step that failed: the Activity Log's "Sequence stopped" entry (the terminal UI's).
        RunEffect::LogFailure(text) => {
            crate::problem::report(cx, crate::problem::Source::Sequence, &text, None)
        }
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
            options,
        } => {
            set_current_origin(Some(run.origin()));
            let result = steps::execute(run, step, ticket, command, &options, window, cx);
            set_current_origin(None);
            queue.push_front(RunEvent::Executed(result));
        }
    }
}

/// What the run strip above the panes shows while a run is on screen: the shared progress (words at two
/// lengths, the buttons, whether the cross cancels or dismisses).
pub struct Strip {
    pub progress: Progress,
    /// The strip's words (the long form).
    pub text: String,
    /// The run failed and waits to be dismissed.
    pub failed: bool,
    /// Continue applies right now.
    pub can_continue: bool,
    /// The run waits for its tab: "Go there" applies.
    pub go_there: bool,
    /// The failure's full text (the "Details" button).
    pub details: Option<String>,
}

/// The run strip (`None`: no run on screen). Its Continue is `Sequence: Continue`, its cross
/// `Sequence: Cancel` (which also dismisses a failed run): the same requests as their keys and rows.
pub fn strip() -> Option<Strip> {
    with(|s| {
        let run = s.run.as_ref()?;
        if matches!(run.state, StepState::Done | StepState::Canceled) {
            return None;
        }
        let progress = run.progress();
        let details = match &progress.kind {
            ProgressKind::Failed { text } => Some(text.clone()),
            _ => None,
        };
        Some(Strip {
            text: progress.texts().into_iter().next().unwrap_or_default(),
            failed: progress.close_dismisses(),
            can_continue: progress.buttons.contains(&ProgressButton::Continue),
            go_there: progress.buttons.contains(&ProgressButton::GoThere),
            details,
            progress,
        })
    })
}

/// The line of the status line for the state of the run.
fn show(run: &Run, cx: &mut App) {
    if matches!(run.state, StepState::Done | StepState::Canceled) {
        return;
    }
    let progress = run.progress();
    let text = progress.texts().into_iter().next().unwrap_or_default();
    if progress.close_dismisses() {
        status::set_notice(cx, status::Notice::error(text));
    } else if status::current(cx).as_deref() != Some(text.as_str()) {
        status::set(cx, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::palette::PaletteCommand;

    #[test]
    fn a_step_resolves_to_its_palette_command() {
        let (command, label) = resolve("stage_all");
        assert_eq!(command, Some(PaletteCommand::StageAll));
        assert!(!label.is_empty());
        assert_eq!(resolve("no_such_step").0, None);
    }
}
