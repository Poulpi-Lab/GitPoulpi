//! The built-in editor's commands (save, undo, redo, find, paste, the status menus, follow selection), the
//! ways to open it (the file menu's Edit file, the diff's `e`, the palette) and the diff's copy commands
//! (`y` / `Ctrl+C`, Copy Selected Text, Copy Line, Copy Hunk). The editor is `panels::editor`; the window's
//! side is `app/workspace/views.rs`.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_app::palette::vocab::status_pane::FileContextAction;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

use super::exec::with_workspace;
use crate::panels::diff::CopyWhat;

/// What an editor command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorOp {
    /// Open the built-in editor on the selected working-tree file (else the open diff's).
    Open,
    Save,
    Undo,
    Redo,
    Find,
    /// F3: the next match (Shift: the previous).
    FindNext,
    Paste,
    GoToLine,
    Menu(StatusMenu),
    /// `editor.follow_selection`.
    ToggleFollow,
    /// Copy from the diff: `None` is `y` / `Ctrl+C` (the selection, else the line).
    Copy(Option<CopyWhat>),
}

pub fn for_action(action: Action) -> Option<EditorOp> {
    Some(match action {
        Action::EditorSave => EditorOp::Save,
        Action::EditorUndo => EditorOp::Undo,
        Action::EditorRedo => EditorOp::Redo,
        Action::EditorFind => EditorOp::Find,
        Action::EditorFindNext => EditorOp::FindNext,
        Action::EditorPaste => EditorOp::Paste,
        Action::DiffEdit => EditorOp::Open,
        Action::DiffCopy => EditorOp::Copy(None),
        _ => return None,
    })
}

pub fn for_palette(command: PaletteCommand) -> Option<EditorOp> {
    Some(match command {
        PaletteCommand::EditInWorkingDirectory
        | PaletteCommand::FileMenu(FileContextAction::EditFile) => EditorOp::Open,
        PaletteCommand::EditorMenu(menu) => EditorOp::Menu(menu),
        PaletteCommand::EditorToggleFollowSelection => EditorOp::ToggleFollow,
        PaletteCommand::CopySelectedText => EditorOp::Copy(Some(CopyWhat::Selection)),
        PaletteCommand::CopyLine => EditorOp::Copy(Some(CopyWhat::Line)),
        PaletteCommand::CopyHunk => EditorOp::Copy(Some(CopyWhat::Hunk)),
        _ => return None,
    })
}

pub fn run(op: EditorOp, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, window, cx| {
        ws.run_editor_op(op, window, cx)
    });
}
