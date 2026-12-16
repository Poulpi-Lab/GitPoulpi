//! The branch, tag and stash commands: which registry ids the desktop implements as a [`RefOp`] and how
//! one is run. Following `staging.rs`: the ids map to an op here, `ops.rs` carries one dispatch line per
//! direction, and `exec.rs` one line to run it. The work itself is `Workspace::run_ref_op`
//! (`app/workspace/refs.rs`), the same code a menu row, a toolbar button, a click and a key reach.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::ref_menu::RefField;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand, StashTarget};
use gpui_kit::{App, Window};

use crate::app::workspace_of;
use crate::ref_target::RefTarget;

/// What a ref command does. The target is the Refs sidebar's selection (else the stash or branch the
/// command names), unless a menu hands one over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefOp {
    /// New branch at HEAD, or at the Log's selected commit.
    NewBranch,
    NewBranchAtCommit,
    NewTag,
    NewTagAtCommit,
    NewAnnotatedTagAtCommit,
    /// Check out the selected ref (a remote branch through its local twin).
    Checkout,
    /// Merge the selected branch into the checked-out one.
    Merge,
    /// Rebase the checked-out branch onto the selected one.
    Rebase,
    Rename,
    SetUpstream,
    FastForwardToCurrent,
    FastForwardCurrentToThis,
    /// `d`: delete the selected branch or tag, drop the selected stash.
    DeleteSelected,
    DeleteRemoteBranch,
    DeleteBranchAndRemote,
    DeleteTagFromRemote,
    PushTag,
    /// Download a remote-only tag.
    FetchTag,
    /// The list of the local tags a fetch saw their remote delete (`crate::gone_tags`).
    ReviewGoneTags,
    /// Hides the notice about those tags until another one comes (the notice's `Later`).
    HideGoneTagsNotice,
    /// Use the remote's version of a tag that differs.
    TakeRemoteTag,
    /// Force push a tag that differs.
    ForcePushTag,
    /// The menu's "Use <remote>'s version" row of the `n`th differing remote.
    TakeRemoteTagAt(u8),
    /// The menu's "Force push to <remote>" row of the `n`th differing remote.
    ForcePushTagAt(u8),
    /// "Push <branch> to <remote> only": the `n`th push target of the branch's group.
    PushToTarget(u8),
    /// "Pull from <remote> only": the `n`th remote of the checked-out branch's group.
    PullFromTarget(u8),
    /// Move the selected tag to the Log's selected commit.
    MoveTagToCommit,
    PushAllTags,
    AnnotateTag,
    Copy(RefField),
    StashPush,
    StashMessage,
    /// The selected stash when the Stashes section has the selection, else the latest.
    StashPop,
    StashApply,
    StashDrop,
    /// Show the stash's changes in the diff pane.
    StashShow,
    /// Show the ref's commit in the Log.
    Reveal,
    /// The Create pull request form for the selected local branch.
    StartPullRequest,
    /// The Reflog of the branch (its menu's row).
    Reflog,
    /// "Push to selected remotes...": the tick form of the branch.
    PushToSelected,
    /// Copy the link to the branch on its remote.
    CopyBranchLink,
    ToggleHide,
    ToggleSolo,
    /// A row of the sections checklist: it runs without closing the menu.
    Sections(super::refs_pane_ops::RefsPaneOp),
    /// A row of a section header's menu (Maximize, Hide all, Show all): it acts on the section the menu names.
    SectionRow(super::refs_pane_ops::RefsPaneOp),
    /// The rows of the Refs pane's own menus (a folder row's, a section header's): hide or solo every
    /// ref under the selected folder, fold the selected folder's subfolders, fold every folder, open
    /// the show/hide checklist of sections.
    FolderHide,
    FolderSolo,
    FoldBelow {
        expand: bool,
    },
    /// Every folder of one section: the section a section menu was opened on, `None` for the selection's
    /// (the keys and the palette, as the terminal UI's active section).
    FoldAll {
        expand: bool,
        section: Option<gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection>,
    },
    SectionsMenu,
    /// The keyboard twin of dragging the selected ref onto the checked-out branch.
    DropOnCurrent,
    /// A worktree, submodule, remote, LFS or file command a ref menu row carries (`repo_ops.rs`).
    Repo(super::repo_ops::RepoOp),
    /// A row of the diff's hunk menu (`panels/diff/menu.rs`).
    DiffMenu(crate::panels::diff::menu::MenuOp),
    /// A row of the view bar's `...` menu: the hidden button's own click (`view_bar.rs`).
    BarButton(&'static str),
    /// A row of a stuck-state strip's `...` menu: the folded button's own command (`stuck.rs`).
    Stuck(super::git_ops::StuckOp),
    /// A row of a toolbar arrow's menu shown from the `...` menu: the `i`th of the rows last offered.
    TransferRow(u8),
    /// A row of the toolbar's `Flow` dropdown: its Flow command.
    FlowRow(gitpoulpi_app::palette::vocab::flow::FlowCmd),
    /// A row of the first step of a drop on a Log row carrying several refs ("Drop X on which ref?"): the
    /// `i`th target the step offered; opens the drop menu for it.
    DropPick(u8),
    /// A row of the "which remote?" chooser a remote command opens: the `i`th remote it listed.
    RemotePick(u8),
}

/// The op of a key action, if the desktop implements it as a ref op.
pub fn for_action(action: Action) -> Option<RefOp> {
    Some(match action {
        Action::GitNewBranch => RefOp::NewBranch,
        Action::GitNewTag => RefOp::NewTag,
        Action::GitStashPush => RefOp::StashPush,
        Action::GitStashMessage => RefOp::StashMessage,
        Action::GitStashPop => RefOp::StashPop,
        Action::GitDeleteRef => RefOp::DeleteSelected,
        Action::GitRebaseOnto => RefOp::Rebase,
        Action::GitPushTags => RefOp::PushAllTags,
        Action::RefsReveal => RefOp::Reveal,
        // A palette command bound to a key of its own.
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a ref op.
pub fn for_palette(command: PaletteCommand) -> Option<RefOp> {
    use PaletteCommand as C;
    Some(match command {
        C::NewBranch => RefOp::NewBranch,
        C::NewTag => RefOp::NewTag,
        C::CreateBranchAtSelectedCommit => RefOp::NewBranchAtCommit,
        C::CreateTagAtSelectedCommit => RefOp::NewTagAtCommit,
        C::CreateAnnotatedTagAtSelectedCommit => RefOp::NewAnnotatedTagAtCommit,
        C::CheckoutSelectedRef => RefOp::Checkout,
        C::MergeSelectedRef => RefOp::Merge,
        C::RebaseOntoSelectedRef => RefOp::Rebase,
        C::RenameSelectedBranch => RefOp::Rename,
        C::SetUpstream => RefOp::SetUpstream,
        C::FastForwardSelectedToCurrent => RefOp::FastForwardToCurrent,
        C::FastForwardCurrentToSelected => RefOp::FastForwardCurrentToThis,
        C::DeleteSelectedRef => RefOp::DeleteSelected,
        C::DeleteSelectedRemoteBranch => RefOp::DeleteRemoteBranch,
        C::DeleteSelectedBranchAndRemote => RefOp::DeleteBranchAndRemote,
        C::DeleteSelectedTagFromRemote => RefOp::DeleteTagFromRemote,
        C::PushSelectedTag => RefOp::PushTag,
        C::FetchSelectedTag => RefOp::FetchTag,
        C::ReviewTagsDeletedOnRemote => RefOp::ReviewGoneTags,
        C::HideDeletedTagsNotice => RefOp::HideGoneTagsNotice,
        C::TakeRemoteSelectedTag => RefOp::TakeRemoteTag,
        C::ForcePushSelectedTag => RefOp::ForcePushTag,
        C::MoveSelectedTagToSelectedCommit => RefOp::MoveTagToCommit,
        C::PushAllUnpushedTags => RefOp::PushAllTags,
        C::RevealSelectedRefInGraph => RefOp::Reveal,
        C::StartPullRequestFromSelectedBranch => RefOp::StartPullRequest,
        C::AnnotateSelectedTag => RefOp::AnnotateTag,
        C::CopyRefField(f) => RefOp::Copy(f),
        C::StashPush => RefOp::StashPush,
        C::StashPushWithMessage => RefOp::StashMessage,
        C::StashPop(StashTarget::Selected | StashTarget::LatestOrLogRow | StashTarget::Latest) => {
            RefOp::StashPop
        }
        C::StashApply => RefOp::StashApply,
        C::StashDrop => RefOp::StashDrop,
        C::DropSelectedRefOnCurrent => RefOp::DropOnCurrent,
        _ => return None,
    })
}

/// Runs `op` on the Refs sidebar's selection.
pub fn run(op: RefOp, window: &mut Window, cx: &mut App) {
    run_on(op, None, window, cx);
}

/// Runs `op` on `target` (what a menu row or a drop names), or on the selection when `None`.
pub fn run_on(op: RefOp, target: Option<RefTarget>, window: &mut Window, cx: &mut App) {
    if let Some(ws) = workspace_of(cx) {
        ws.update(cx, |ws, cx| ws.run_ref_op(op, target, window, cx));
    }
}
