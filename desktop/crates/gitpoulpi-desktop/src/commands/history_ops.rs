//! The history-rewriting commands: which registry ids the desktop runs as a [`HistoryOp`] and how one runs.
//! Reword and amend, the interactive rebase and its keys, the split editor, the rebase `Continue`, and the
//! history-rewrite workbench (the `Rewrite: ...` palette rows and the `rewrite.*` keys, behind the
//! `history-rewrite` feature as in the terminal UI). The work is in `history/` and the window's side in
//! `app/workspace/history.rs`; this file is the table the dispatcher reads.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::reword_ui::AmendScope;
use gitpoulpi_app::palette::vocab::rewrite_view::{RewriteEntry, RuleTemplate};
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_core::domain::RebaseAction;
use gpui_kit::{App, Window};

use super::exec::with_workspace;
use crate::history::rebase::{self, RebaseCmd};
use crate::history::reword::{self, RewordCmd};

/// The keys of the split editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitCmd {
    LineMode,
    MoveUp,
    MoveDown,
    Reset,
}

/// The keys of the workbench.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewriteCmd {
    Preview,
    Apply,
    Cancel,
    AddRule,
    ToggleRule,
    MoveUp,
    MoveDown,
    DeleteRule,
    RestoreRule,
    DuplicateRule,
    NextTab,
    PrevTab,
    SaveShared,
    SaveMine,
    Load,
    Name,
    ProtectedAll,
    ProtectedNone,
    CheckTools,
    Analyze,
    AiRules,
}

/// What a history command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryOp {
    /// "Edit commit message" on the Log's selected commit.
    EditMessage,
    /// The Amend popup on it, over `scope`'s fields.
    Amend(AmendScope),
    /// The split editor on it.
    SplitCommit,
    /// The interactive-rebase popup for the commits after it.
    InteractiveRebase,
    /// Continue the stopped rebase.
    RebaseContinue,
    /// A key of the rebase popup.
    Rebase(RebaseCmd),
    /// A key of the reword popup.
    Reword(RewordCmd),
    /// A key of the split editor.
    Split(SplitCmd),
    /// The workbench, opened as the entry says.
    Rewrite(RewriteEntry),
    /// A key of the workbench.
    RewriteKey(RewriteCmd),
}

/// The op of a key action.
pub fn for_action(action: Action) -> Option<HistoryOp> {
    use Action as A;
    use RebaseAction as R;
    Some(match action {
        A::GitEditMessage => HistoryOp::EditMessage,
        A::GitAmend => HistoryOp::Amend(AmendScope::All),
        A::GitEditAuthor => HistoryOp::Amend(AmendScope::Author),
        A::RebasePick => HistoryOp::Rebase(RebaseCmd::Set(R::Pick)),
        A::RebaseReword => HistoryOp::Rebase(RebaseCmd::Set(R::Reword)),
        A::RebaseSquash => HistoryOp::Rebase(RebaseCmd::Set(R::Squash)),
        A::RebaseFixup => HistoryOp::Rebase(RebaseCmd::Set(R::Fixup)),
        A::RebaseDrop => HistoryOp::Rebase(RebaseCmd::Set(R::Drop)),
        A::RebaseEdit => HistoryOp::Rebase(RebaseCmd::Set(R::Edit)),
        A::RebaseAutosquash => HistoryOp::Rebase(RebaseCmd::Autosquash),
        A::RebaseStart => HistoryOp::Rebase(RebaseCmd::Start),
        A::RebaseReset => HistoryOp::Rebase(RebaseCmd::Reset),
        A::RebaseSplit => HistoryOp::Rebase(RebaseCmd::Split),
        A::RebaseMoveUp => HistoryOp::Rebase(RebaseCmd::MoveUp),
        A::RebaseMoveDown => HistoryOp::Rebase(RebaseCmd::MoveDown),
        A::RewordApply => HistoryOp::Reword(RewordCmd::Apply),
        A::RewordDeeper if cfg!(feature = "history-rewrite") => {
            HistoryOp::Reword(RewordCmd::Deeper)
        }
        A::SplitLineMode => HistoryOp::Split(SplitCmd::LineMode),
        A::SplitMoveUp => HistoryOp::Split(SplitCmd::MoveUp),
        A::SplitMoveDown => HistoryOp::Split(SplitCmd::MoveDown),
        A::SplitReset => HistoryOp::Split(SplitCmd::Reset),
        A::GitRewriteWorkbench if cfg!(feature = "history-rewrite") => {
            HistoryOp::Rewrite(RewriteEntry::Workbench)
        }
        A::Palette(_) => return None,
        other => return rewrite_key(other),
    })
}

#[cfg(feature = "history-rewrite")]
fn rewrite_key(action: Action) -> Option<HistoryOp> {
    use Action as A;
    use RewriteCmd as C;
    Some(HistoryOp::RewriteKey(match action {
        A::RewritePreview => C::Preview,
        A::RewriteApply => C::Apply,
        A::RewriteCancel => C::Cancel,
        A::RewriteAddRule => C::AddRule,
        A::RewriteToggleRule => C::ToggleRule,
        A::RewriteMoveUp => C::MoveUp,
        A::RewriteMoveDown => C::MoveDown,
        A::RewriteDeleteRule => C::DeleteRule,
        A::RewriteRestoreRule => C::RestoreRule,
        A::RewriteDuplicateRule => C::DuplicateRule,
        A::RewriteNextTab => C::NextTab,
        A::RewritePrevTab => C::PrevTab,
        A::RewriteSaveShared => C::SaveShared,
        A::RewriteSaveMine => C::SaveMine,
        A::RewriteLoad => C::Load,
        A::RewriteName => C::Name,
        A::RewriteProtectedAll => C::ProtectedAll,
        A::RewriteProtectedNone => C::ProtectedNone,
        A::RewriteCheckTools => C::CheckTools,
        A::RewriteAnalyze => C::Analyze,
        A::RewriteAiRules if cfg!(feature = "ai") => C::AiRules,
        _ => return None,
    }))
}

#[cfg(not(feature = "history-rewrite"))]
fn rewrite_key(_: Action) -> Option<HistoryOp> {
    None
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<HistoryOp> {
    use PaletteCommand as C;
    Some(match command {
        C::EditSelectedCommitMessage => HistoryOp::EditMessage,
        C::AmendSelectedCommit(scope) => HistoryOp::Amend(scope),
        C::SplitSelectedCommit => HistoryOp::SplitCommit,
        C::InteractiveRebaseFromSelectedCommit => HistoryOp::InteractiveRebase,
        C::RebaseContinue => HistoryOp::RebaseContinue,
        // The script editor with its AI and the purge screen are the terminal UI's for now: their rows stay
        // to do.
        C::Rewrite(RewriteEntry::Purge) => return None,
        C::Rewrite(RewriteEntry::ScriptAi) if !cfg!(feature = "ai") => return None,
        C::Rewrite(RewriteEntry::RulesAi) if !cfg!(feature = "ai") => return None,
        C::Rewrite(entry) if cfg!(feature = "history-rewrite") => {
            if matches!(entry, RewriteEntry::Rule(t) if !template_on(t)) {
                return None;
            }
            HistoryOp::Rewrite(entry)
        }
        _ => return None,
    })
}

/// Whether the build has the rule kind: the script rules need `rewrite-scripts`.
fn template_on(template: RuleTemplate) -> bool {
    template != RuleTemplate::Script || cfg!(feature = "rewrite-scripts")
}

/// Runs a history op on the main window.
pub fn run(op: HistoryOp, window: &mut Window, cx: &mut App) {
    match op {
        HistoryOp::Rebase(cmd) => rebase::run_cmd(cmd, window, cx),
        HistoryOp::Reword(cmd) => reword::run_cmd(cmd, window, cx),
        other => with_workspace(window, cx, move |ws, window, cx| {
            ws.run_history_op(other, window, cx)
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_and_its_palette_row_are_the_same_op() {
        assert_eq!(
            for_action(Action::GitEditMessage),
            for_palette(PaletteCommand::EditSelectedCommitMessage)
        );
        assert_eq!(
            for_action(Action::GitAmend),
            for_palette(PaletteCommand::AmendSelectedCommit(AmendScope::All))
        );
        assert_eq!(
            for_action(Action::GitEditAuthor),
            for_palette(PaletteCommand::AmendSelectedCommit(AmendScope::Author))
        );
    }

    #[test]
    fn the_script_ai_and_rules_ai_rows_follow_the_ai_feature() {
        for entry in [RewriteEntry::ScriptAi, RewriteEntry::RulesAi] {
            assert_eq!(
                for_palette(PaletteCommand::Rewrite(entry)).is_some(),
                cfg!(all(feature = "ai", feature = "history-rewrite"))
            );
        }
        assert_eq!(
            for_palette(PaletteCommand::Rewrite(RewriteEntry::Purge)),
            None
        );
    }
}
