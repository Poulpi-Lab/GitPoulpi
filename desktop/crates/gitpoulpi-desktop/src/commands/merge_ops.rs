//! The merge conflict view's commands: opening it (the palette, the diff's `Shift+E`, the operation
//! banner's Resolve, a conflicted row), every `MergeCmd` of the shared registry (a key of the `merge`,
//! `merge_sides` and `merge_card` contexts, a palette entry, a button of the view), and resolving a
//! conflicted file with one side whole. The view itself is `panels::merge`; the window's side
//! (`Workspace::run_merge_op`) is `app/workspace/views.rs`.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::merge_view::{MergeCmd, MergePane};
use gitpoulpi_app::palette::vocab::status_pane::FileContextAction;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_core::domain::ConflictSide;
use gpui_kit::{App, Window};

use super::exec::with_workspace;

/// What a merge command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeOp {
    /// Open the view on the selected conflicted file (else the open diff's, else the first).
    Open,
    /// A command of the open view.
    Cmd(MergeCmd),
    /// Space in A / B: pick or drop the line under the keyboard.
    ToggleLine,
    /// Enter in A / B: pick or drop the whole chunk of the side under the keyboard.
    ToggleChunk,
    /// Resolve the selected conflicted file with one side as it is (no editor).
    ResolveWith(ConflictSide),
}

/// The command a key action of the merge contexts stands for.
fn cmd_of(action: Action) -> Option<MergeCmd> {
    Some(match action {
        Action::MergeNextConflict | Action::MergeSideNextConflict => MergeCmd::NextConflict,
        Action::MergePrevConflict | Action::MergeSidePrevConflict => MergeCmd::PrevConflict,
        Action::MergeNextFile => MergeCmd::NextFile,
        Action::MergePrevFile => MergeCmd::PrevFile,
        Action::MergeNextPane => MergeCmd::FocusNext,
        Action::MergePrevPane => MergeCmd::FocusPrev,
        Action::MergeToggleBase | Action::MergeSideToggleBase => MergeCmd::ToggleBase,
        Action::MergeTogglePanes => MergeCmd::TogglePanes,
        Action::MergeScrollLeft => MergeCmd::ScrollLeft,
        Action::MergeScrollRight => MergeCmd::ScrollRight,
        Action::MergeToggleFullFile | Action::MergeSideToggleFullFile => MergeCmd::ToggleFullFile,
        Action::MergeUndo => MergeCmd::Undo,
        Action::MergeRedo => MergeCmd::Redo,
        Action::MergeSave => MergeCmd::Save,
        Action::MergeSaveResolve => MergeCmd::SaveResolve,
        Action::MergeTakeA => MergeCmd::TakeA,
        Action::MergeTakeB => MergeCmd::TakeB,
        Action::MergeTakeBoth => MergeCmd::TakeBoth,
        Action::MergeTakeBothReversed => MergeCmd::TakeBothReversed,
        Action::MergeClear => MergeCmd::Clear,
        Action::MergeSwapOrder => MergeCmd::SwapOrder,
        Action::MergeTakeAllA => MergeCmd::TakeAllA,
        Action::MergeTakeAllB => MergeCmd::TakeAllB,
        Action::MergeCycleHeight => MergeCmd::CycleHeight,
        Action::MergeWidenCurrent => MergeCmd::WidenCurrent,
        Action::MergeWidenIncoming => MergeCmd::WidenIncoming,
        Action::MergeResetPanes => MergeCmd::ResetPaneSizes,
        Action::MergeUnpick | Action::MergeSideUnpick => MergeCmd::Unpick,
        Action::MergeResetAll | Action::MergeSideResetAll => MergeCmd::Reset,
        Action::MergeFocusA => MergeCmd::FocusPane(MergePane::A),
        Action::MergeFocusB => MergeCmd::FocusPane(MergePane::B),
        Action::MergeFocusOutput => MergeCmd::FocusPane(MergePane::Output),
        Action::MergeFocusBase => MergeCmd::FocusPane(MergePane::Base),
        Action::MergeCardA => MergeCmd::UseFileA,
        Action::MergeCardB => MergeCmd::UseFileB,
        Action::MergeCardBase => MergeCmd::UseFileBase,
        Action::MergeCardKeep => MergeCmd::Keep,
        Action::MergeCardDelete => MergeCmd::Delete,
        Action::MergeCardExternal => MergeCmd::ExternalTool,
        _ => return None,
    })
}

/// The op of a key action of the merge contexts (and the diff's `Shift+E`), if the desktop runs it. The
/// AI suggestion is not implemented: its row stays "to do".
pub fn for_action(action: Action) -> Option<MergeOp> {
    match action {
        Action::DiffMergeEditor => Some(MergeOp::Open),
        Action::MergeToggleLine => Some(MergeOp::ToggleLine),
        Action::MergeToggleChunk => Some(MergeOp::ToggleChunk),
        Action::MergeAiSuggest => None,
        other => cmd_of(other).map(MergeOp::Cmd),
    }
}

/// The op of a palette command about conflicts, if the desktop runs it.
pub fn for_palette(command: PaletteCommand) -> Option<MergeOp> {
    match command {
        PaletteCommand::OpenMergeEditor
        | PaletteCommand::FileMenu(FileContextAction::OpenMergeEditor) => Some(MergeOp::Open),
        PaletteCommand::Merge(MergeCmd::AiSuggest) => None,
        PaletteCommand::Merge(cmd) => Some(MergeOp::Cmd(cmd)),
        PaletteCommand::ResolveConflictWith(side)
        | PaletteCommand::FileMenu(FileContextAction::ResolveUsing(side)) => {
            Some(MergeOp::ResolveWith(side))
        }
        _ => None,
    }
}

/// Runs a merge op on the main window.
pub fn run(op: MergeOp, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, window, cx| match op {
        MergeOp::Open => ws.open_view(crate::app::View::Merge(None), window, cx),
        MergeOp::Cmd(cmd) => ws.run_merge_cmd(cmd, window, cx),
        MergeOp::ToggleLine => match ws.merge_view().cloned() {
            Some(m) => m.update(cx, |m, cx| m.toggle_cursor_line(cx)),
            None => ws.run_merge_cmd(MergeCmd::NextConflict, window, cx),
        },
        MergeOp::ToggleChunk => match ws.merge_view().cloned() {
            Some(m) => m.update(cx, |m, cx| m.toggle_cursor_chunk(cx)),
            None => ws.run_merge_cmd(MergeCmd::NextConflict, window, cx),
        },
        MergeOp::ResolveWith(side) => match ws.selected_conflict(cx) {
            Some(path) => ws.resolve_with(path, side, cx),
            None => ws.say(
                gitpoulpi_i18n::msg::palette::WHY_SELECT_A_CONFLICTED_FILE_IN_THE_STATUS_PANE_FIRST
                    .get(),
                cx,
            ),
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_merge_command_but_the_ai_one_has_an_op() {
        use gitpoulpi_app::keymap::STATIC_ACTIONS;
        for d in STATIC_ACTIONS.iter() {
            let id = d.static_id;
            if id.starts_with("merge") && d.action != Action::MergeAiSuggest {
                assert!(for_action(d.action).is_some(), "{id}");
            }
        }
        assert_eq!(for_action(Action::MergeAiSuggest), None);
        assert_eq!(
            for_palette(PaletteCommand::Merge(MergeCmd::Keep)),
            Some(MergeOp::Cmd(MergeCmd::Keep))
        );
    }
}
