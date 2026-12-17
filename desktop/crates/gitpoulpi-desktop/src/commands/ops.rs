//! The dispatcher's table: every command the desktop implements, as an [`Op`].
//!
//! [`op_for`] is the only place that says "the desktop does this". A command it maps to `None` is not
//! implemented yet: running it answers "not available yet" in the status line (see `exec`). The parity
//! table derives its `done` set from this function ([`implemented_ids`]), so a command cannot be marked
//! done without being handled here.

use std::collections::BTreeSet;

use gitpoulpi_app::keymap::{Action, Ctx};
use gitpoulpi_app::palette::vocab::diff_view::DiffViewMode;
use gitpoulpi_app::palette::vocab::log_table::LogColumnCmd;
use gitpoulpi_app::palette::vocab::status_pane::{FileContextAction, StatusSection};
use gitpoulpi_app::palette::vocab::tree_fold::TreeFold;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand};
use gitpoulpi_app::registry::{parity_rows, ParityKind};

use super::catalog::{command_for_id, Command};
use super::commit_ops::{self, CommitOp};
use crate::daemon::transfer::Transfer;

/// What the desktop does for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    OpenPalette,
    Quit,
    /// Open the Log's find bar.
    FindInLog,
    /// Reload the refs and the Log.
    Refresh,
    /// The keybindings view.
    Keybindings,
    /// The first key of a two-key chord (Ctrl+G, Ctrl+N): the next key is looked up in that context.
    Prefix(Ctx),
    ToggleRefsPane,
    ToggleStatusPane,
    ChangeTheme,
    ChangeLanguage,
    ChangeGraphColors,
    FocusRefs,
    FocusRefsFilter,
    FocusLog,
    FocusStatus,
    FitColumns,
    ResetColumns,
    /// Fetch, Pull, Push, Undo or Redo through the daemon (the toolbar's five write buttons).
    Git(Transfer),
    /// Hide the selected Refs row from the graph, or show it again.
    RefsToggleHide,
    /// Solo the selected Refs row, or clear it.
    RefsToggleSolo,
    RefsClearSolo,
    RefsShowAllHidden,
    /// Fold or unfold the Refs folders (all of them, or the selected folder and what is inside it).
    RefsFold(TreeFold),
    /// Fold or unfold the section the Refs selection is in.
    RefsToggleSection,
    /// Scroll the section the Refs selection is in sideways (`right`: towards the ends of long names).
    RefsScroll {
        right: bool,
    },
    /// Close the file diff and go back to the Log.
    DiffClose,
    /// `q` in the Diff: leaves the line selection first, then closes (the terminal UI's ladder).
    DiffCloseKey,
    /// The layout of the file diff: `None` toggles, `Some` sets it.
    DiffLayout(Option<DiffViewMode>),
    DiffToggleWrap,
    DiffToggleWhitespace,
    DiffToggleIgnoreWhitespace,
    DiffStepHunk {
        forward: bool,
    },
    /// Staging and committing in the working-changes pane.
    Status(StatusOp),
    /// Stage, unstage or discard a hunk or lines of the open working-tree diff.
    DiffPart(DiffPartOp),
    /// The Log's commit operations and the comparison of selected rows (`commit_ops`).
    Commit(CommitOp),
    /// Branches, tags and stashes (`refs_ops.rs`).
    Refs(super::refs_ops::RefOp),
    /// The undo history, Activity Log, jobs and grouped push (`activity_ops.rs`).
    Activity(super::activity_ops::ActivityOp),
    /// The pull and push variants, the grouped push and Refresh all (`git_ops.rs`).
    Sync(super::git_ops::GitOp),
    /// The Refs pane's filter, hierarchy, mark and drop, sections (`refs_pane_ops.rs`).
    RefsPane(super::refs_pane_ops::RefsPaneOp),
    /// Worktrees, submodules, remotes, LFS and the file menu (`repo_ops.rs`, `file_ops.rs`).
    Repo(super::repo_ops::RepoOp),
    /// Tabs, the Home and opening repositories (`tab_ops.rs`).
    Tab(super::tab_ops::TabOp),
    /// Pull requests, issues and the conversation view (`hosting_ops.rs`).
    Hosting(super::hosting_ops::HostingOp),
    /// The merge conflict view (`merge_ops.rs`).
    Merge(super::merge_ops::MergeOp),
    /// The built-in editor and the diff's copy (`editor_ops.rs`).
    Editor(super::editor_ops::EditorOp),
    /// The Radar tab and its commands (`radar_ops.rs`).
    Radar(super::radar_ops::RadarOp),
    /// Workspaces: the tab, the switcher and the Home page's commands (`workspace_ops.rs`).
    Workspaces(super::workspace_ops::WsOp),
    /// The Settings screen and its palette rows (`settings_ops.rs`).
    Settings(super::settings_ops::SettingsOp),
    /// The review of a request (`review_ops.rs`).
    Review(super::review_ops::ReviewOp),
    /// Reword, amend, the interactive rebase, the split editor and the rewrite workbench (`history_ops.rs`).
    History(super::history_ops::HistoryOp),
    /// The File History, File View, Blame and image view (`view_ops.rs`).
    Views(super::view_ops::ViewOp),
    /// About, updates, row tints and the keys that size panes (`nav_ops.rs`).
    Nav(super::nav_ops::NavOp),
    /// The open diff's LFS, hunks-only, minimap and encoding toggles (`diff_ops.rs`).
    DiffToggle(super::diff_ops::DiffOp),
    /// The Log's columns, author filter and Mermaid copy (`log_ops.rs`).
    LogView(super::log_ops::LogOp),
    /// The AI commands (`ai_ops.rs`).
    Ai(super::ai_ops::AiOp),
    /// The user's sequences (`sequence_ops.rs`).
    Sequence(super::sequence_ops::SequenceOp),
    /// Terminal here and the AI agent on the active tab's folder (`launch_ops.rs`).
    Launch(super::launch_ops::LaunchOp),
    /// The machine rows of Settings: shortcuts, aliases, PATH, the primary role (`host_ops.rs`).
    Host(super::host_ops::HostOp),
    /// The small palette commands (`small_ops.rs`).
    Small(super::small_ops::SmallOp),
    /// Sparse Checkout, Change Profile, Licenses, Review security check (`extra_ops.rs`).
    Extra(super::extra_ops::ExtraOp),
    /// The commit column (`commit_column_ops.rs`).
    CommitColumn(gitpoulpi_app::palette::vocab::commit_column::ColumnCmd),
    /// The Flow menu and the branching-workflow dialogs (`flow_ops.rs`).
    Flow(super::flow_ops::FlowOp),
    /// The view an AI agent offered, and the way back (`agent_ops.rs`).
    Agent(super::agent_ops::AgentOp),
    /// The folder picker's keys, on the open picker (`folder_picker.rs`).
    FolderPicker(crate::folder_picker::PickerKey),
}

/// What the working-changes pane does (its lists and the commit form).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusOp {
    StageSelected,
    UnstageSelected,
    StageAll,
    DiscardAll,
    DiscardSelected,
    /// Stage what is selected in Unstaged, unstage what is selected in Staged (`Ctrl+Space`).
    ToggleStage,
    OpenDiff,
    /// "View all files": the commit on show lists its whole tree.
    ToggleViewAll,
    TogglePathTree,
    ToggleAmend,
    ToggleSkipHooks,
    /// The keyboard goes to the commit summary.
    FocusMessage,
    /// The commit button.
    Commit,
    /// `Ctrl+G Enter`: commit when ready, else take the keyboard to the summary.
    CommitNow,
    SelectAll,
    ClearSelection,
    ToggleSelection,
    FocusSection(StatusSection),
    /// Fold or unfold the folders of the Tree lists (`=`, `-`, `*`, `_`).
    Fold(TreeFold),
    /// `z`: fold all folders, or unfold them when some are folded.
    ToggleFoldAll,
}

/// What the open diff does with the hunk under the cursor or the selected lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffPartOp {
    /// `Space`: stage or unstage the hunk, by the half the diff was opened from.
    ToggleHunk,
    /// `Enter`: stage or unstage the selected lines.
    ToggleLines,
    StageHunk,
    UnstageHunk,
    StageLines,
    UnstageLines,
    DiscardHunk,
    DiscardLines,
    /// `v`: start or drop a line selection.
    SelectLines,
}

/// The op of a key action, if the desktop implements it.
pub fn op_for_action(action: Action) -> Option<Op> {
    use Action as A;
    Some(match action {
        A::GlobalPalette => Op::OpenPalette,
        A::GlobalQuit => Op::Quit,
        A::GlobalFindInLog => Op::FindInLog,
        A::GlobalRefresh => Op::Refresh,
        A::GlobalHelp | A::NavToggleHelp => Op::Keybindings,
        A::GlobalGitPrefix => Op::Prefix(Ctx::GitPrefix),
        A::GlobalNavPrefix => Op::Prefix(Ctx::NavPrefix),
        A::NavCollapseLeft => Op::ToggleRefsPane,
        A::NavCollapseRight => Op::ToggleStatusPane,
        A::NavChangeTheme => Op::ChangeTheme,
        A::NavChangeLanguage => Op::ChangeLanguage,
        A::NavChangeGraphColorTheme => Op::ChangeGraphColors,
        A::LogColumnsFitAll => Op::FitColumns,
        A::LogColumnsResetWidth => Op::ResetColumns,
        A::GlobalUndo => Op::Git(Transfer::Undo),
        A::GlobalRedo => Op::Git(Transfer::Redo),
        A::GitFetchAll => Op::Git(Transfer::Fetch),
        A::GitPull => Op::Git(Transfer::Pull),
        A::GitPush => Op::Git(Transfer::Push),
        A::RefsSolo => Op::RefsToggleSolo,
        A::RefsClearSolo => Op::RefsClearSolo,
        A::RefsShowAll => Op::RefsShowAllHidden,
        A::RefsFilter => Op::FocusRefsFilter,
        A::RefsExpandAll => Op::RefsFold(TreeFold::ExpandAll),
        A::RefsExpandBelow => Op::RefsFold(TreeFold::ExpandBelow),
        A::RefsCollapseBelow => Op::RefsFold(TreeFold::CollapseBelow),
        A::RefsCollapseAll => Op::RefsFold(TreeFold::CollapseAll),
        A::RefsScrollLeft => Op::RefsScroll { right: false },
        A::RefsScrollRight => Op::RefsScroll { right: true },
        A::DiffClose => Op::DiffCloseKey,
        A::DiffNextHunk => Op::DiffStepHunk { forward: true },
        A::DiffPrevHunk => Op::DiffStepHunk { forward: false },
        A::DiffToggleLayout => Op::DiffLayout(None),
        A::DiffToggleWrap => Op::DiffToggleWrap,
        A::DiffToggleWhitespace => Op::DiffToggleWhitespace,
        A::DiffToggleIgnoreWhitespace => Op::DiffToggleIgnoreWhitespace,
        A::GitStageFile => Op::Status(StatusOp::StageSelected),
        A::GitUnstageFile => Op::Status(StatusOp::UnstageSelected),
        A::GitStageAll => Op::Status(StatusOp::StageAll),
        A::GitDiscardAll => Op::Status(StatusOp::DiscardAll),
        A::GitCommitNow | A::GitCompose => Op::Status(StatusOp::CommitNow),
        A::StatusCompose => Op::Status(StatusOp::FocusMessage),
        A::StatusToggleFileMode | A::LogToggleFileMode => Op::Status(StatusOp::TogglePathTree),
        A::StatusAmend => Op::Status(StatusOp::ToggleAmend),
        A::StatusSkipHooks => Op::Status(StatusOp::ToggleSkipHooks),
        A::StatusStageToggle => Op::Status(StatusOp::ToggleStage),
        A::StatusOpenDiff => Op::Status(StatusOp::OpenDiff),
        A::LogViewAllFiles | A::StatusViewAllFiles => Op::Status(StatusOp::ToggleViewAll),
        A::ComposerCommit => Op::Status(StatusOp::Commit),
        A::StatusCollapseAll => Op::Status(StatusOp::ToggleFoldAll),
        A::StatusExpandAll => Op::Status(StatusOp::Fold(TreeFold::ExpandAll)),
        A::StatusCollapseAllFolders => Op::Status(StatusOp::Fold(TreeFold::CollapseAll)),
        A::StatusExpandBelow => Op::Status(StatusOp::Fold(TreeFold::ExpandBelow)),
        A::StatusCollapseBelow => Op::Status(StatusOp::Fold(TreeFold::CollapseBelow)),
        A::DiffStageHunk => Op::DiffPart(DiffPartOp::ToggleHunk),
        A::DiffStageLines => Op::DiffPart(DiffPartOp::ToggleLines),
        A::DiffDiscardHunk => Op::DiffPart(DiffPartOp::DiscardHunk),
        A::DiffDiscardLines => Op::DiffPart(DiffPartOp::DiscardLines),
        A::DiffSelectLines => Op::DiffPart(DiffPartOp::SelectLines),
        // A palette command bound to a key of its own.
        A::Palette(_) => return palette_entry(action).and_then(|e| op_for_palette(e.command)),
        _ => {
            return commit_ops::op_for_action(action)
                .map(Op::Commit)
                .or_else(|| super::refs_ops::for_action(action).map(Op::Refs))
                .or_else(|| super::activity_ops::for_action(action).map(Op::Activity))
                .or_else(|| super::merge_ops::for_action(action).map(Op::Merge))
                .or_else(|| super::editor_ops::for_action(action).map(Op::Editor))
                .or_else(|| super::git_ops::for_action(action).map(Op::Sync))
                .or_else(|| super::refs_pane_ops::for_action(action).map(Op::RefsPane))
                .or_else(|| super::repo_ops::for_action(action).map(Op::Repo))
                .or_else(|| super::tab_ops::for_action(action).map(Op::Tab))
                .or_else(|| super::hosting_ops::for_action(action).map(Op::Hosting))
                .or_else(|| super::radar_ops::for_action(action).map(Op::Radar))
                .or_else(|| super::workspace_ops::for_action(action).map(Op::Workspaces))
                .or_else(|| super::settings_ops::for_action(action).map(Op::Settings))
                .or_else(|| super::review_ops::for_action(action).map(Op::Review))
                .or_else(|| super::history_ops::for_action(action).map(Op::History))
                .or_else(|| super::view_ops::for_action(action).map(Op::Views))
                .or_else(|| super::nav_ops::for_action(action).map(Op::Nav))
                .or_else(|| super::diff_ops::for_action(action).map(Op::DiffToggle))
                .or_else(|| super::log_ops::for_action(action).map(Op::LogView))
                .or_else(|| super::ai_ops::for_action(action).map(Op::Ai))
                .or_else(|| super::sequence_ops::for_action(action).map(Op::Sequence))
                .or_else(|| super::commit_column_ops::for_action(action).map(Op::CommitColumn))
                .or_else(|| super::flow_ops::for_action(action).map(Op::Flow))
                .or_else(|| super::agent_ops::for_action(action).map(Op::Agent))
                .or_else(|| crate::folder_picker::PickerKey::of(action).map(Op::FolderPicker))
        }
    })
}

/// The op of a palette command, if the desktop implements it.
pub fn op_for_palette(command: PaletteCommand) -> Option<Op> {
    use PaletteCommand as C;
    Some(match command {
        C::Quit => Op::Quit,
        C::SearchLog => Op::FindInLog,
        C::Refresh => Op::Refresh,
        C::ToggleHelp => Op::Keybindings,
        C::ToggleRefsPaneCollapsed => Op::ToggleRefsPane,
        C::ToggleStatusPaneCollapsed => Op::ToggleStatusPane,
        C::ChangeTheme => Op::ChangeTheme,
        C::ChangeLanguage => Op::ChangeLanguage,
        C::ChangeGraphColorTheme => Op::ChangeGraphColors,
        C::FocusRefs => Op::FocusRefs,
        C::FocusRefsFilter => Op::FocusRefsFilter,
        C::FocusLog => Op::FocusLog,
        C::FocusStatus => Op::FocusStatus,
        C::Undo => Op::Git(Transfer::Undo),
        C::Redo => Op::Git(Transfer::Redo),
        C::Fetch => Op::Git(Transfer::Fetch),
        C::Pull => Op::Git(Transfer::Pull),
        C::Push => Op::Git(Transfer::Push),
        C::ToggleHideInGraph | C::ToggleHideSelectedFolder => Op::RefsToggleHide,
        C::ToggleSolo | C::ToggleSoloSelectedFolder => Op::RefsToggleSolo,
        C::StopSoloing => Op::RefsClearSolo,
        C::ShowAllHiddenRefs => Op::RefsShowAllHidden,
        C::FilterRefs => Op::FocusRefsFilter,
        C::RefsFold(f) => Op::RefsFold(f),
        // The desktop scrolls only the Refs sections sideways: the palette's pane scroll is theirs.
        C::PaneScroll(gitpoulpi_app::palette::vocab::hscroll::Dir::Left) => {
            Op::RefsScroll { right: false }
        }
        C::PaneScroll(gitpoulpi_app::palette::vocab::hscroll::Dir::Right) => {
            Op::RefsScroll { right: true }
        }
        C::ToggleSectionCollapse => Op::RefsToggleSection,
        C::OpenDiff => Op::Status(StatusOp::OpenDiff),
        C::CloseDiff => Op::DiffClose,
        C::NextHunk => Op::DiffStepHunk { forward: true },
        C::PrevHunk => Op::DiffStepHunk { forward: false },
        C::DiffMode(mode) => Op::DiffLayout(Some(mode)),
        C::ToggleWordWrap => Op::DiffToggleWrap,
        C::ToggleWhitespace => Op::DiffToggleWhitespace,
        C::ToggleIgnoreWhitespace => Op::DiffToggleIgnoreWhitespace,
        C::StageSelectedFile | C::FileMenu(FileContextAction::Stage) => {
            Op::Status(StatusOp::StageSelected)
        }
        C::UnstageSelectedFile | C::FileMenu(FileContextAction::Unstage) => {
            Op::Status(StatusOp::UnstageSelected)
        }
        C::FileMenu(FileContextAction::Discard) => Op::Status(StatusOp::DiscardSelected),
        C::StageAll => Op::Status(StatusOp::StageAll),
        C::DiscardAllChanges => Op::Status(StatusOp::DiscardAll),
        C::Commit | C::CommitNow => Op::Status(StatusOp::CommitNow),
        C::FilesToggleViewAll => Op::Status(StatusOp::ToggleViewAll),
        C::FilesTogglePathTree => Op::Status(StatusOp::TogglePathTree),
        C::CommitToggleSkipHooks => Op::Status(StatusOp::ToggleSkipHooks),
        C::FilesSelectAll => Op::Status(StatusOp::SelectAll),
        C::FilesClearSelection => Op::Status(StatusOp::ClearSelection),
        C::FilesToggleSelection => Op::Status(StatusOp::ToggleSelection),
        C::FocusStatusSection(section) => Op::Status(StatusOp::FocusSection(section)),
        C::FilesFold(f) => Op::Status(StatusOp::Fold(f)),
        C::StageHunk => Op::DiffPart(DiffPartOp::StageHunk),
        C::UnstageHunk => Op::DiffPart(DiffPartOp::UnstageHunk),
        C::StageLines => Op::DiffPart(DiffPartOp::StageLines),
        C::UnstageLines => Op::DiffPart(DiffPartOp::UnstageLines),
        C::DiscardHunk => Op::DiffPart(DiffPartOp::DiscardHunk),
        C::DiscardLines => Op::DiffPart(DiffPartOp::DiscardLines),
        C::SelectLines => Op::DiffPart(DiffPartOp::SelectLines),
        C::LogColumn(LogColumnCmd::FitAllToContent) => Op::FitColumns,
        C::LogColumn(LogColumnCmd::ResetWidth) => Op::ResetColumns,
        _ => {
            return commit_ops::op_for_palette(command)
                .map(Op::Commit)
                .or_else(|| super::refs_ops::for_palette(command).map(Op::Refs))
                .or_else(|| super::activity_ops::for_palette(command).map(Op::Activity))
                .or_else(|| super::merge_ops::for_palette(command).map(Op::Merge))
                .or_else(|| super::editor_ops::for_palette(command).map(Op::Editor))
                .or_else(|| super::git_ops::for_palette(command).map(Op::Sync))
                .or_else(|| super::refs_pane_ops::for_palette(command).map(Op::RefsPane))
                .or_else(|| super::repo_ops::for_palette(command).map(Op::Repo))
                .or_else(|| super::tab_ops::for_palette(command).map(Op::Tab))
                .or_else(|| super::hosting_ops::for_palette(command).map(Op::Hosting))
                .or_else(|| super::radar_ops::for_palette(command).map(Op::Radar))
                .or_else(|| super::workspace_ops::for_palette(command).map(Op::Workspaces))
                .or_else(|| super::settings_ops::for_palette(command).map(Op::Settings))
                .or_else(|| super::review_ops::for_palette(command).map(Op::Review))
                .or_else(|| super::history_ops::for_palette(command).map(Op::History))
                .or_else(|| super::view_ops::for_palette(command).map(Op::Views))
                .or_else(|| super::nav_ops::for_palette(command).map(Op::Nav))
                .or_else(|| super::diff_ops::for_palette(command).map(Op::DiffToggle))
                .or_else(|| super::log_ops::for_palette(command).map(Op::LogView))
                .or_else(|| super::ai_ops::for_palette(command).map(Op::Ai))
                .or_else(|| super::sequence_ops::for_palette(command).map(Op::Sequence))
                .or_else(|| super::launch_ops::for_palette(command).map(Op::Launch))
                .or_else(|| super::host_ops::for_palette(command).map(Op::Host))
                .or_else(|| super::small_ops::for_palette(command).map(Op::Small))
                .or_else(|| super::extra_ops::for_palette(command).map(Op::Extra))
                .or_else(|| super::commit_column_ops::for_palette(command).map(Op::CommitColumn))
                .or_else(|| super::flow_ops::for_palette(command).map(Op::Flow))
                .or_else(|| super::agent_ops::for_palette(command).map(Op::Agent))
        }
    })
}

/// The op of a command, `None` when the desktop does not implement it yet.
pub fn op_for(command: Command) -> Option<Op> {
    match command {
        Command::Action(a) => op_for_action(a),
        Command::Palette(c) => op_for_palette(c),
    }
}

/// The ids (of the registry's actions and palette commands) the dispatcher implements.
pub fn implemented_ids() -> BTreeSet<String> {
    parity_rows()
        .into_iter()
        .filter(|r| match r.kind {
            ParityKind::Action | ParityKind::Palette => {
                command_for_id(&r.id).and_then(op_for).is_some()
            }
            ParityKind::Family => {
                super::settings_ops::FAMILIES_DONE.contains(&r.id.as_str())
                    || super::sequence_ops::FAMILIES_DONE.contains(&r.id.as_str())
                    || super::flow_ops::FAMILIES_DONE.contains(&r.id.as_str())
                    || super::activity_ops::FAMILIES_DONE.contains(&r.id.as_str())
            }
        })
        .map(|r| r.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::palette::PALETTE_COMMANDS;

    /// A palette command and the key action it is the only twin of must do the same thing, or the merged
    /// parity row would say "done" for one and not the other.
    #[test]
    fn a_command_and_its_key_action_agree() {
        use gitpoulpi_app::palette::bindings::static_bind_action;
        for entry in PALETTE_COMMANDS {
            let Some(action) = static_bind_action(entry) else {
                continue;
            };
            let twins = PALETTE_COMMANDS
                .iter()
                .filter(|e| static_bind_action(e) == Some(action))
                .count();
            if twins != 1 {
                continue;
            }
            // Both go to the line's commit, but the terminal UI's Enter says nothing on a line not committed
            // yet where its palette row says why (`run_blame_op`).
            if action == gitpoulpi_app::keymap::Action::FileInsightOpenCommit {
                assert_eq!(
                    op_for_action(action),
                    Some(Op::Views(super::super::view_ops::ViewOp::Insight(
                        super::super::view_ops::InsightOp::OpenCommit
                    )))
                );
                continue;
            }
            assert_eq!(
                op_for_action(action),
                op_for_palette(entry.command),
                "{:?}",
                entry.command
            );
        }
    }

    #[test]
    fn the_known_commands_are_implemented() {
        let ids = implemented_ids();
        for id in [
            "global.palette",
            "global.quit",
            "global.find_in_log",
            "nav_prefix.collapse_refs",
            "nav_prefix.collapse_status",
            "nav_prefix.change_theme",
            "nav_prefix.change_language",
            "nav_prefix.change_graph_color_theme",
            "palette.focus_log",
        ] {
            assert!(ids.contains(id), "{id}");
        }
        for id in [
            "git_prefix.fetch_all",
            "git_prefix.pull",
            "git_prefix.push",
            "global.undo",
            "global.redo",
        ] {
            assert!(ids.contains(id), "{id}");
        }
        assert!(ids.contains("git_prefix.flow_menu"));
    }

    /// The guard against a placeholder coming back: every command of the registry that is not terminal
    /// only has an op, so no key, menu row or palette command can end in an "unavailable" answer; and
    /// the generated families are all implemented.
    #[test]
    fn every_command_that_is_not_terminal_only_runs_something() {
        use crate::parity::{rows_with, State};
        let done = implemented_ids();
        let missing: Vec<String> = rows_with(&done)
            .into_iter()
            .filter(|r| r.state == State::ToDo)
            .map(|r| r.id)
            .collect();
        assert!(
            missing.is_empty(),
            "commands with no desktop op that are not terminal only: {missing:?}"
        );
    }

    /// A terminal-only command is answered honestly, never with a "not available yet".
    #[test]
    fn a_command_without_an_op_says_it_is_the_terminals() {
        let c = command_for_id("status.scroll_left").expect("a terminal-only action");
        assert!(op_for(c).is_none());
        let text = super::super::exec::why_no_op(c);
        assert!(
            text.contains("only available in the terminal app"),
            "{text}"
        );
    }
}
