//! Opening a local AI agent in a visible terminal. The decisions (the agent's
//! command line, the terminal launch, the profile choice) are
//! `gitpoulpi_link::agent_launch`, shared by every frontend; this module feeds
//! them the window's live settings (the terminal choice, the repository
//! facts, the late-error queue) and keeps the old paths.

use gitpoulpi_config::{AiConfig, AiProfile};
use gitpoulpi_link::agent_launch as shared;
pub(crate) use gitpoulpi_link::agent_launch::{
    agent_command_line, launcher_with_agent, local_agents, PaletteStep,
};
use gitpoulpi_link::terminal_launch::TerminalSettings;
use std::path::Path;

/// Runs `f` with the launch environment of this window.
fn with_env<R>(f: impl FnOnce(&shared::AgentEnv) -> R) -> R {
    let terminal: TerminalSettings = crate::tab_dir::terminal_settings();
    f(&shared::AgentEnv {
        terminal: &terminal,
        repo_info: &crate::tab_dir::launch_repo_info,
        report: crate::external_tools::report_late_error,
    })
}

/// Starts the agent of `profile` in `folder`; the status line's message.
pub(crate) fn start_in(profile: &AiProfile, folder: &Path) -> Result<String, String> {
    with_env(|env| shared::start_in(profile, folder, env))
}

fn ambient_ai() -> AiConfig {
    gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| s.config().ai.clone())
        .unwrap_or_default()
}

/// "Tab: Open AI Agent Here" with a profile id (a sequence's `profile`
/// option; empty = the default profile), read from the live settings.
pub(crate) fn open_here(id: &str, path: &Path) -> Result<String, String> {
    with_env(|env| shared::open_here_with(&ambient_ai(), id, path, env))
}

/// What the palette does: no agent says so, one runs, several ask.
pub(crate) fn palette_step(path: &Path) -> PaletteStep {
    with_env(|env| shared::palette_step(&ambient_ai(), path, env))
}
