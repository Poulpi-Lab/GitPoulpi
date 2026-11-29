//! "Open the agent..." of the AI page: starts the profile's local agent once, in a visible terminal, in
//! the working folder GitPoulpi will run it in, so the user answers its first-run questions (folder trust,
//! login, theme...) by hand. GitPoulpi never answers them and nothing is sent to the agent.
//!
//! The terminal is the platform's own: the agent's command line is appended to its launcher where the
//! syntax is known (`wt`, `cmd`, `xdg-terminal-exec`, `$TERMINAL -e`); otherwise (macOS Terminal) the
//! terminal opens in the folder and the status line says which command to run. The user's own terminal
//! template (`ui.terminal_launch`) is not read here yet.

use std::path::{Path, PathBuf};

use gitpoulpi_config::{AiProfile, AiProviderKind};
use gitpoulpi_i18n::msg::ai_page as msg;

/// What `program args` (a terminal launcher) must be given to run `agent` in the terminal it opens;
/// `None` when its syntax is not known.
pub fn launcher_with_agent(
    program: &str,
    args: &[String],
    agent: &[String],
) -> Option<(String, Vec<String>)> {
    let stem = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(program)
        .trim_end_matches(".exe")
        .to_ascii_lowercase();
    let mut out = args.to_vec();
    match stem.as_str() {
        "wt" | "xdg-terminal-exec" => {}
        // Bare `cmd` in a new console: `/K` keeps the shell open on the agent.
        "cmd" => out.push("/K".into()),
        "open" => return None,
        _ => out.push("-e".into()),
    }
    out.extend(agent.iter().cloned());
    Some((program.to_string(), out))
}

/// The command line that starts the agent of `profile` interactively: its command, the terminal
/// arguments, and (Unix, non-secret values only) its environment through `env`.
pub fn agent_command_line(profile: &AiProfile) -> Vec<String> {
    use gitpoulpi_ai::presets;
    let mut line = Vec::new();
    if cfg!(unix) {
        let vars: Vec<String> = profile
            .env
            .iter()
            .filter(|(k, v)| !k.trim().is_empty() && !presets::env_value_is_secret(k, v))
            .map(|(k, v)| {
                format!(
                    "{}={}",
                    k.trim(),
                    gitpoulpi_ai::expand_env_refs(v, |n| std::env::var(n).ok())
                )
            })
            .collect();
        if !vars.is_empty() {
            line.push("env".to_string());
            line.extend(vars);
        }
    }
    line.push(profile.command.trim().to_string());
    let args = if profile.terminal_args.is_empty() {
        presets::harness_of(profile)
            .map(|h| h.default_args_for(gitpoulpi_config::AgentRunMode::Terminal))
            .unwrap_or_default()
    } else {
        profile.terminal_args.clone()
    };
    line.extend(args);
    line
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            dir.join(program).is_file()
                || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
        })
    })
}

/// The platform's terminal launcher for `folder`.
fn terminal_command(folder: &Path, term: Option<String>) -> (String, Vec<String>) {
    let dir = folder.display().to_string();
    if cfg!(windows) {
        if on_path("wt") {
            ("wt".into(), vec!["-d".into(), dir])
        } else {
            ("cmd".into(), Vec::new())
        }
    } else if cfg!(target_os = "macos") {
        ("open".into(), vec!["-a".into(), "Terminal".into(), dir])
    } else {
        match term.filter(|t| !t.trim().is_empty()) {
            Some(term) => (term, Vec::new()),
            None if on_path("xdg-terminal-exec") => ("xdg-terminal-exec".into(), Vec::new()),
            None => ("x-terminal-emulator".into(), Vec::new()),
        }
    }
}

/// The launch of `profile`'s agent in `folder`: the argv, whether the agent is part of it, and the agent
/// command line as shown to the user.
pub fn plan(
    profile: &AiProfile,
    folder: &Path,
    term: Option<String>,
) -> (Vec<String>, bool, String) {
    let agent = agent_command_line(profile);
    let (program, args) = terminal_command(folder, term);
    let (argv, ran) = match launcher_with_agent(&program, &args, &agent) {
        Some((p, a)) => (std::iter::once(p).chain(a).collect(), true),
        None => (std::iter::once(program).chain(args).collect(), false),
    };
    let shown = agent
        .iter()
        .skip_while(|a| *a == "env" || a.contains('='))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    (argv, ran, shown)
}

/// Opens the agent of `profile`; the message for the status line.
pub fn open_agent(profile: &AiProfile, repo_root: &Path) -> Result<String, String> {
    if profile.kind != AiProviderKind::LocalAgent || profile.command.trim().is_empty() {
        return Err(msg::OPEN_AGENT_NO_AGENT.get().to_string());
    }
    let mut terminal_profile = profile.clone();
    terminal_profile.run_mode = gitpoulpi_config::AgentRunMode::Terminal;
    let folder: PathBuf =
        gitpoulpi_ai::agent_terminal::workdir_for(&terminal_profile, Some(repo_root))
            .unwrap_or_else(gitpoulpi_ai::agent_terminal::dedicated_dir);
    std::fs::create_dir_all(&folder).map_err(|e| msg::open_agent_failed(e.to_string()))?;
    let (argv, ran, shown) = plan(profile, &folder, std::env::var("TERMINAL").ok());
    crate::commands::file_ops::spawn(&argv, Some(&folder))
        .map_err(|e| msg::open_agent_failed(e))?;
    Ok(if ran {
        msg::opened_agent(folder.display().to_string())
    } else {
        msg::opened_terminal_for_agent(folder.display().to_string(), &shown)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent() -> Vec<String> {
        vec!["claude".into(), "--effort".into(), "low".into()]
    }

    #[test]
    fn the_agent_is_appended_where_the_terminals_syntax_is_known() {
        let (_, a) = launcher_with_agent("wt", &["-d".into(), "/x".into()], &agent()).unwrap();
        assert_eq!(a, ["-d", "/x", "claude", "--effort", "low"]);
        let (_, a) = launcher_with_agent("/usr/bin/alacritty", &[], &agent()).unwrap();
        assert_eq!(a, ["-e", "claude", "--effort", "low"]);
        assert!(launcher_with_agent("open", &[], &agent()).is_none());
    }
}
