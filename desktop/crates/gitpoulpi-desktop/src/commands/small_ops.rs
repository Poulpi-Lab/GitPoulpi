//! The small palette commands that need no module of their own: the commit file sort, and the rest of
//! the rows that open a dialog or flip one thing. The ids map to a [`SmallOp`] here; each one runs on
//! the window's workspace.

use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

use super::exec::with_workspace;

/// What a small command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmallOp {
    /// A-Z or Z-A in the commit's changed files.
    CommitFileSort,
}

/// The op of a palette command, if it is one of these.
pub fn for_palette(command: PaletteCommand) -> Option<SmallOp> {
    Some(match command {
        PaletteCommand::ToggleCommitFileSort => SmallOp::CommitFileSort,
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: SmallOp, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, _window, cx| match op {
        SmallOp::CommitFileSort => {
            let said = ws.right.update(cx, |r, cx| r.toggle_sort(cx));
            ws.say(said, cx);
        }
    });
}
