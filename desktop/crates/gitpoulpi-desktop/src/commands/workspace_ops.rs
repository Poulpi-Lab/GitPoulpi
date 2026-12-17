//! The workspace commands: which registry ids the desktop implements as a [`WsOp`] and how one is run.
//! Following `tab_ops.rs`: the ids map to an op here, `ops.rs` carries one dispatch line per direction and
//! `exec.rs` one line to run it. `Alt+Shift+W` (`global.workspaces`) and `Workspace: Manage...` open the tab,
//! `Alt+W` the switcher; the Home list's `n`, `a`, `e`, `Shift+F`, `Shift+P`, `m` and `l` and every
//! `Workspace:` palette row share one command each ([`WorkspaceCommand`]), run by the window's shell.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand, WorkspaceCommand};
use gpui_kit::{App, Window};

use crate::app::tabs::shell_of;

/// What a workspace command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsOp {
    Command(WorkspaceCommand),
    /// Search the workspace's repositories (`Ctrl+Alt+F`).
    Search,
}

/// The op of a key action, if the desktop implements it as a workspace op.
pub fn for_action(action: Action) -> Option<WsOp> {
    use WorkspaceCommand as C;
    Some(WsOp::Command(match action {
        Action::GlobalWorkspaces => C::Manage,
        Action::GlobalWorkspaceSwitch => C::Switch,
        Action::HomeWsNew => C::New,
        Action::HomeWsEdit => C::Edit,
        Action::HomeWsFromTabs => C::FromTabs,
        Action::HomeWsFetch => C::FetchAll,
        Action::HomeWsPull => C::PullAll,
        Action::HomeWsCloneMissing => C::CloneMissing,
        Action::HomeWsLocate => C::Locate,
        Action::GlobalWorkspaceSearch => return Some(WsOp::Search),
        // A palette command bound to a key of its own.
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    }))
}

/// The op of a palette command, if the desktop implements it as a workspace op.
pub fn for_palette(command: PaletteCommand) -> Option<WsOp> {
    match command {
        PaletteCommand::Workspace(c) => Some(WsOp::Command(c)),
        PaletteCommand::WorkspaceSearch => Some(WsOp::Search),
        _ => None,
    }
}

/// Runs a workspace op on the window's shell.
pub fn run(op: WsOp, window: &mut Window, cx: &mut App) {
    let Some(shell) = shell_of(cx) else {
        return;
    };
    shell.update(cx, |s, cx| match op {
        WsOp::Command(c) => s.run_ws_command(c, window, cx),
        WsOp::Search => s.open_workspace_search(window, cx),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_keys_and_the_palette_rows_share_one_command() {
        use WorkspaceCommand as C;
        assert_eq!(for_action(Action::HomeWsNew), Some(WsOp::Command(C::New)));
        assert_eq!(
            for_palette(PaletteCommand::Workspace(C::New)),
            Some(WsOp::Command(C::New))
        );
        assert_eq!(
            for_action(Action::GlobalWorkspaces),
            Some(WsOp::Command(C::Manage))
        );
        assert_eq!(
            for_action(Action::GlobalWorkspaceSwitch),
            Some(WsOp::Command(C::Switch))
        );
        assert_eq!(for_action(Action::GlobalQuit), None);
    }
}
