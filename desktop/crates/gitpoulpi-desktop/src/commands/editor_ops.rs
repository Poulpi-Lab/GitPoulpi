//! The built-in editor's commands (save, undo, redo, find, paste, the status menus, follow selection), the
//! ways to open it (the file menu's Edit file, the diff's `e`, the palette) and the diff's copy commands
//! (`y` / `Ctrl+C`, Copy Selected Text, Copy Line, Copy Hunk). The editor is `panels::editor`; the window's
//! side is `app/workspace/views.rs`.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_app::palette::vocab::status_pane::FileContextAction;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use super::exec::with_workspace;
use crate::panels::diff::CopyWhat;

/// What the unsaved-changes question's keys answer; the number is the question's own order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptAnswer {
    Save,
    Discard,
    Cancel,
}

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
    /// Shift+F3: the previous match (the key of `FindNext` with Shift held, as in the terminal UI).
    FindPrev,
    Paste,
    GoToLine,
    Menu(StatusMenu),
    /// `editor.follow_selection`.
    ToggleFollow,
    /// `editor.toggle_minimap`: flips `ui.minimap`, shared with the diff.
    ToggleMinimap,
    /// The unsaved-changes question's answers (`s`, `d`, `c`): Save and close, Discard, Keep editing.
    Prompt(PromptAnswer),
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
        Action::EditorToggleMinimap => EditorOp::ToggleMinimap,
        Action::EditorPromptSave => EditorOp::Prompt(PromptAnswer::Save),
        Action::EditorPromptDiscard => EditorOp::Prompt(PromptAnswer::Discard),
        Action::EditorPromptCancel => EditorOp::Prompt(PromptAnswer::Cancel),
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
    match op {
        EditorOp::ToggleMinimap => return toggle_minimap(cx),
        EditorOp::Prompt(answer) => return answer_prompt(answer, window, cx),
        _ => {}
    }
    with_workspace(window, cx, move |ws, window, cx| {
        ws.run_editor_op(op, window, cx)
    });
}

/// Flips `ui.minimap`: the editor and the diff both draw it from that one setting.
fn toggle_minimap(cx: &mut App) {
    let next = !crate::prefs::PrefsStore::get(cx).ui().minimap;
    let text =
        match crate::prefs::PrefsStore::set_setting(cx, "desktop.ui.minimap", &next.to_string()) {
            // The terminal UI's words (`diff_actions::toggle_minimap`).
            Ok(()) if next => gitpoulpi_i18n::msg::diff_actions::MINIMAP_ON
                .get()
                .to_string(),
            Ok(()) => gitpoulpi_i18n::msg::diff_actions::MINIMAP_OFF
                .get()
                .to_string(),
            Err(why) => format!("ui.minimap: {why}"),
        };
    super::status::set(cx, text);
}

/// Answers the editor's unsaved-changes question by its letter, when that question is open.
fn answer_prompt(answer: PromptAnswer, window: &mut Window, cx: &mut App) {
    let open = crate::dialogs::current(cx).is_some_and(|q| {
        q.read(cx).spec().title == gitpoulpi_i18n::msg::editor::PROMPT_TITLE.get()
    });
    let ix = match answer {
        PromptAnswer::Save => 0,
        PromptAnswer::Discard => 1,
        PromptAnswer::Cancel => 2,
    };
    if !(open && crate::dialogs::answer_open(ix, window, cx)) {
        super::status::set(cx, msg::desktop::NO_EDITOR_PROMPT.get());
    }
}
