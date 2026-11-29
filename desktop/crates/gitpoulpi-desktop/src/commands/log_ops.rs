//! The Log's own commands that are not about a commit: its columns (pick, move, size, fit, scroll, the
//! layout, show or hide), the author filter and the Mermaid copy. The ids map to a [`LogOp`] here; the work
//! is the Log's (`panels/log/cols_ops.rs`, `authors.rs`, `mermaid.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::log_table::{LogColumn, LogColumnCmd};
use gitpoulpi_app::palette::vocab::tree_fold::TreeFold;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

use super::exec::with_workspace;

/// What a Log command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogOp {
    /// A key of the Log's column mode, or its palette twin.
    Column(LogColumnCmd),
    /// Show or hide one column.
    ToggleColumn(LogColumn),
    /// Open the list of authors.
    FilterAuthor,
    ClearAuthor,
    /// The selected commits as a Mermaid gitGraph.
    CopyMermaid,
    /// Fold the commit's changed-file folders, or take the keyboard to their filter.
    Files(FilesOp),
}

/// A command of the commit's changed files list (`log_files`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesOp {
    Fold(TreeFold),
    ToggleFoldAll,
    Filter,
}

/// The op of a key action, if the desktop implements it as a Log op.
pub fn for_action(action: Action) -> Option<LogOp> {
    use LogColumnCmd as L;
    Some(match action {
        Action::LogPickColumn => LogOp::Column(L::Pick),
        Action::LogColumnsNext => LogOp::Column(L::NextColumn),
        Action::LogColumnsPrev => LogOp::Column(L::PrevColumn),
        Action::LogColumnsMoveLeft => LogOp::Column(L::Move(
            gitpoulpi_app::palette::vocab::commit_column::Side::Left,
        )),
        Action::LogColumnsMoveRight => LogOp::Column(L::Move(
            gitpoulpi_app::palette::vocab::commit_column::Side::Right,
        )),
        Action::LogColumnsWider => LogOp::Column(L::Wider),
        Action::LogColumnsNarrower => LogOp::Column(L::Narrower),
        Action::LogColumnsFit => LogOp::Column(L::FitToContent),
        Action::LogColumnsLayout => LogOp::Column(L::ToggleLayout),
        Action::LogScrollLeft => LogOp::Column(L::ScrollLeft),
        Action::LogScrollRight => LogOp::Column(L::ScrollRight),
        Action::LogFilterAuthor => LogOp::FilterAuthor,
        Action::LogCopyMermaid => LogOp::CopyMermaid,
        Action::LogFilesCollapseAll => LogOp::Files(FilesOp::ToggleFoldAll),
        Action::LogFilesFilter => LogOp::Files(FilesOp::Filter),
        Action::LogFilesExpandAll => LogOp::Files(FilesOp::Fold(TreeFold::ExpandAll)),
        Action::LogFilesCollapseAllFolders => LogOp::Files(FilesOp::Fold(TreeFold::CollapseAll)),
        Action::LogFilesExpandBelow => LogOp::Files(FilesOp::Fold(TreeFold::ExpandBelow)),
        Action::LogFilesCollapseBelow => LogOp::Files(FilesOp::Fold(TreeFold::CollapseBelow)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a Log op.
pub fn for_palette(command: PaletteCommand) -> Option<LogOp> {
    Some(match command {
        PaletteCommand::LogColumn(cmd) => LogOp::Column(cmd),
        PaletteCommand::ToggleColumn(col) => LogOp::ToggleColumn(col),
        PaletteCommand::FilterLogByAuthor => LogOp::FilterAuthor,
        PaletteCommand::ClearAuthorFilter => LogOp::ClearAuthor,
        PaletteCommand::CopySelectedAsMermaid => LogOp::CopyMermaid,
        _ => return None,
    })
}

/// Leaves the Log's column mode (`Esc`, `Enter` while a column is picked).
pub fn leave_column_pick(window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, |ws, _, cx| {
        ws.log.update(cx, |l, cx| l.leave_column_pick(cx))
    });
}

/// Runs a Log op.
pub fn run(op: LogOp, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, window, cx| {
        let text = match op {
            LogOp::Column(cmd) => {
                // The keys of the column mode are the Log's: the Log takes the keyboard.
                ws.focus_log(window, cx);
                ws.log.update(cx, |l, cx| l.column_cmd(cmd, window, cx))
            }
            LogOp::ToggleColumn(col) => ws.log.update(cx, |l, cx| l.toggle_column(col, cx)),
            LogOp::FilterAuthor => {
                ws.log.update(cx, |l, cx| l.open_author_filter(window, cx));
                String::new()
            }
            LogOp::ClearAuthor => ws.log.update(cx, |l, cx| l.clear_author_filter(cx)),
            LogOp::CopyMermaid => {
                ws.log.update(cx, |l, cx| l.copy_mermaid(window, cx));
                String::new()
            }
            LogOp::Files(op) => {
                ws.right.update(cx, |r, cx| match op {
                    FilesOp::Fold(f) => r.commit_fold(f, cx),
                    FilesOp::ToggleFoldAll => r.commit_toggle_fold_all(cx),
                    FilesOp::Filter => r.focus_commit_filter(window, cx),
                });
                String::new()
            }
        };
        if !text.is_empty() {
            ws.say(text, cx);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_and_its_palette_twin_agree() {
        assert_eq!(
            for_action(Action::LogColumnsWider),
            for_palette(PaletteCommand::LogColumn(LogColumnCmd::Wider))
        );
        assert_eq!(
            for_action(Action::LogFilterAuthor),
            for_palette(PaletteCommand::FilterLogByAuthor)
        );
        assert_eq!(
            for_action(Action::LogCopyMermaid),
            for_palette(PaletteCommand::CopySelectedAsMermaid)
        );
    }
}
