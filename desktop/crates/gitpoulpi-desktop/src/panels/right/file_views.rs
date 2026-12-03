//! The file lists' choices, remembered per repository (the terminal UI's `file_views`): Path or Tree for
//! the working changes and for a commit's files, the commit list's sort and "View all files". Kept in
//! `RepoState::file_views`, the same field the terminal UI reads, so both interfaces open the lists the
//! same way. Saved like the terminal UI does: what is live is compared with what was last saved when the
//! pane paints, and the file is written (off the render thread) only on a change, so no toggle has to
//! remember to save.

use std::path::Path;

use gitpoulpi_session::{FileViewState, RepoState};

use super::RightPanel;

/// The four choices as the pane holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileViews {
    /// Tree (`true`) or Path for the working-changes lists.
    pub status_tree: bool,
    /// Tree or Path for a commit's files.
    pub commit_tree: bool,
    /// A commit's files sorted A-Z (`false`: Z-A).
    pub sort_az: bool,
    pub view_all: bool,
}

impl Default for FileViews {
    /// The built-in defaults: the working tree as a Tree, a commit's handful of files as Paths, A-Z, only
    /// the changed files.
    fn default() -> Self {
        Self {
            status_tree: true,
            commit_tree: false,
            sort_az: true,
            view_all: false,
        }
    }
}

impl FileViews {
    fn from_state(state: &FileViewState) -> Self {
        let d = Self::default();
        Self {
            status_tree: state.status_tree.unwrap_or(d.status_tree),
            commit_tree: state.commit_tree.unwrap_or(d.commit_tree),
            sort_az: state.commit_sort_desc.map_or(d.sort_az, |desc| !desc),
            view_all: state.view_all_files.unwrap_or(d.view_all),
        }
    }

    fn to_state(self) -> FileViewState {
        FileViewState {
            status_tree: Some(self.status_tree),
            commit_tree: Some(self.commit_tree),
            commit_sort_desc: Some(!self.sort_az),
            view_all_files: Some(self.view_all),
        }
    }
}

/// What was saved for this repository (the defaults when nothing was).
pub fn load(repo_root: &Path) -> FileViews {
    load_at(&gitpoulpi_link::repo_state_path::repo_state_path(repo_root))
}

fn load_at(path: &Path) -> FileViews {
    FileViews::from_state(&RepoState::load(path).unwrap_or_default().file_views)
}

/// Load-modify-save: the file also holds folds, preferences and ref filters.
fn save_at(path: &Path, views: FileViews) {
    let mut state = RepoState::load(path).unwrap_or_default();
    state.file_views = views.to_state();
    let _ = state.save(path);
}

impl RightPanel {
    /// The choices in force now.
    pub fn file_views(&self) -> FileViews {
        FileViews {
            status_tree: self.status_tree,
            commit_tree: self.tree,
            sort_az: self.sort_az,
            view_all: self.view_all,
        }
    }

    /// Writes the choices in the background when they changed since the last write (called as the pane
    /// paints).
    pub(super) fn persist_file_views(&mut self) {
        let views = self.file_views();
        if views == self.saved_file_views {
            return;
        }
        self.saved_file_views = views;
        let path = gitpoulpi_link::repo_state_path::repo_state_path(&self.backend.repo_root());
        std::thread::spawn(move || save_at(&path, views));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repo_never_touched_gets_the_built_in_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load_at(&dir.path().join("state.toml")),
            FileViews::default()
        );
    }

    #[test]
    fn every_choice_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.toml");
        let views = FileViews {
            status_tree: false,
            commit_tree: true,
            sort_az: false,
            view_all: true,
        };
        save_at(&path, views);
        assert_eq!(load_at(&path), views);
    }
}
