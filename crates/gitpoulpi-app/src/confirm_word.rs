//! The word on the confirming button of a question that asks before an action: one vocabulary for the
//! terminal UI's `ConfirmAction::label` and the desktop's confirmation boxes, so both say the same verb for
//! the same action (Discard for uncommitted changes, Abort for an operation in progress, Delete only where
//! something is really deleted) and cannot drift apart.

use gitpoulpi_i18n::{msg, M};

/// What a confirmation confirms, as far as its button's word goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfirmWord {
    /// A force push (of a branch, of a group, of a tag).
    ForcePush,
    /// Abort a grouped push part way.
    GroupAbort,
    /// Remove a remote, or a stale `index.lock`.
    Remove,
    /// Throw away uncommitted changes (a file, paths, a hunk, lines).
    Discard,
    /// A hard reset.
    Reset,
    /// Revert a commit.
    Revert,
    /// Restore files (from a commit or from the reflog safety net).
    Restore,
    /// Abort a rebase, a merge, a cherry-pick, a revert or an `am`.
    Abort,
    /// Skip the step an operation stopped on.
    Skip,
    /// Drop a stash.
    StashDrop,
    /// Drop the automatic stash of an operation.
    AutoStashDrop,
    /// Force an LFS unlock.
    LfsUnlock,
    /// Delete a branch, a tag, a remote ref, a file or files, a workspace.
    Delete,
    CloseTab,
    CloseTabs,
    CreateBranch,
    OpenInstallPage,
    UndoAnyway,
    RedoAnyway,
    StartOver,
    /// Keep the pending auto-stash as an ordinary stash.
    KeepAsStash,
    /// Forget an undo entry.
    Forget,
    /// Write the profile's identity into the repository.
    WriteIdentity,
    MoveTag,
    Retry,
}

impl ConfirmWord {
    /// The catalogue message of the word.
    pub fn message(self) -> M {
        use msg::confirm_button as b;
        match self {
            ConfirmWord::ForcePush => b::FORCE_PUSH,
            ConfirmWord::GroupAbort => msg::push_group::STRIP_ABORT,
            ConfirmWord::Remove => b::REMOVE,
            ConfirmWord::Discard => b::DISCARD,
            ConfirmWord::Reset => b::RESET,
            ConfirmWord::Revert => msg::undo_label::REVERT_PLAIN,
            ConfirmWord::Restore => msg::undo_safety::CONFIRM_RESTORE,
            ConfirmWord::Abort => msg::merge::BANNER_ABORT,
            ConfirmWord::Skip => msg::rebase_banner::SKIP,
            ConfirmWord::StashDrop => msg::menu_ref::STASH_DROP,
            ConfirmWord::AutoStashDrop => msg::autostash::DROP,
            ConfirmWord::LfsUnlock => msg::status_pane::FA_LFS_UNLOCK,
            ConfirmWord::Delete => b::DELETE,
            ConfirmWord::CloseTab => b::CLOSE_TAB,
            ConfirmWord::CloseTabs => b::CLOSE_TABS,
            ConfirmWord::CreateBranch => b::CREATE_BRANCH,
            ConfirmWord::OpenInstallPage => b::OPEN_INSTALL_PAGE,
            ConfirmWord::UndoAnyway => b::UNDO_ANYWAY,
            ConfirmWord::RedoAnyway => b::REDO_ANYWAY,
            ConfirmWord::StartOver => b::START_OVER,
            ConfirmWord::KeepAsStash => msg::autostash::KEEP,
            ConfirmWord::Forget => msg::undo_journal::FORGET_BUTTON,
            ConfirmWord::WriteIdentity => msg::profile_bar::WRITE_BUTTON,
            ConfirmWord::MoveTag => b::MOVE_TAG,
            ConfirmWord::Retry => msg::git_error::ACTION_RETRY,
        }
    }

    /// The word, in the current language.
    pub fn get(self) -> &'static str {
        self.message().get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirm_button_says_what_the_action_does() {
        assert_eq!(ConfirmWord::Discard.get(), "Discard");
        assert_eq!(ConfirmWord::Abort.get(), "Abort");
        assert_eq!(ConfirmWord::Skip.get(), "Skip");
        assert_eq!(ConfirmWord::Remove.get(), "Remove");
        assert_eq!(ConfirmWord::Reset.get(), "Reset");
        assert_eq!(ConfirmWord::Delete.get(), "Delete");
    }
}
