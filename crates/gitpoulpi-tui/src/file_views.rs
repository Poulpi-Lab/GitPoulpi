//! The right pane's file-list choices, remembered per repository: Path or
//! Tree for the working changes and for a commit's files, the commit list's
//! sort direction and "View all files".
//!
//! Stored in `RepoState::file_views` beside the folds (`fold_state`), and
//! written the same way: the window tick compares what is live with what
//! was last saved and writes only on a change, so no toggle site has to
//! remember to save.

use crate::status_pane::FileListMode;
use gitpoulpi_session::{FileViewState, RepoState};
use std::path::Path;

/// The four choices as the window holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileViews {
    pub(crate) status_mode: FileListMode,
    pub(crate) commit_mode: FileListMode,
    pub(crate) commit_sort_desc: bool,
    pub(crate) view_all_files: bool,
}

impl Default for FileViews {
    /// The built-in defaults: the working tree as a Tree, a commit's
    /// handful of files as Paths, A-Z, only the changed files.
    fn default() -> Self {
        Self {
            status_mode: FileListMode::Tree,
            commit_mode: FileListMode::Path,
            commit_sort_desc: false,
            view_all_files: false,
        }
    }
}

fn mode(tree: Option<bool>, default: FileListMode) -> FileListMode {
    match tree {
        Some(true) => FileListMode::Tree,
        Some(false) => FileListMode::Path,
        None => default,
    }
}

impl FileViews {
    fn from_state(state: &FileViewState) -> Self {
        let d = Self::default();
        Self {
            status_mode: mode(state.status_tree, d.status_mode),
            commit_mode: mode(state.commit_tree, d.commit_mode),
            commit_sort_desc: state.commit_sort_desc.unwrap_or(d.commit_sort_desc),
            view_all_files: state.view_all_files.unwrap_or(d.view_all_files),
        }
    }

    fn to_state(self) -> FileViewState {
        FileViewState {
            status_tree: Some(self.status_mode == FileListMode::Tree),
            commit_tree: Some(self.commit_mode == FileListMode::Tree),
            commit_sort_desc: Some(self.commit_sort_desc),
            view_all_files: Some(self.view_all_files),
        }
    }
}

/// What was saved for this repository (the defaults when nothing was).
pub(crate) fn load(repo_root: &Path) -> FileViews {
    let state = RepoState::load(&crate::fold_state::state_path(repo_root)).unwrap_or_default();
    FileViews::from_state(&state.file_views)
}

/// Load-modify-save: the file also holds folds, preferences and ref filters.
pub(crate) fn save(repo_root: &Path, views: FileViews) {
    let path = crate::fold_state::state_path(repo_root);
    let mut state = RepoState::load(&path).unwrap_or_default();
    state.file_views = views.to_state();
    let _ = state.save(&path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repo_never_touched_gets_the_built_in_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), FileViews::default());
    }

    #[test]
    fn every_choice_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let views = FileViews {
            status_mode: FileListMode::Path,
            commit_mode: FileListMode::Tree,
            commit_sort_desc: true,
            view_all_files: true,
        };
        save(dir.path(), views);
        assert_eq!(load(dir.path()), views);
    }
}
