//! What the commands need to know about the window: which pane has the keyboard (the key context a
//! keystroke is resolved in) and the facts the palette's availability rules read.

use gitpoulpi_app::keymap::Ctx;
use gitpoulpi_app::palette::vocab::undo::Avail;
use gitpoulpi_app::palette::{PaletteContext, PaletteSummary};
use gpui_kit::{App, Window};

/// What the palette's workspace rules read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WsFacts {
    /// The window is in a workspace.
    pub active: bool,
    /// A workspace exists (or one is active).
    pub known: bool,
    /// A workspace row is selected on the Workspaces tab.
    pub selected: bool,
    /// Any row is selected on the Workspaces tab.
    pub row: bool,
}

/// A snapshot of the window, plain data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowState {
    /// The key context of the pane that has the keyboard; `Ctx::Global` when none does.
    pub pane: Ctx,
    /// The file diff is shown in the centre instead of the Log.
    pub diff_open: bool,
    /// The Log's selection is a real commit (not the WIP row or a stash).
    pub selected_commit: bool,
    /// The working tree has uncommitted changes.
    pub has_wip: bool,
    /// A file of the Unstaged / Staged list is selected (or has the cursor).
    pub unstaged_selected: bool,
    pub staged_selected: bool,
    /// Some file is conflicted: git refuses to commit.
    pub has_conflicts: bool,
    /// The open diff is one of the two working-tree halves (its hunks can be staged), and which one.
    pub stageable_diff: bool,
    pub diff_stages: bool,
    /// What is selected in the Refs sidebar.
    pub refs: crate::ref_target::SelectionFacts,
    /// How many files are conflicted, and whether the Status pane's selected file is one of them.
    pub conflicted_files: usize,
    pub conflicted_file_selected: bool,
    /// The merge view's facts while it is open, and whether the built-in editor is.
    pub merge: Option<crate::panels::merge::MergeFacts>,
    pub editor_open: bool,
    /// Which file view (history, file, blame, image) is in the centre (`panels::file_views`).
    pub files: crate::panels::file_views::FileViewFacts,
    /// A changed-file row of the selected commit is selected in the right pane.
    pub commit_file_selected: bool,
    /// The merge, cherry-pick or revert in progress: `(abortable, skippable, is a merge)`.
    pub operation: Option<(bool, bool, bool)>,
    /// What the journal offers for Undo and Redo.
    pub undo: Avail,
    pub redo: Avail,
    /// The view the undo-safety panel is open on (`None`: it is closed).
    pub safety_tab: Option<gitpoulpi_app::palette::vocab::safety_panel::Tab>,
    /// A blocked undo entry offers a branch to restore; the newest entries are one sequence run's.
    pub undo_offer: bool,
    pub undo_sequence: bool,
    /// The saved or last grouped push.
    pub group: gitpoulpi_app::palette::vocab::push_group::GroupState,
    /// How many repository tabs are open and the index of the current one.
    pub open_tabs: usize,
    pub tab_index: usize,
    /// The Home tab is on screen.
    pub in_home: bool,
    /// What the hosting commands can do now, and what the open conversation can do (`None`: none is open).
    pub hosting: gitpoulpi_app::palette::vocab::hosting_command::HostingAvailability,
    pub item: Option<gitpoulpi_app::palette::vocab::item::ItemAvail>,
    /// What the open text box's AI help can do (`None`: no text box with the help is open).
    pub composer: Option<gitpoulpi_app::palette::vocab::composer::ComposerAvail>,
    /// What the open review can do (`None`: none is open).
    pub review: Option<gitpoulpi_app::palette::vocab::review::ReviewAvail>,
    /// What the open Kanban board allows (`None`: no board is on screen).
    pub board: Option<gitpoulpi_app::palette::vocab::board::BoardAvail>,
    /// The Radar tab is on screen, and a row of it is selected.
    pub in_radar: bool,
    pub radar_row: bool,
    /// The Workspaces tab is on screen.
    pub in_workspaces: bool,
    pub workspaces: WsFacts,
    /// An agent's view change waits behind the chip, and the window can go back to where an agent moved it from.
    pub agent_pending: bool,
    pub agent_back: bool,
    /// The sensitive-files question is waiting for an answer.
    pub stage_guard_open: bool,
    /// The commit composer's review is open, and a file of it is selected.
    pub compose_open: bool,
    pub compose_file: bool,
    /// `(git.lfs_enabled resolved for the repository, it has LFS files, git-lfs is usable)`.
    pub lfs: (bool, bool, bool),
    /// The Settings screen is open over the window.
    pub settings_open: bool,
    /// A ref is marked as a keyboard drop source; the Log's `+N` popup was opened from the keyboard.
    pub ref_marked: bool,
    pub ref_popup_row: bool,
    /// Text is dragged over in the open diff or file view, or in the commit message block.
    pub text_selection: bool,
    pub commit_text_selection: bool,
    /// The repository has a pending auto-stash (its banner is up).
    pub auto_stash_pending: bool,
    /// Some local tag was deleted on its remote and waits for Delete or Keep (`crate::gone_tags`).
    pub tags_deleted_on_remote: bool,
    /// The Refs section with the keyboard can move up, down; the order is not the built-in one
    /// (`panels::refs::order`, the terminal UI's `sections_order`).
    pub refs_order: (bool, bool, bool),
}

impl Default for WindowState {
    fn default() -> Self {
        WindowState {
            pane: Ctx::Global,
            diff_open: false,
            selected_commit: false,
            has_wip: false,
            unstaged_selected: false,
            staged_selected: false,
            has_conflicts: false,
            conflicted_files: 0,
            conflicted_file_selected: false,
            merge: None,
            editor_open: false,
            files: Default::default(),
            commit_file_selected: false,
            operation: None,
            stageable_diff: false,
            diff_stages: false,
            refs: Default::default(),
            undo: Avail::Nothing,
            redo: Avail::Nothing,
            safety_tab: None,
            undo_offer: false,
            undo_sequence: false,
            group: Default::default(),
            open_tabs: 1,
            tab_index: 0,
            in_home: false,
            hosting: Default::default(),
            item: None,
            composer: None,
            review: None,
            board: None,
            in_radar: false,
            radar_row: false,
            in_workspaces: false,
            workspaces: WsFacts::default(),
            agent_pending: false,
            agent_back: false,
            stage_guard_open: false,
            compose_open: false,
            compose_file: false,
            lfs: (false, false, true),
            settings_open: false,
            ref_marked: false,
            ref_popup_row: false,
            text_selection: false,
            commit_text_selection: false,
            auto_stash_pending: false,
            tags_deleted_on_remote: false,
            refs_order: (false, false, false),
        }
    }
}

impl WindowState {
    /// The palette's availability context for this window.
    pub fn palette_context(&self) -> PaletteContext {
        // What the shared summary covers comes from it; the rest is what only the desktop's panes know.
        PaletteContext {
            selected_local_branch: self.refs.local_branch,
            selected_remote_branch: self.refs.remote_branch,
            selected_tag: self.refs.tag,
            selected_tag_is_unpushed: self.refs.tag_unpushed,
            selected_tag_remote_only: self.refs.tag_remote_only,
            selected_tag_differs: self.refs.tag_differs,
            selected_stash: self.refs.stash,
            selected_folder: self.refs.folder,
            selected_worktree: self.refs.worktree,
            selected_submodule: self.refs.submodule,
            has_submodules: self.refs.has_submodules,
            soloing: self.refs.soloing,
            has_hidden_refs: self.refs.hidden_refs,
            has_refs_filter: self.refs.filtered,
            ref_marked: self.ref_marked,
            ref_popup_row: self.ref_popup_row,
            has_text_selection: self.text_selection,
            commit_text_selection: self.commit_text_selection,
            auto_stash_pending: self.auto_stash_pending,
            tags_deleted_on_remote: self.tags_deleted_on_remote,
            in_repository_management: self.in_home || self.in_workspaces,
            workspace_active: self.workspaces.active,
            workspaces_known: self.workspaces.known,
            workspace_selected: self.workspaces.selected,
            management_row_selected: self.workspaces.row,
            radar_open: self.in_radar,
            radar_row: self.radar_row,
            agent_pending: self.agent_pending,
            agent_back: self.agent_back,
            has_stash: self.refs.has_stash,
            has_remotes: self.refs.has_remotes,
            safety_tab: self.safety_tab,
            undo_offer: self.undo_offer,
            undo_sequence: self.undo_sequence,
            group: self.group,
            hosting: self.hosting,
            item: self.item,
            composer: self.composer,
            review: self.review,
            board: self.board,
            in_file_view: self.files.open,
            in_history_view: self.files.history,
            blame_shown: self.files.blame,
            image_shown: self.files.image,
            binary_shown: self.files.image,
            image_diff_shown: self.files.image_diff,
            merge_open: self.merge.is_some(),
            editor_open: self.editor_open,
            merge_card: self.merge.is_some_and(|m| m.card),
            merge_picks_off: self.merge.is_some_and(|m| m.picks_off),
            merge_no_blocks: self.merge.is_some_and(|m| m.no_blocks),
            merge_strip_edited: self.merge.is_some_and(|m| m.strip_edited),
            merge_strip_resolved: self.merge.is_some_and(|m| m.strip_resolved),
            merge_strip_changed: self.merge.is_some_and(|m| m.strip_changed),
            conflicted_files: self.conflicted_files,
            conflicted_file_selected: self.conflicted_file_selected,
            operation_abortable: self.operation.is_some_and(|o| o.0),
            operation_skippable: self.operation.is_some_and(|o| o.1),
            merge_in_progress: self.operation.is_some_and(|o| o.2),
            stage_guard_open: self.stage_guard_open,
            compose_open: self.compose_open,
            compose_file: self.compose_file,
            update_known: update_known(),
            update_whys: gitpoulpi_link::updates::whys(),
            notes_open: crate::updates::notes::is_open(),
            ai_enabled: ai_flags().0,
            ai_running: ai_flags().1,
            local_agent: has_local_agent(),
            lfs_enabled: self.lfs.0,
            lfs_has_files: self.lfs.1,
            lfs_program_ok: self.lfs.2,
            refs_section_can_move_up: self.refs_order.0,
            refs_section_can_move_down: self.refs_order.1,
            refs_order_custom: self.refs_order.2,
            ..PaletteContext::from_summary(PaletteSummary {
                settings_open: self.settings_open,
                in_refs_pane: self.pane == Ctx::Refs,
                in_diff_view: self.diff_open,
                in_file_view: false,
                selected_commit: self.selected_commit,
                has_wip: self.has_wip,
                unstaged_file_selected: self.unstaged_selected,
                staged_file_selected: self.staged_selected,
                commit_file_selected: self.commit_file_selected,
                has_conflicts: self.has_conflicts,
                in_stageable_diff: self.stageable_diff,
                diff_stages: self.diff_stages,
                undo: self.undo,
                redo: self.redo,
                open_repository_tabs: self.open_tabs,
                current_tab_index: self.tab_index,
            })
        }
    }
}

/// A newer release is known (skipped or not): `Updates: Download` and `Skip` need one.
fn update_known() -> bool {
    let snap = gitpoulpi_link::updates::snapshot();
    snap.available.is_some() || snap.skipped.is_some()
}

/// `(AI is on, a request runs)` for the palette's availability rules.
fn ai_flags() -> (bool, bool) {
    #[cfg(feature = "ai")]
    {
        (crate::ai::enabled(), crate::ai::running())
    }
    #[cfg(not(feature = "ai"))]
    {
        (false, false)
    }
}

/// A local AI agent profile is set up (`Tab: Open AI Agent Here` needs one).
fn has_local_agent() -> bool {
    #[cfg(feature = "ai")]
    {
        !gitpoulpi_link::agent_launch::local_agents(&crate::ai::config()).is_empty()
    }
    #[cfg(not(feature = "ai"))]
    {
        false
    }
}

/// The state of the main window (the default state before it exists).
pub fn window_state(window: &Window, cx: &App) -> WindowState {
    let shell = crate::app::tabs::shell_of(cx);
    window_state_with(window, cx, |state, cx| {
        if let Some(shell) = &shell {
            shell.read(cx).fill_state(state, cx);
        }
    })
}

/// `window_state` for a caller running inside a `Shell` update: reading the Shell entity again from there
/// panics, so the Shell is passed in.
pub fn window_state_in(window: &Window, shell: &crate::app::tabs::Shell, cx: &App) -> WindowState {
    window_state_with(window, cx, |state, cx| shell.fill_state(state, cx))
}

fn window_state_with(
    window: &Window,
    cx: &App,
    fill_shell: impl FnOnce(&mut WindowState, &App),
) -> WindowState {
    let mut state = match crate::app::workspace_of(cx) {
        Some(ws) => ws.read(cx).command_state(window, cx),
        None => WindowState::default(),
    };
    fill_shell(&mut state, cx);
    state.stage_guard_open = crate::sensitive::question_open();
    state.settings_open = crate::settings::current(cx).is_some();
    #[cfg(feature = "ai")]
    if let Some(compose) = crate::ai::compose::current(cx) {
        state.compose_open = true;
        state.compose_file = compose.read(cx).file_selected();
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_context_follows_the_window() {
        let state = WindowState {
            pane: Ctx::Refs,
            diff_open: true,
            selected_commit: true,
            has_wip: true,
            undo: Avail::Ready,
            redo: Avail::Nothing,
            ..WindowState::default()
        };
        let ctx = state.palette_context();
        assert!(ctx.in_refs_pane && ctx.in_diff_view && ctx.selected_commit && ctx.has_wip);
        assert_eq!(ctx.undo, Avail::Ready);
        let ctx = WindowState::default().palette_context();
        assert!(!ctx.in_refs_pane && !ctx.selected_commit);
    }
}
