//! The desktop's side of the shared update state machine (`gitpoulpi_link::updates`): the host that
//! repaints the window and lists the downloads in the Jobs panel, the palette's `Updates:` commands, the
//! Update panel ([`panel`]) and the Release notes window ([`notes`]).
//!
//! The state is process-wide, like the check it belongs to: [`init`] publishes `[updates]` of the
//! settings (and again whenever they change) and installs the host; the settings watcher's periodic look
//! ([`tick`]) turns what the machine left into the status line's lines and, when an update asks the window
//! to end so the updater can swap the files, into a quit. The once-a-day background check is started by `main`, never by
//! a test. Nothing here blocks the window: the actions start threads of their own.

pub mod chip;
pub mod model;
pub mod notes;
pub mod panel;

use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::JobState;
use gitpoulpi_link::updates::host::{self, LocalCancel, UpdatesHost};
use gitpoulpi_link::updates::{self as shared, UpdatesCommand};
use gpui_kit::{App, ClipboardItem, Window};

use crate::commands::status;
use crate::daemon::local_jobs;
use crate::prefs::PrefsStore;

/// What the machine asks of the window: repaint (wake what waits on the hosting notifier), and list a
/// download or an install in the Jobs panel.
pub struct DesktopHost;

impl UpdatesHost for DesktopHost {
    fn changed(&self) {
        crate::hosting::wake::notifier().bump();
    }

    fn job_started(&self, label: String, cancel: LocalCancel) -> u64 {
        local_jobs::start(label, cancel)
    }

    fn job_relabeled(&self, id: u64, label: String) {
        local_jobs::relabel(id, label);
    }

    fn job_finished(&self, id: u64, state: JobState) {
        local_jobs::finish(id, state, None);
    }
}

/// Where the check's answer is kept: `updates.json` in the data folder of the settings location.
pub fn state_path(cx: &App) -> Option<PathBuf> {
    PrefsStore::get(cx)
        .paths()
        .map(|p| p.data_dir().join("updates.json"))
}

/// Publishes `[updates]` of the settings to the state machine (see `gitpoulpi_link::updates::configure`),
/// after plugging this window's host in.
pub fn configure(cx: &App) {
    host::install(Arc::new(DesktopHost));
    let state = state_path(cx);
    shared::configure(PrefsStore::get(cx).common(), state);
}

/// At start: publishes the settings and plugs the host in.
pub fn init(cx: &mut App) {
    configure(cx);
}

/// The updater stopped this session (`gitpoulpi daemon stop --all --for-update`): the window ends at the next
/// [`tick`], through the same quit as the menu's (windows closed in order), and the process says the terminal
/// UI's one line on stderr (`gitpoulpi_link` does).
static CLOSE_FOR_UPDATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Asks the window to close for an update (called from the link's thread).
pub fn request_close_for_update() {
    CLOSE_FOR_UPDATE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Whether a close for an update is waiting, taken once.
pub fn take_close_for_update() -> bool {
    CLOSE_FOR_UPDATE.swap(false, std::sync::atomic::Ordering::SeqCst)
}

/// What the machine left for the window: a line for the status line (and the open panel), and the quit an
/// update asked for. Taken by the settings watcher's periodic look (`PrefsStore::check`), so a finished check
/// or download answers within a moment without a watcher of its own on a process-wide wake-up.
pub fn tick(cx: &mut App) {
    if let Some(line) = shared::take_message() {
        panel::note(&line, cx);
        status::set(cx, line);
    }
    if shared::auto::take_quit_request() || take_close_for_update() {
        cx.quit();
    }
}

/// `Updates: Copy Update Command`.
pub fn copy_command(cx: &mut App) -> Option<String> {
    let text = model::copy_text(&shared::snapshot());
    if text.is_empty() {
        return Some(msg::updates::WHY_NO_COMMAND.get().to_string());
    }
    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
    Some(msg::input::copied(
        msg::updates::COPY_WHAT.get(),
        text.replace('\n', " "),
    ))
}

/// `Updates: Run Update Command in a Terminal`: only for a `Show` procedure.
pub fn run_in_terminal() -> Option<String> {
    match model::terminal_command(&shared::snapshot()) {
        Some(command) => {
            shared::terminal::open(command);
            None
        }
        None => Some(msg::updates::WHY_NO_TERMINAL.get().to_string()),
    }
}

/// The commands that need no view: the shared ones, then the clipboard and the terminal. The line to say.
pub fn perform(command: UpdatesCommand, cx: &mut App) -> Option<String> {
    match command {
        UpdatesCommand::CopyCommand => copy_command(cx),
        UpdatesCommand::RunInTerminal => run_in_terminal(),
        other => shared::run_headless(other),
    }
}

/// Runs a palette command: the views open or close, the rest answers on the status line.
pub fn run(command: UpdatesCommand, window: &mut Window, cx: &mut App) {
    match command {
        UpdatesCommand::ShowPanel => panel::open(window, cx),
        UpdatesCommand::ReleaseNotes => notes::open(window, cx),
        UpdatesCommand::CloseTab => notes::close(window, cx),
        other => {
            if let Some(line) = perform(other, cx) {
                panel::note(&line, cx);
                status::set(cx, line);
            }
        }
    }
}
