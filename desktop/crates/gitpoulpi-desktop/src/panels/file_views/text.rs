//! Text of the file views that no catalog key words (desktop-only labels).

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
/// The History's list is hidden behind this strip, which brings it back.
pub const SHOW_LIST: &str = "Show the list";
/// Status line after the History's Restore: `{file}` was checked out of `{commit}`.
pub fn restored(file: &str, commit: &str) -> String {
    format!("restored {file} from {commit}")
}
/// A History row with a range selected cannot be restored.
pub const RESTORE_ONE: &str = "select one commit to restore";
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
