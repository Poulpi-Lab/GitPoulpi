//! The commands about an AI agent's view changes: `Ctrl+N Enter` shows the view the chip offers,
//! `Ctrl+N Backspace` drops it (or, with none offered, goes back to where an agent moved the view from), and
//! the palette's three rows. The work is the shell's (`app/tabs/agent.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

/// What an agent-view command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentOp {
    /// Show the offered view.
    Show,
    /// Drop the offered view.
    Dismiss,
    /// Drop the offered view, else go back.
    Back,
}

/// The op of a key action.
pub fn for_action(action: Action) -> Option<AgentOp> {
    Some(match action {
        Action::NavAgentShow => AgentOp::Show,
        Action::NavAgentBack => AgentOp::Back,
        _ => return None,
    })
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<AgentOp> {
    Some(match command {
        PaletteCommand::AgentShowPending => AgentOp::Show,
        PaletteCommand::AgentDismissPending => AgentOp::Dismiss,
        PaletteCommand::AgentBack => AgentOp::Back,
        _ => return None,
    })
}

/// Runs `op` on the window's shell.
pub fn run(op: AgentOp, window: &mut Window, cx: &mut App) {
    let Some(shell) = crate::app::tabs::shell_of(cx) else {
        return;
    };
    shell.update(cx, |shell, cx| match op {
        AgentOp::Show => shell.agent_show(window, cx),
        AgentOp::Dismiss => shell.agent_dismiss(cx),
        AgentOp::Back => shell.agent_back(window, cx),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_and_its_palette_twin_agree() {
        assert_eq!(
            for_action(Action::NavAgentBack),
            for_palette(PaletteCommand::AgentBack)
        );
        assert_eq!(
            for_action(Action::NavAgentShow),
            for_palette(PaletteCommand::AgentShowPending)
        );
        assert_eq!(
            for_palette(PaletteCommand::AgentDismissPending),
            Some(AgentOp::Dismiss)
        );
    }
}
