//! The views that look at one file: the File History split view, the File View and Blame, and the image
//! view. Each is a panel in the centre of the window (`app/workspace/file_views.rs` opens, routes and
//! closes them); the commands are `commands/view_ops.rs`.
//!
//! | File          | Role |
//! |---------------|------|
//! | `history.rs`  | the commits that touched a file (follows renames), the diff, file or blame of the selection, on `gitpoulpi_link::history_model` |
//! | `insight.rs`  | the File View and Blame: lines, syntax colours, the annotation column |
//! | `insight_select.rs` | the File View and Blame's text selection and copy |
//! | `blame.rs`    | the Blame state: runs with their age heat, author colours, hunk navigation |
//! | `image.rs`    | the picture of a file or the before / after of an image diff, zoom and scroll on `gitpoulpi_app::image_view` |
//! | `text.rs`     | the strings no catalog key words |
//! | `look.rs`     | colours and small helpers the views share |

pub mod agent;
pub mod avatars;
pub mod blame;
pub mod history;
mod history_paint;
pub mod image;
pub mod image_edit;
mod image_paint;
pub mod insight;
mod insight_paint;
mod insight_select;
pub mod look;

use std::path::PathBuf;

use gitpoulpi_core::domain::Oid;

/// What the views ask of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewEvent {
    /// Leave the view.
    Close,
    /// Esc: leave the view and the diff under it for the graph (the column keeps its pick).
    LeaveToGraph,
    /// A line for the status line.
    Say(String),
    /// Select this commit in the Log and leave the view.
    ShowInLog(Oid),
    /// The commit's diff of this file (the Log selects the commit, then the diff opens: the pending wish).
    ShowDiff { commit: Oid, path: PathBuf },
    /// The file's history walking from `at`.
    OpenHistory { path: PathBuf, at: Oid },
    /// The built-in editor on the working copy.
    Edit(PathBuf),
    /// Check the file out of this commit into the working tree.
    Restore { commit: Oid, path: PathBuf },
    /// Blame the file again at this revision and path (the commit's parent).
    BlameAt { at: Oid, path: PathBuf },
}

/// Key contexts of the panels (they start with `Gp`, so the key interceptor reads them as panels' own).
pub const HISTORY_CONTEXT: &str = "GpHistory";
pub const INSIGHT_CONTEXT: &str = "GpFileInsight";
pub const IMAGE_CONTEXT: &str = "GpImage";

/// What the palette's availability needs from the open file views.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileViewFacts {
    /// Some file view (history, file, blame or image) is in the centre.
    pub open: bool,
    pub history: bool,
    pub blame: bool,
    pub image: bool,
    pub image_diff: bool,
}
