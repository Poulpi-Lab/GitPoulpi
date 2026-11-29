//! Text that is not a translatable catalog string.
//!
//! Most of these are literals in the terminal UI as well: git syntax (`stash@{n}`), the WIP row's
//! placeholder, the sort glyphs, and a few sentences no catalog key words yet (an action not wired up
//! in this frontend, why a push has nowhere to go).

/// The WIP row's message cell (the terminal UI draws the same literal).
pub const WIP_PLACEHOLDER: &str = "// WIP";

/// How git names a stash: the label of a stash row and of a stash in the Refs sidebar.
pub fn stash_name(id: u32) -> String {
    format!("stash@{{{id}}}")
}

/// Sort toggle of the file list (the terminal UI's `SORT_LABEL`, without its padding).
pub fn sort_label(ascending: bool) -> &'static str {
    if ascending {
        "A\u{2193}Z"
    } else {
        "Z\u{2193}A"
    }
}

/// The link asked this window to come to the front (an agent's request); the desktop does not do that yet.
pub const NO_RAISE: &str = "this window cannot be raised on request yet";

/// Push with HEAD on no branch.
pub const PUSH_DETACHED: &str = "Nothing to push: HEAD is not on a branch";
/// Push in a repository without remotes.
pub const PUSH_NO_REMOTE: &str = "Nothing to push to: the repository has no remote";
/// Push of a branch without upstream when several remotes exist and none is `origin`.
pub const PUSH_CHOOSE_REMOTE: &str =
    "This branch has no upstream and the repository has several remotes: push it once from the terminal UI or the CLI to choose";

/// Status line after an action finished: `title` is the button's label.
pub fn finished(title: &str) -> String {
    format!("{title}: done")
}

/// Status line while `n` daemon jobs run.
pub fn jobs_running(n: usize) -> String {
    format!("{n} job(s) running")
}

/// The reason shown for a command the desktop app does not implement yet (palette row, disabled menu
/// item, status line).
pub const NOT_AVAILABLE_YET: &str = "Not available yet in the desktop app";

/// The status line's answer when `what` is run but not implemented yet.
pub fn not_available_yet(what: &str) -> String {
    if what.is_empty() {
        NOT_AVAILABLE_YET.to_string()
    } else {
        format!("{what} - {}", NOT_AVAILABLE_YET.to_lowercase())
    }
}

// Tabs and the Home tab.
/// A command of a repository was run while the Home tab is on screen.
pub const OPEN_A_REPOSITORY_FIRST: &str =
    "Open a repository tab first: this command acts on a repository";
/// Added to the question for closing a tab that has work running.
pub const CLOSE_BUSY: &str =
    "Work is running for it. Closing the tab only closes this window's view of the repository: what the daemon already runs for it continues.";

/// An editor prompt command ran while no unsaved-changes question is open.
pub const NO_EDITOR_PROMPT: &str = "No unsaved-changes question is open";

// Patches.
/// The Create patch form's labels and refusals.
pub const PATCH_FOLDER: &str = "Folder";
pub const PATCH_NAME: &str = "File name (without .patch)";
pub const PATCH_FILE: &str = "Patch file";
pub const PATCH_NO_FOLDER: &str = "That folder does not exist";
pub const PATCH_BAD_NAME: &str = "Give a file name without a folder in it";
pub const PATCH_NO_FILE: &str = "That patch file does not exist";

// Branch, tag and stash forms.
/// The check box of the New branch form.
pub const CHECKOUT_AFTER_CREATE: &str = "Check out the new branch";
/// The message field of the New tag form (a message makes the tag annotated).
pub const TAG_MESSAGE_OPTIONAL: &str = "Message (optional: a message makes it an annotated tag)";
/// The message field of an annotated tag.
pub const TAG_MESSAGE: &str = "Message";
/// The upstream field of the Set upstream form.
pub const UPSTREAM_LABEL: &str = "Upstream (a remote branch, for example origin/main)";
/// The line under the upstream field.
pub const UPSTREAM_EMPTY_UNSETS: &str = "Leave the field empty to remove the upstream.";
/// The message field of the Stash form.
pub const STASH_MESSAGE_LABEL: &str = "Message (optional)";
/// Show changes of a stash that holds none.
pub const STASH_EMPTY: &str = "This stash has no changes to show";
/// The name field of the forms.
pub const NAME_LABEL: &str = "Name";

// Worktrees, submodules, remotes, LFS and file commands.
/// The button that closes a read-only list.
pub const CLOSE: &str = "Close";
/// The pattern field of the LFS track and untrack forms.
pub const LFS_PATTERN_LABEL: &str = "Pattern (for example *.psd)";
/// A pattern typed in an LFS form that is empty.
pub const LFS_PATTERN_NEEDED: &str = "type a pattern, for example *.psd";
/// The folder field of the Create worktree form.
pub const FOLDER_LABEL: &str = "Folder";
/// The branch field of the Create worktree form.
pub const WORKTREE_BRANCH_LABEL: &str =
    "Worktree branch (a new name, an existing branch to check out, or empty)";
/// The check box of the Create worktree form.
pub const OPEN_WORKTREE_AFTER: &str = "Open the new worktree after creating it";
/// Why a remote command has no remote.
pub const NO_REMOTE_TO_ACT_ON: &str = "this repository has no remote";
/// The name field of the Add and Edit remote forms.
pub const REMOTE_NAME_LABEL: &str = "Name";
/// The fetch URL field.
pub const REMOTE_FETCH_URL_LABEL: &str = "Fetch URL";
/// The push URL field.
pub const REMOTE_PUSH_URL_LABEL: &str = "Push URL (empty: same as the fetch URL)";
/// A submodule command run on a row that is not a submodule.
pub const SELECT_SUBMODULE: &str = "select a submodule in the Refs pane first";
/// A worktree command run with no worktree selected.
pub const SELECT_WORKTREE: &str = "select a worktree in the Refs pane first";
/// A file command run with no file selected.
pub const SELECT_FILE: &str = "select a file in the working changes or in a commit's files first";
/// Why the file command needs a file on disk.
pub const FILE_NOT_ON_DISK: &str = "the file is not on disk";
/// Running an external program failed.
pub fn launch_failed(what: &str, why: &str) -> String {
    format!("could not start {what}: {why}")
}
/// Status line after an external program started.
pub fn launched(what: &str) -> String {
    format!("opened {what}")
}
/// The LFS menu's heading.
pub const LFS_MENU_TITLE: &str = "Git LFS";
/// The status line when LFS is not initialised in the repository.
pub const LFS_NOT_INITIALIZED: &str = "Git LFS is not initialized in this repository";
/// The first line of the LFS status dialog.
pub fn lfs_files_line(n: usize) -> String {
    format!("{n} file(s) stored with LFS")
}
/// One tracked pattern line of the LFS status.
pub fn lfs_pattern_line(pattern: &str, lockable: bool) -> String {
    if lockable {
        format!("{pattern} (lockable)")
    } else {
        pattern.to_string()
    }
}
/// The line of the file history view that names the file.
pub fn history_title(path: &str) -> String {
    format!("History of {path}")
}
/// The title of the file blame view.
pub fn blame_title(path: &str) -> String {
    format!("Blame of {path}")
}
/// Why the file has no history.
pub const NO_FILE_HISTORY: &str = "this file has no history yet";
/// The Open in submenu's heading on a worktree.
pub const OPEN_IN: &str = "Open in";
/// A worktree menu without a configured Open in entry.
pub const OPEN_IN_NONE: &str = "Open in (no entry yet)";

// Menu bar headings that have no catalog string.
pub const MENU_FILE: &str = "File";
pub const MENU_EDIT: &str = "Edit";
pub const MENU_VIEW: &str = "View";
pub const MENU_REPOSITORY: &str = "Repository";
pub const MENU_GIT: &str = "Git";
pub const MENU_TOOLS: &str = "Tools";

/// The pill cursor keys (`[` and `]`) on a commit that has no branch, tag or remote branch.
pub const NO_REFS_ON_COMMIT: &str = "This commit has no branch, tag or remote branch";

/// "View all files" on the working changes.
pub const VIEW_ALL_NEEDS_A_COMMIT: &str =
    "View all files lists the files of a commit: select one in the Log";

/// Said when a conversation is asked for while the merge view or the editor is open.
pub const CLOSE_THE_VIEW_FIRST: &str = "Close the merge view or the editor first";

// Hosting: the item view and the hosting sections.
/// The button that replies to a comment with its text quoted.
pub const ITEM_QUOTE: &str = "Quote";

/// Status line after an issue or a request was created on the host.
pub fn created(label: &str, url: &str) -> String {
    format!("created {label}: {url}")
}
// The built-in editor and the merge view.
/// The "changed on disk" question's destructive answer.
pub const OVERWRITE: &str = "Overwrite";
/// The editor's go-to-line button and its field.
pub const GO_TO_LINE: &str = "Go to line";
pub const GO_TO_LINE_PLACEHOLDER: &str = "Line number";
pub const GO_TO_LINE_INVALID: &str = "That is not a line number";
// The Radar.

// The review (desktop-only wording; every other text is the terminal UI's catalog).
/// The notes panel under a file's diff has nothing to step to.
pub const REVIEW_NO_NOTES: &str = "this file has no comment thread, pending comment or suggestion";
/// A suggestion of the draft becomes a pending comment.
pub const REVIEW_ACCEPT: &str = "Accept";
/// A suggestion of the draft is thrown away.
pub const REVIEW_DISMISS: &str = "Dismiss";
/// Send was asked while no composer is open.
pub const REVIEW_NO_COMPOSER: &str = "open a comment or Finish review first";

// Settings screen (desktop-only wording).
/// The button of an integration profile that checks its stored token again.
pub const INTEGRATION_CHECK: &str = "Check";

/// The field of the form that rebinds a shortcut.
pub const KEYBINDING_FIELD: &str = "Keys (several separated by commas)";
/// Second line of the "reset all keybindings" question (the terminal UI names tui.toml here).
pub const KEYBINDINGS_RESET_FILE: &str = "The [keybindings] table is removed from desktop.toml.";

// Conversation and Kanban board (desktop-only wording).
/// The conversation bar's button that lists the metadata fields (assignees, reviewers, labels, milestone).
pub const ITEM_EDIT_METADATA: &str = "Edit...";

/// Texts of the history commands (reword, rebase, split, rewrite) that no catalog key words.
pub mod history {
    /// A `split.*` key with no split editor open.
    pub const NO_SPLIT_OPEN: &str = "Open the split editor first: Split Selected Commit";
    /// A `rewrite.*` key with no workbench open.
    pub const NO_REWRITE_OPEN: &str = "Open the history rewrite workbench first: Rewrite History";
    /// A `rebase.*` key with no interactive rebase popup open.
    pub const NO_REBASE_OPEN: &str =
        "Open the interactive rebase first: Interactively Rebase from Selected Commit";
    /// `rewrite.host_howto` when no host can be named for the repository.
    pub const NO_HOST: &str =
        "No host can be named for this repository: it has no remote on a known host";
    /// The purge screen asked while a preview or an apply runs.
    pub const PURGE_BUSY: &str = "Wait for the preview or the apply to finish first";
    /// The tools check found every tool the enabled rules need.
    pub const TOOLS_OK: &str = "Every tool the rules need is installed";
    /// A recipe that extracts a subdirectory into a new repository.
    pub const EXTRACT_NOT_HERE: &str =
        "Extracting a subdirectory into a new repository is not available in the desktop app yet";
}

/// Desktop-only labels of the File History, File View, Blame and image views.
pub mod file_views {
    /// The Blame header button that shows or hides the detail card of the cursor line's hunk.
    pub const CARD: &str = "Details";
    /// The annotation of lines that are not saved in history yet.
    pub const NOT_COMMITTED: &str = "Not committed yet";
    /// Header button of the History: the file's diff, file or blame of the selected commit.
    pub const MODE_DIFF: &str = "Diff";
    pub const MODE_FILE: &str = "File";
    pub const MODE_BLAME: &str = "Blame";
    /// Header button of the History: compare the selected commit with the working tree.
    pub const COMPARE_WORKTREE: &str = "Working tree";
    /// Button of the History row menu and header: the working tree gets the selected version.
    pub const RESTORE: &str = "Restore";
    /// Image view header buttons.
    pub const FIT: &str = "Fit";
    pub const ACTUAL: &str = "1:1";
    pub const ZOOM_IN: &str = "+";
    pub const ZOOM_OUT: &str = "-";
    pub const OPEN_DEFAULT: &str = "Open in default app";
    pub const EDIT_IN: &str = "Edit in...";
    /// The size line of an image view's pane.
    pub fn zoom_percent(scale: f32) -> String {
        format!("{}%", (scale * 100.0).round() as i64)
    }
    /// Image view: the picture could not be shown and why.
    pub const NOT_SHOWN: &str = "No picture to show";
    /// An image of a format the desktop cannot draw (TIFF, AVIF, HEIC): the card says so.
    pub const CANNOT_DRAW: &str = "This format is recognised but not drawn.";
    /// Status line: the picture's temporary copy for an editor.
    pub fn temp_copy(name: &str, rev: &str) -> String {
        format!("opened a copy of {name} at {rev}: changes will not touch the repository")
    }
}

// The About window and the keys that size panes (`info.rs`, `commands/nav_ops.rs`).
/// The About window's one-line description.
pub const ABOUT_TAGLINE: &str =
    "A lightweight Git client for people who prefer a desktop environment.";
/// The footer of the About window.
pub const INFO_HINT: &str = "1-3 or Enter: choose   Esc: close";

// The diff's whole-file layout, minimap and encodings (`panels/diff/source.rs`, `commands/diff_ops.rs`).
/// A comparison or a diff whose sides the pane does not know cannot be read in another encoding.
pub const DIFF_SIDES_UNKNOWN: &str =
    "This diff cannot be read in another encoding: its two sides are not known here";
/// `r` on a file that is not a Git LFS pointer.
pub const DIFF_NOT_LFS: &str = "This file is not a Git LFS pointer";
/// The status line after `Shift+H`.
pub const DIFF_WHOLE_FILE: &str = "Diff: the whole file";
pub const DIFF_HUNKS_ONLY: &str = "Diff: only the hunks";

// The Log's columns (`panels/log/cols_ops.rs`) and its author filter.
/// A column the desktop does not draw (the terminal UI's per-commit change counts).
pub const COLUMN_NOT_DRAWN: &str =
    "The desktop app does not draw this column: it needs a statistic the Log does not fetch yet";

/// The status line after a column was shown or hidden.
pub fn column_shown(column: &str, shown: bool) -> String {
    if shown {
        format!("{column} column shown")
    } else {
        format!("{column} column hidden")
    }
}

/// `[` / `]` on a picked column: its width, in pixels.
pub fn column_width_px(column: &str, px: f32) -> String {
    format!("{column} width: {} px", px.round() as u32)
}

/// Status line after the commit column was resized: its width in logical pixels.
pub fn commit_column_width(px: f32) -> String {
    format!(
        "{}: {} px wide",
        gitpoulpi_i18n::msg::commit_column::TITLE.get(),
        px.round() as i64
    )
}

/// A column fitted to what it holds.
pub fn column_fitted(column: &str, px: f32) -> String {
    format!("{column} fitted to its content: {} px", px.round() as u32)
}

/// The AI commands (`crate::ai`): the few lines no catalog key words.
pub mod ai {
    /// The result popup's Copy answer.
    pub const COPY: &str = "Copy";
    /// The result popup's Close answer.
    pub const CLOSE: &str = "Close";
    /// The status line after the result was copied.
    pub const COPIED: &str = "Copied the AI result";
    /// A command of the AI that needs the Log's selection.
    pub const SELECT_COMMIT: &str = "Select a commit in the Log first";
    /// The conflict of the merge view the AI was asked about is not there any more.
    pub const CONFLICT_GONE: &str = "that conflict is not in the merge view any more";
    /// The AI request was stopped by the user (the status line).
    pub const CANCELED: &str = "AI request canceled";
    /// The stash form's AI button.
    pub const STASH_BUTTON: &str = "AI message (Ctrl+G)";
    /// The commit form's AI buttons.
    pub const MESSAGE_BUTTON: &str = "\u{2726} AI message";
    pub const COMPOSE_BUTTON: &str = "\u{2726} Split into commits";
    /// Nothing is waiting for an AI result copy.
    pub const NO_RESULT: &str = "There is no AI result to copy";
    /// The form of a drafting request: the button that shows exactly what would be sent.
    pub const REVIEW_SENT_BUTTON: &str = "Review what is sent...";
    /// The workbench's button that drafts rules (the sparkle first).
    pub const RULES_BUTTON: &str = "\u{2726} Create Rules with AI...";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stash_name_uses_git_syntax() {
        assert_eq!(stash_name(2), "stash@{2}");
    }

    #[test]
    fn the_status_line_names_the_command() {
        assert_eq!(
            not_available_yet("Git: Fetch"),
            "Git: Fetch - not available yet in the desktop app"
        );
        assert_eq!(not_available_yet(""), NOT_AVAILABLE_YET);
    }

    #[test]
    fn sort_label_flips() {
        assert_eq!(sort_label(true), "A\u{2193}Z");
        assert_eq!(sort_label(false), "Z\u{2193}A");
    }
}
