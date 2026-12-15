//! Opening a terminal, an "Open in" entry or the AI agent on a folder: the window's half of the shared
//! launch code (`gitpoulpi_link::terminal_launch`, `open_in` and, with AI, `agent_launch`). The choices
//! come from the live settings (the user's `ui.terminal_launch` template included); the shared code
//! builds the command and starts it. A launcher that fails after it started reports through a queue the
//! periodic follow drains into the Activity Log ([`drain_late`]).

use std::path::Path;
use std::sync::Mutex;

use gitpoulpi_config::Config;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::open_in::{read_repo_info, RepoInfo};
use gitpoulpi_link::terminal_launch::{open_terminal, TerminalSettings};
use gpui_kit::App;

use crate::commands::file_ops;
use crate::prefs::PrefsStore;

/// A second start with a folder: when `ui.reuse_window` is on and a GitPoulpi window is already open
/// (the desktop window registers with its session's daemon as a viewer, as the terminal UI does), the folder
/// opens as a tab of that window and the window comes forward. `Some(code)` is the process exit code (the
/// folder was handed over, or it could not be); `None`: nothing to join, start a window here.
pub fn join_open_window(
    folder: &Path,
    session: Option<&str>,
    reuse_window: bool,
    json: bool,
) -> Option<i32> {
    if !reuse_window {
        return None;
    }
    let args = gitpoulpi_daemon::join::AddArgs {
        path: Some(folder.to_path_buf()),
        session: session.map(str::to_string),
        no_raise: false,
    };
    match gitpoulpi_daemon::join::run_add(&args, json) {
        gitpoulpi_daemon::join::AddExit::Exit(code) => Some(code),
        gitpoulpi_daemon::join::AddExit::Start => None,
    }
}

static LATE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A launcher that failed after it started (the watcher thread's report).
pub fn report_late(text: String) {
    let mut queue = LATE.lock().unwrap_or_else(|e| e.into_inner());
    if queue.len() < 16 {
        queue.push(text);
    }
}

/// Reports the failures of launchers as External tool failures (the Activity Log and the status line).
/// Cheap; called by the periodic follow.
pub fn drain_late(cx: &mut App) {
    let taken: Vec<String> = std::mem::take(&mut *LATE.lock().unwrap_or_else(|e| e.into_inner()));
    for text in taken {
        crate::problem::report(cx, crate::problem::Source::Tool, &text, None);
    }
}

/// The terminal choice of `config` (`ui.terminal_launch` and its template).
pub fn terminal_settings(config: &Config) -> TerminalSettings {
    TerminalSettings::from_ui(&config.ui)
}

/// The facts `${repo}` and `${branch}` stand for in a template, read fresh for `folder` (no web page: the
/// agent launcher has no use for it).
pub fn repo_info(folder: &Path) -> RepoInfo {
    read_repo_info(folder, &|_| None)
}

/// [`repo_info`] with `${web_url}`: the origin's page when it is on a well-known host or one of the
/// configured integrations (the terminal UI's rule, `gitpoulpi_link::open_in::web_url_of`).
pub fn repo_info_for(config: &Config, folder: &Path) -> RepoInfo {
    read_repo_info(folder, &|url| {
        gitpoulpi_link::open_in::web_url_of(url, &config.integrations)
    })
}

/// Opens the user's terminal on `folder`: their `ui.terminal_launch` template, else the platform's own.
/// The text for the status line.
pub fn terminal_here(config: &Config, folder: &Path) -> Result<String, String> {
    open_terminal(
        &terminal_settings(config),
        folder,
        &repo_info_for(config, folder),
        report_late,
    )
}

/// [`terminal_here`] with the application's live settings.
pub fn terminal_here_now(folder: &Path, cx: &App) -> Result<String, String> {
    terminal_here(PrefsStore::get(cx).common(), folder)
}

/// Runs the "Open in" entry labelled `label` (trimmed, exact, first match) on `folder`.
pub fn open_in_label(config: &Config, label: &str, folder: &Path) -> Result<String, String> {
    let wanted = label.trim();
    let ext = file_ops::External::of(config);
    let entries = file_ops::open_in_entries(&ext);
    let entry = entries
        .iter()
        .find(|e| e.label.trim() == wanted)
        .ok_or_else(|| msg::open_in_run::no_label(wanted))?;
    gitpoulpi_link::open_in::run_entry(entry, folder, repo_info_for(config, folder), report_late)
}

/// The AI agent of profile `id` (empty: the default) in a terminal on `folder`.
#[cfg(feature = "ai")]
pub fn agent_here(config: &Config, id: &str, folder: &Path) -> Result<String, String> {
    use gitpoulpi_link::agent_launch as shared;
    let terminal = terminal_settings(config);
    shared::open_here_with(&config.ai, id, folder, &agent_env(&terminal))
}

#[cfg(feature = "ai")]
fn agent_env(terminal: &TerminalSettings) -> gitpoulpi_link::agent_launch::AgentEnv<'_> {
    gitpoulpi_link::agent_launch::AgentEnv {
        terminal,
        repo_info: &repo_info,
        report: report_late,
    }
}

/// Settings' "Open the agent...": the profile's own working folder (the repository's folder or a
/// dedicated one), never a prompt.
#[cfg(feature = "ai")]
pub fn open_agent(
    config: &Config,
    profile: &gitpoulpi_config::AiProfile,
    repo_root: &Path,
) -> Result<String, String> {
    use gitpoulpi_i18n::msg::ai_page as m;
    if !gitpoulpi_link::agent_launch::is_local_agent(profile) {
        return Err(m::OPEN_AGENT_NO_AGENT.get().to_string());
    }
    let mut terminal_profile = profile.clone();
    terminal_profile.run_mode = gitpoulpi_config::AgentRunMode::Terminal;
    let folder = gitpoulpi_ai::agent_terminal::workdir_for(&terminal_profile, Some(repo_root))
        .unwrap_or_else(gitpoulpi_ai::agent_terminal::dedicated_dir);
    std::fs::create_dir_all(&folder).map_err(|e| m::open_agent_failed(e.to_string()))?;
    let terminal = terminal_settings(config);
    gitpoulpi_link::agent_launch::start_in(profile, &folder, &agent_env(&terminal))
}
