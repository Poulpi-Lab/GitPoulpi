//! The commit column's commands: its key actions (`commit_column.*`, `global.commit_column`) and every
//! `PaletteCommand::CommitColumn`. The ids map to a [`ColumnCmd`] of the shared vocabulary; the work is
//! `Workspace::run_column` (`app/workspace/commit_column.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::commit_column::{ColumnCmd, Side};
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

use super::exec::with_workspace;

/// The command of a key action of the column (or the global key that shows or hides it).
pub fn for_action(action: Action) -> Option<ColumnCmd> {
    Some(match action {
        Action::GlobalCommitColumn => ColumnCmd::Toggle,
        Action::CommitColumnScrollLeft => ColumnCmd::ScrollLeft,
        Action::CommitColumnScrollRight => ColumnCmd::ScrollRight,
        Action::CommitColumnNextPart => ColumnCmd::NextPart,
        Action::CommitColumnMoveLeft => ColumnCmd::MovePart(Side::Left),
        Action::CommitColumnMoveRight => ColumnCmd::MovePart(Side::Right),
        Action::CommitColumnWiderPart => ColumnCmd::PartWider,
        Action::CommitColumnNarrowerPart => ColumnCmd::PartNarrower,
        Action::CommitColumnResetWidths => ColumnCmd::ResetWidths,
        Action::CommitColumnFit => ColumnCmd::Fit,
        Action::CommitColumnFitAll => ColumnCmd::FitAll,
        _ => return None,
    })
}

/// The command of a palette row.
pub fn for_palette(command: PaletteCommand) -> Option<ColumnCmd> {
    match command {
        PaletteCommand::CommitColumn(cmd) => Some(cmd),
        _ => None,
    }
}

pub fn run(cmd: ColumnCmd, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, window, cx| {
        ws.run_column(cmd, window, cx)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_and_its_palette_twin_agree() {
        assert_eq!(
            for_action(Action::GlobalCommitColumn),
            for_palette(PaletteCommand::CommitColumn(ColumnCmd::Toggle))
        );
        assert_eq!(
            for_action(Action::CommitColumnFitAll),
            for_palette(PaletteCommand::CommitColumn(ColumnCmd::FitAll))
        );
    }
}
