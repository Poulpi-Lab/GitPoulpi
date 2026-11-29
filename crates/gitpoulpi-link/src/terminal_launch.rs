//! Opening a terminal in a folder, shared by every frontend: which program and
//! arguments the platform's own terminal takes, the user's
//! `ui.terminal_launch` template (preset or custom, `ui.launch` as the legacy
//! fallback) expanded for a folder, and the launch itself.
//!
//! A frontend keeps the live [`TerminalSettings`] (its config's four strings)
//! and hands them in; nothing here reads a process-wide state.

use crate::open_in::{start, Launch, RepoInfo};
use gitpoulpi_config::launch::{self, LaunchVars};
use gitpoulpi_config::UiConfig;
use gitpoulpi_i18n::msg;
use std::path::Path;

/// The four settings that choose the terminal ("Terminal here").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalSettings {
    /// `ui.terminal_launch`: `auto`, a preset id or `custom`.
    pub launch: String,
    /// `ui.terminal_launch_command`: the template of `custom`.
    pub command: String,
    /// `ui.launch`: the legacy launcher choice.
    pub ui_launch: String,
    /// `ui.launch_command`: the legacy template.
    pub ui_launch_command: String,
}

impl TerminalSettings {
    pub const fn new() -> Self {
        Self {
            launch: String::new(),
            command: String::new(),
            ui_launch: String::new(),
            ui_launch_command: String::new(),
        }
    }

    pub fn from_ui(ui: &UiConfig) -> Self {
        Self {
            launch: ui.terminal_launch.clone(),
            command: ui.terminal_launch_command.clone(),
            ui_launch: ui.launch.clone(),
            ui_launch_command: ui.launch_command.clone(),
        }
    }

    /// The template "Open terminal here" runs, or `None` for the platform's
    /// own terminal.
    pub fn template(&self) -> Result<Option<String>, String> {
        launch::resolve_terminal_template(
            &self.launch,
            &self.command,
            &self.ui_launch,
            &self.ui_launch_command,
        )
    }

    /// The argv of "Open terminal here" for `path`, `None` when the platform's
    /// own terminal applies. Split out so it is testable without spawning.
    pub fn argv(&self, path: &Path) -> Result<Option<Vec<String>>, String> {
        let Some(template) = self.template()? else {
            return Ok(None);
        };
        let repo = path.to_string_lossy().to_string();
        launch::expand(
            &template,
            &LaunchVars {
                repo: &repo,
                session: "",
                gitpoulpi: "",
            },
        )
        .map(Some)
    }

    /// The program and arguments that open a terminal in `path`: the user's
    /// template when there is one, else the platform's own
    /// ([`terminal_command`]).
    pub fn command_for(&self, path: &Path) -> Result<(String, Vec<String>), String> {
        Ok(match self.argv(path)? {
            Some(argv) => (argv[0].clone(), argv[1..].to_vec()),
            None => terminal_command(path, on_path, std::env::var("TERMINAL").ok()),
        })
    }
}

/// The program and arguments that open a terminal in `path`, best
/// effort per platform:
///
/// - **Windows**: Windows Terminal (`wt -d <path>`) when `wt` is on
///   `PATH`, else a new console window running `cmd`, started with `path`
///   as its working directory (no arguments, see
///   `open_in::wants_new_console`).
/// - **macOS**: `open -a Terminal <path>`.
/// - **Linux and the rest**: `$TERMINAL` when set, else
///   `xdg-terminal-exec` when installed, else `x-terminal-emulator`
///   (Debian's alternative), started with `path` as its working directory --
///   which every terminal emulator inherits.
///
/// This is the `auto` of `ui.terminal_launch` when `ui.launch` is off; a
/// preset or custom template ([`TerminalSettings::argv`]) goes before it.
pub fn terminal_command(
    path: &Path,
    on_path: impl Fn(&str) -> bool,
    env_terminal: Option<String>,
) -> (String, Vec<String>) {
    let dir = path.display().to_string();
    if cfg!(windows) {
        if on_path("wt") {
            ("wt".into(), vec!["-d".into(), dir])
        } else {
            // No arguments: the launcher starts it in `path` with its own
            // console window, so the folder name never reaches a cmd line.
            ("cmd".into(), Vec::new())
        }
    } else if cfg!(target_os = "macos") {
        ("open".into(), vec!["-a".into(), "Terminal".into(), dir])
    } else {
        match env_terminal.filter(|t| !t.trim().is_empty()) {
            Some(term) => (term, Vec::new()),
            None if on_path("xdg-terminal-exec") => ("xdg-terminal-exec".into(), Vec::new()),
            None => ("x-terminal-emulator".into(), Vec::new()),
        }
    }
}

/// Whether `program` can be found on `PATH` (with Windows' executable
/// extensions). A filesystem walk, no process spawned.
pub fn on_path(program: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    let exts = crate::path_lookup::path_exts();
    std::env::split_paths(&paths).any(|dir| {
        exts.iter()
            .any(|ext| dir.join(format!("{program}{ext}")).is_file())
    })
}

/// Opens a terminal or pane in `path`, running the user's shell. Never waits
/// for the terminal itself: a launcher that fails at once (tmux with no
/// server) is reported later through `report`. `info` holds the facts the
/// template's `${repo}` and `${branch}` stand for.
pub fn open_terminal(
    settings: &TerminalSettings,
    path: &Path,
    info: &RepoInfo,
    report: fn(String),
) -> Result<String, String> {
    if !path.exists() {
        return Err(msg::tab_dir::gone_from_disk(path.display()));
    }
    let (program, args) = settings.command_for(path)?;
    let label = msg::tab_dir::TERMINAL.get().trim().to_string();
    let launch = Launch {
        label: &label,
        program: &program,
        args: &args,
        raw_args: None,
        cwd: path,
        info,
    };
    start(&launch, report)?;
    Ok(msg::tab_dir::opened_terminal(path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_platform_terminal_is_chosen_per_os() {
        let dir = Path::new("/work/repo");
        let (program, args) = terminal_command(dir, |p| p == "wt", Some("kitty".into()));
        if cfg!(windows) {
            assert_eq!(
                (program.as_str(), args),
                ("wt", vec!["-d".into(), "/work/repo".into()])
            );
        } else if cfg!(target_os = "macos") {
            assert_eq!(program, "open");
        } else {
            assert_eq!(program, "kitty", "$TERMINAL wins");
            let (program, _) = terminal_command(dir, |p| p == "xdg-terminal-exec", None);
            assert_eq!(program, "xdg-terminal-exec");
            let (program, _) = terminal_command(dir, |_| false, Some("  ".into()));
            assert_eq!(program, "x-terminal-emulator");
        }
    }

    #[test]
    fn no_template_means_the_platform_terminal() {
        let none = TerminalSettings::new();
        assert_eq!(none.argv(Path::new("/x")).unwrap(), None);
    }
}
