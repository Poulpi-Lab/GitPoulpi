//! Coming back to a review in progress: the marker of the review a window ended with, shared by the
//! terminal UI and the desktop.
//!
//! A review is **in progress** while its view is open: not closed by the reviewer, not submitted, not
//! replaced. When a window ends with such a view open, the view's place is written as a
//! [`ReviewResume`] next to the pending comments (the repository's state file, or `remote-reviews.toml`
//! for an API review). The window that shows the repository again reopens the request through the normal
//! entry point and puts the page, the file and the scroll back once the data has loaded. Closing or
//! submitting the review clears the marker.

use std::path::Path;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_session::{RemoteReviews, RepoState, ResumePos, ReviewResume};

use crate::repo_state_path::repo_state_path;
use crate::review_model::{DraftStore, ReviewTarget};

/// How long a reopened review waits for the request list (the sidebar's PULL REQUESTS, read from the host)
/// before it is given up. The marker stays: the next start tries again.
pub const WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The page's word in the marker file.
pub fn tab_word(tab: Tab) -> &'static str {
    match tab {
        Tab::Overview => "overview",
        Tab::Files => "files",
        Tab::Commits => "commits",
    }
}

/// Reads [`tab_word`] back; an unknown word is the Overview.
pub fn tab_of(word: &str) -> Tab {
    match word {
        "files" => Tab::Files,
        "commits" => Tab::Commits,
        _ => Tab::Overview,
    }
}

/// The resumable marker of a request, as the marker files hold it.
pub fn mark_of(integration: &str, project: &str, number: u64, pos: ResumePos) -> ReviewResume {
    ReviewResume {
        integration: integration.to_string(),
        project: project.to_string(),
        number,
        pos,
        ..Default::default()
    }
}

/// The marker of `target` at `pos`, with what the Radar needs to reopen it without the list.
pub fn mark_for(target: &ReviewTarget, pos: ResumePos) -> ReviewResume {
    ReviewResume {
        label: target.iid_label.clone(),
        title: target.title.clone(),
        web_url: target.web_url.clone(),
        source_branch: target.source_branch.clone(),
        target_branch: target.target_branch.clone(),
        ..mark_of(&target.integration.id, &target.project, target.number, pos)
    }
}

/// A repository's marker: `repo-state.toml`.
pub fn repo_mark(root: &Path) -> Option<ReviewResume> {
    RepoState::load(&repo_state_path(root))
        .ok()
        .and_then(|s| s.open_review)
}

/// Clears a repository's marker (the review was closed or finished).
pub fn clear_repo_mark(root: &Path) {
    let path = repo_state_path(root);
    if let Ok(mut state) = RepoState::load(&path) {
        if state.open_review.take().is_some() {
            let _ = state.save(&path);
        }
    }
}

/// The API review's marker in `<config dir>/remote-reviews.toml`.
pub fn api_mark(config_dir: &Path) -> Option<ReviewResume> {
    RemoteReviews::load(&RemoteReviews::file_in(config_dir)).open_review
}

pub fn clear_api_mark(config_dir: &Path) {
    let path = RemoteReviews::file_in(config_dir);
    let mut file = RemoteReviews::load(&path);
    if file.open_review.take().is_some() {
        let _ = file.save(&path);
    }
}

/// Writes `mark` where `store` keeps the review's pending comments.
pub fn save(store: &DraftStore, mark: ReviewResume) {
    match store {
        DraftStore::Repo(root) => {
            let path = repo_state_path(root);
            let mut state = RepoState::load(&path).unwrap_or_default();
            state.open_review = Some(mark);
            let _ = state.save(&path);
        }
        DraftStore::Remote(Some(path)) => {
            let mut file = RemoteReviews::load(path);
            file.open_review = Some(mark);
            let _ = file.save(path);
        }
        DraftStore::Remote(None) => {}
    }
}

/// The review is over (closed, submitted, gone): nothing to reopen.
pub fn forget(store: &DraftStore) {
    match store {
        DraftStore::Repo(root) => clear_repo_mark(root),
        DraftStore::Remote(Some(path)) => {
            let mut file = RemoteReviews::load(path);
            if file.open_review.take().is_some() {
                let _ = file.save(path);
            }
        }
        DraftStore::Remote(None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_words_round_trip_and_an_unknown_one_is_the_overview() {
        for tab in [Tab::Overview, Tab::Files, Tab::Commits] {
            assert_eq!(tab_of(tab_word(tab)), tab);
        }
        assert_eq!(tab_of("nonsense"), Tab::Overview);
    }

    #[test]
    fn a_marker_is_kept_and_cleared_in_the_repository_state_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = repo_state_path(root);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        save(
            &DraftStore::Repo(root.to_path_buf()),
            mark_of("p", "o/r", 7, ResumePos::default()),
        );
        assert_eq!(repo_mark(root).map(|m| m.number), Some(7));
        forget(&DraftStore::Repo(root.to_path_buf()));
        assert_eq!(repo_mark(root), None);
    }
}
