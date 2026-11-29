//! "Terminal here" and "Open AI Agent Here" on the active tab's folder: the palette rows
//! `Tab: Terminal Here` and `Tab: Open AI Agent Here`. The launching is `crate::launch` (the shared
//! terminal and agent code, honouring the user's `ui.terminal_launch` template).

use gitpoulpi_app::palette::vocab::tab_dir::TabDirButton;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use super::status;

/// What a launch command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchOp {
    /// The user's terminal in the folder.
    Terminal,
    /// The local AI agent in a terminal in the folder (a chooser when there are several).
    AgentHere,
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<LaunchOp> {
    Some(match command {
        PaletteCommand::TabDir(TabDirButton::Terminal) => LaunchOp::Terminal,
        PaletteCommand::TabOpenAgentHere if cfg!(feature = "ai") => LaunchOp::AgentHere,
        _ => return None,
    })
}

/// Runs `op` on the active tab's folder.
pub fn run(op: LaunchOp, window: &mut Window, cx: &mut App) {
    let Some(folder) = crate::settings::active_root(cx) else {
        return status::set(cx, msg::desktop::OPEN_A_REPOSITORY_FIRST.get());
    };
    match op {
        LaunchOp::Terminal => match crate::launch::terminal_here_now(&folder, cx) {
            Ok(said) => status::set(cx, said),
            Err(why) => status::set_error(cx, why),
        },
        LaunchOp::AgentHere => agent_here(&folder, window, cx),
    }
}

#[cfg(feature = "ai")]
fn agent_here(folder: &std::path::Path, window: &mut Window, cx: &mut App) {
    use crate::dialogs::{self, Choice, Spec};
    use gitpoulpi_link::agent_launch as shared;

    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    let terminal = crate::launch::terminal_settings(&config);
    let env = shared::AgentEnv {
        terminal: &terminal,
        repo_info: &crate::launch::repo_info,
        report: crate::launch::report_late,
    };
    match shared::palette_step(&config.ai, folder, &env) {
        shared::PaletteStep::Done(Ok(said)) => {
            if !said.is_empty() {
                status::set(cx, said)
            }
        }
        shared::PaletteStep::Done(Err(why)) => status::set_error(cx, why),
        shared::PaletteStep::Choose(agents) => {
            let folder = folder.to_path_buf();
            let ids: Vec<String> = agents.iter().map(|(id, _)| id.clone()).collect();
            dialogs::open(
                window,
                cx,
                Spec {
                    title: gitpoulpi_i18n::msg::ai_page::OPEN_AGENT.get().to_string(),
                    lines: Vec::new(),
                    choices: agents.iter().map(|(_, name)| Choice::new(name)).collect(),
                    hint: String::new(),
                    highlight_first: true,
                    yes_no_keys: false,
                },
                move |ix, cx| {
                    let Some(id) = ids.get(ix) else { return };
                    let config = crate::prefs::PrefsStore::get(cx).common().clone();
                    match crate::launch::agent_here(&config, id, &folder) {
                        Ok(said) => status::set(cx, said),
                        Err(why) => status::set_error(cx, why),
                    }
                },
                || {},
            );
        }
    }
}

#[cfg(not(feature = "ai"))]
fn agent_here(_: &std::path::Path, _: &mut Window, _: &mut App) {}
