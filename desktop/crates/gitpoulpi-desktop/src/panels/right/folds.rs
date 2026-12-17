//! What the working-changes lists have folded, remembered per repository: the folders of the two trees
//! (`status::fold_key`s) and the lists folded to their title, kept in `RepoState::folds` beside what the
//! terminal UI keeps there, so both interfaces open the same way. The file is written off the render
//! thread, only when something was folded.

use std::collections::HashSet;
use std::path::Path;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_session::RepoState;

use super::RightPanel;

/// Most collapsed folder paths kept; beyond it the longest-collapsed ones are forgotten.
const MAX_FOLDS: usize = 500;

fn section_key(section: StatusSection) -> &'static str {
    match section {
        StatusSection::Unstaged => "unstaged",
        StatusSection::Staged => "staged",
    }
}

/// The stored list for a live set: what is still folded keeps its place in `prev`, newly folded ones go last
/// (sorted, for a stable file), the oldest beyond [`MAX_FOLDS`] are dropped.
fn merge_lru(prev: &[String], live: &HashSet<String>) -> Vec<String> {
    let mut out: Vec<String> = prev.iter().filter(|p| live.contains(*p)).cloned().collect();
    let have: HashSet<String> = out.iter().cloned().collect();
    let mut added: Vec<String> = live
        .iter()
        .filter(|p| !have.contains(*p))
        .cloned()
        .collect();
    added.sort();
    out.extend(added);
    if out.len() > MAX_FOLDS {
        out.drain(..out.len() - MAX_FOLDS);
    }
    out
}

/// What was saved for the repository: the folded folders and the folded lists.
pub fn load(repo_root: &Path) -> (HashSet<String>, HashSet<StatusSection>) {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo_root);
    let folds = RepoState::load(&path).unwrap_or_default().folds;
    let sections = [StatusSection::Unstaged, StatusSection::Staged]
        .into_iter()
        .filter(|s| folds.status_sections.iter().any(|k| k == section_key(*s)))
        .collect();
    (folds.status_folders.into_iter().collect(), sections)
}

impl RightPanel {
    /// Writes the folds now in force, in the background.
    pub(super) fn persist_folds(&self) {
        let root = self.backend.repo_root();
        let (folders, sections) = (self.collapsed.clone(), self.collapsed_sections.clone());
        std::thread::spawn(move || {
            let path = gitpoulpi_link::repo_state_path::repo_state_path(&root);
            let mut state = RepoState::load(&path).unwrap_or_default();
            state.folds.status_folders = merge_lru(&state.folds.status_folders, &folders);
            let mut keys: Vec<String> = sections
                .iter()
                .map(|s| section_key(*s).to_string())
                .collect();
            keys.sort();
            state.folds.status_sections = keys;
            if state.folds.status_folders.is_empty() && state.folds.status_sections.is_empty() {
                // Nothing folded and nothing stored: do not create a file for it.
                if !path.exists() {
                    return;
                }
            }
            let _ = state.save(&path);
        });
    }
}
