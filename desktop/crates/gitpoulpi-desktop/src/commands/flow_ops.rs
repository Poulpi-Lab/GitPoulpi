//! The Flow commands: the `Flow` menu (`Shift+W`, `Ctrl+G Shift+W`), `Flow: Start Branch...`, the generated
//! `Flow: Start <Type>...` and `Flow: New <Type> Issue...` rows, Finish, Sync, Promote, Set Parent, Continue
//! or Abort, Pick Up and the grouping toggle. Every one is a [`FlowCmd`] of the shared vocabulary, run on the
//! tab on screen by `Workspace::run_flow_cmd`; `Flow: Workflow Settings...` is a Settings row
//! (`settings_ops`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::flow::FlowCmd;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

/// The ids of the generated families this module implements (the parity table counts them).
pub const FAMILIES_DONE: &[&str] = &["flow.start.*", "flow.new_issue.*"];

/// What a Flow command does: run the command (its dialog, menu or toggle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowOp(pub FlowCmd);

/// The op of a key action.
pub fn for_action(action: Action) -> Option<FlowOp> {
    match action {
        Action::GitFlowMenu => Some(FlowOp(FlowCmd::Menu)),
        _ => None,
    }
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<FlowOp> {
    match command {
        // The Settings page is a Settings row.
        PaletteCommand::Flow(FlowCmd::Settings) => None,
        PaletteCommand::Flow(cmd) => Some(FlowOp(cmd)),
        _ => None,
    }
}

/// Runs `op` on the tab on screen.
pub fn run(op: FlowOp, window: &mut Window, cx: &mut App) {
    super::exec::with_workspace(window, cx, move |ws, window, cx| {
        ws.run_flow_cmd(op.0, window, cx)
    });
}
