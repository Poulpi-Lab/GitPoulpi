//! Opening a terminal, an "Open in" entry or the AI agent on a folder: the window's half of the shared
//! launch code (`gitpoulpi_link::terminal_launch`, `open_in` and, with AI, `agent_launch`). The choices
//! come from the live settings (the user's `ui.terminal_launch` template included); the shared code
//! builds the command and starts it. A launcher that fails after it started reports through a queue the
//! periodic follow drains into the Activity Log ([`drain_late`]).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gitpoulpi_config::Config;
use gitpoulpi_daemon::join;
use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::ui::ViewerInfo;
use gitpoulpi_link::open_in::{read_repo_info, RepoInfo};
use gitpoulpi_link::terminal_launch::{open_terminal, TerminalSettings};
use gpui_kit::App;

use crate::cli::Args;
use crate::commands::file_ops;
use crate::prefs::PrefsStore;

/// The test hook of the launch tests (`tests/single_window.rs`): set, a start that would open a window
/// prints `{"action":"start",...}` and exits 0 instead, so the tests never open a real window.
pub const PRINT_START_ENV: &str = "GITPOULPI_DESKTOP_PRINT_START";

/// The viewer ids of desktop windows (`gitpoulpi_link::ui_viewer::set_frontend("desktop")` in `main`). A
/// start only ever joins one of these: never a terminal UI's window, even in the same daemon.
pub const DESKTOP_VIEWER_PREFIX: &str = "desktop-";

/// Whether `viewer` is a desktop window.
pub fn is_desktop_viewer(viewer: &ViewerInfo) -> bool {
    viewer.id.0.starts_with(DESKTOP_VIEWER_PREFIX)
}

/// The sessions that have a desktop window, each with only its desktop windows (most recently focused
/// first, as the daemon lists them).
pub fn desktop_candidates(found: Vec<join::SessionViewers>) -> Vec<join::Candidate> {
    join::candidates(
        found
            .into_iter()
            .map(|mut s| {
                s.viewers.retain(is_desktop_viewer);
                s
            })
            .collect(),
    )
}

/// The window a start goes to: `wanted` (`--session`) when it has one, else none; without it the
/// folder's own session (`home`) when it has one, else the session whose window was focused last (a start
/// never asks which). Ties keep the first.
pub fn pick(cands: &[join::Candidate], wanted: Option<&str>, home: Option<&str>) -> Option<usize> {
    if let Some(name) = wanted {
        return cands.iter().position(|c| c.session == name);
    }
    if let Some(i) = home.and_then(|h| cands.iter().position(|c| c.session == h)) {
        return Some(i);
    }
    let mut best: Option<(usize, i64)> = None;
    for (i, c) in cands.iter().enumerate() {
        let focus = c
            .viewers
            .iter()
            .map(|v| v.last_focus_at.unwrap_or(0))
            .max()
            .unwrap_or(0);
        if best.is_none_or(|(_, b)| focus > b) {
            best = Some((i, focus));
        }
    }
    best.map(|(i, _)| i)
}

/// Whether a start looks for the open window at all: `--add` always does, `--new-window` never, else
/// "Reuse an existing window" (`ui.reuse_window` of `desktop.toml`) decides.
pub fn looks_for_window(args: &Args, reuse_window: bool) -> bool {
    !args.new_window && (args.add.is_some() || reuse_window)
}

/// The folder a start is about and whether it was named (`--add PATH`, `PATH`, `--repo PATH`), else the
/// current directory.
pub fn start_folder(args: &Args) -> (PathBuf, bool) {
    match &args.add {
        Some(Some(path)) => (path.clone(), true),
        _ => (args.repo.clone(), args.explicit_repo),
    }
}

/// Single window: when [`looks_for_window`] and a desktop window is open, the folder becomes a tab of it
/// (the open tab is shown when the folder already is one) and the window comes forward; a start from a
/// shortcut with no folder, or from a folder outside any repository, only brings the window forward.
/// `Some(code)`: this process is done, exit with it. `None`: open a window here (nothing open, or the open
/// window did not answer: a start is never swallowed).
///
/// The way there is the session daemon the window registers with as a viewer (`UiQuery(Viewers)`, then
/// `UiQuery(Raise)` and `UiShow(ShowTab)`, `gitpoulpi_daemon::join`, what the terminal UI's `--add` uses);
/// the daemons are the desktop's own (`crate::namespace`). Bringing the window forward: Windows lets the
/// window take the foreground (`AllowSetForegroundWindow` here, then the window activates itself); on
/// Wayland the toolkit asks the compositor with an activation token of its own, and the compositor may
/// only mark the window as wanting attention.
pub fn single_window(args: &Args, reuse_window: bool) -> Option<i32> {
    if !looks_for_window(args, reuse_window) {
        return None;
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime.block_on(hand_over(args))
}

async fn hand_over(args: &Args) -> Option<i32> {
    let found = join::scan_sessions_within(None, join::PROBE_TIMEOUT).await;
    let cands = desktop_candidates(found);
    let (folder, named) = start_folder(args);
    let home = gitpoulpi_config::default_session_name(&folder);
    let chosen = &cands[pick(&cands, args.session.as_deref(), Some(&home))?];
    let raise = !args.no_raise;
    // A shortcut names no folder: its start shows the window, as the terminal UI's shortcut does.
    let repo = if args.launcher && !named {
        Err(String::new())
    } else {
        join::resolve_repo(Some(&folder))
    };
    match repo {
        Ok(repo) => match join::join_session(chosen, &repo, raise).await {
            Ok(joined) => {
                println!("{}", joined.line());
                Some(join::exit_code(&join::AddOutcome::Joined(Box::new(joined))))
            }
            Err(_) => None,
        },
        Err(message) => {
            let shown = !raise || show_window(chosen).await;
            if named && !message.is_empty() {
                eprintln!("gitpoulpi-desktop: {message}");
                return Some(1);
            }
            shown.then(|| {
                println!("showed the open window of session `{}`", chosen.session);
                0
            })
        }
    }
}

/// Brings `candidate`'s most recently focused window forward; whether it answered.
async fn show_window(candidate: &join::Candidate) -> bool {
    let Some(window) = candidate.viewers.first() else {
        return false;
    };
    join::allow_foreground(window.pid);
    let endpoint = gitpoulpi_ipc::Endpoint::new(candidate.port, candidate.token.clone());
    join::raise_window(&endpoint, &window.id)
        .await
        .is_some_and(|answer| answer.raised)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn viewer(id: &str, focus: Option<i64>) -> ViewerInfo {
        ViewerInfo {
            id: gitpoulpi_ipc::ui::ViewerId(id.into()),
            pid: 1,
            active_repo: None,
            tabs: Vec::new(),
            focused: None,
            agent_control: true,
            last_focus_at: focus,
        }
    }

    fn found(session: &str, viewers: Vec<ViewerInfo>) -> join::SessionViewers {
        join::SessionViewers {
            session: session.into(),
            port: 1,
            token: None,
            viewers,
        }
    }

    fn args(words: &[&str]) -> Args {
        crate::cli::parse(words.iter().map(|w| w.to_string()), PathBuf::from("/cwd")).unwrap()
    }

    #[test]
    fn only_desktop_windows_are_candidates() {
        let cands = desktop_candidates(vec![
            found("tui-only", vec![viewer("tui-1-a", Some(9))]),
            found(
                "both",
                vec![viewer("tui-2-b", Some(9)), viewer("desktop-3-c", Some(1))],
            ),
        ]);
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].session, "both");
        assert_eq!(cands[0].viewers.len(), 1);
        assert_eq!(cands[0].viewers[0].id.0, "desktop-3-c");
    }

    #[test]
    fn the_named_session_then_the_folders_then_the_one_focused_last() {
        let cands = desktop_candidates(vec![
            found("a", vec![viewer("desktop-1", Some(5))]),
            found("b", vec![viewer("desktop-2", Some(7))]),
        ]);
        assert_eq!(pick(&cands, Some("a"), Some("b")), Some(0));
        assert_eq!(pick(&cands, Some("gone"), Some("b")), None);
        assert_eq!(pick(&cands, None, Some("a")), Some(0));
        assert_eq!(pick(&cands, None, Some("other")), Some(1));
        assert_eq!(pick(&[], None, None), None);
    }

    #[test]
    fn add_always_looks_new_window_never_else_the_setting() {
        assert!(looks_for_window(&args(&[]), true));
        assert!(!looks_for_window(&args(&[]), false));
        assert!(looks_for_window(&args(&["--add"]), false));
        assert!(!looks_for_window(&args(&["--new-window", "--add"]), true));
        assert_eq!(start_folder(&args(&[])), (PathBuf::from("/cwd"), false));
        assert_eq!(
            start_folder(&args(&["--add"])),
            (PathBuf::from("/cwd"), false)
        );
        assert_eq!(
            start_folder(&args(&["/r", "--add", "/x"])),
            (PathBuf::from("/x"), true)
        );
        assert_eq!(start_folder(&args(&["/r"])), (PathBuf::from("/r"), true));
    }
}
