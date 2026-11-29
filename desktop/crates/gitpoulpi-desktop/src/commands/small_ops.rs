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
    /// The files a merge with the base branch would conflict on.
    ConflictsShow,
    /// The menu of the selected folder row of the working changes.
    OpenFolderMenu,
    /// A new file in the selected folder (the repository root without one).
    CreateFile,
}

/// The op of a palette command, if it is one of these.
pub fn for_palette(command: PaletteCommand) -> Option<SmallOp> {
    Some(match command {
        PaletteCommand::ToggleCommitFileSort => SmallOp::CommitFileSort,
        PaletteCommand::ConflictsShow => SmallOp::ConflictsShow,
        PaletteCommand::OpenFolderMenu => SmallOp::OpenFolderMenu,
        PaletteCommand::CreateFile => SmallOp::CreateFile,
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: SmallOp, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, window, cx| match op {
        SmallOp::CommitFileSort => {
            let said = ws.right.update(cx, |r, cx| r.toggle_sort(cx));
            ws.say(said, cx);
        }
        SmallOp::ConflictsShow => ws.show_predicted_conflicts(cx),
        SmallOp::OpenFolderMenu => match ws.right.read(cx).cursor_folder() {
            Some((path, section)) => ws.open_folder_menu(path, section, window, cx),
            None => ws.say(gitpoulpi_i18n::msg::input::SELECT_FOLDER_ROW.get(), cx),
        },
        SmallOp::CreateFile => {
            let folder = ws
                .right
                .read(cx)
                .cursor_folder()
                .map(|(path, _)| path)
                .unwrap_or_default();
            ws.start_create_file(folder, window, cx)
        }
    });
}
