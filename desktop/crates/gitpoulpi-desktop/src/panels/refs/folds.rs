//! Which left-pane sections are folded to their header, remembered per repository: the stable titles in
//! `RepoState::folds.sidebar_sections` (the repository's state file), the very list the terminal UI keeps
//! there (`fold_state.rs`), so both interfaces open a repository with the same sections folded and a
//! restart keeps them. The Refs sections and the PULL REQUESTS / ISSUES lists share the one list. A
//! maximized section is a view mode and is never saved: the folds it parked are.
//!
//! Written by change detection from the pane's render (one comparison per frame), off the UI thread, only
//! when the folds changed, so no fold site has to remember to save.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_session::RepoState;
use gpui_kit::AppContext as _;

/// The sections folded in the repository at `root`, as last saved (unknown titles are dropped).
pub fn load(root: &Path) -> HashSet<SidebarSection> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(root);
    let titles = RepoState::load(&path)
        .unwrap_or_default()
        .folds
        .sidebar_sections;
    SidebarSection::ORDER
        .into_iter()
        .filter(|s| titles.iter().any(|t| t == s.title()))
        .collect()
}

/// The stored, sorted form of a set of folded sections.
pub fn titles(folded: &HashSet<SidebarSection>) -> Vec<String> {
    let mut out: Vec<String> = folded.iter().map(|s| s.title().to_string()).collect();
    out.sort();
    out
}

/// Held while the Refs pane rewrites the repository's state file (the folds here, the section order in
/// `order.rs`), so two background writes never read and write it over each other.
pub(super) static STATE_WRITE: Mutex<()> = Mutex::new(());

/// Writes the folds when they change. The newest value always wins: each write takes what is pending under
/// the lock, so two writes finishing out of order still leave the latest on disk.
pub(super) struct Saver {
    root: PathBuf,
    saved: Vec<String>,
    pending: Arc<Mutex<Option<Vec<String>>>>,
}

impl Saver {
    /// `saved` is what the file holds now (nothing is written until it changes).
    pub(super) fn new(root: PathBuf, saved: &HashSet<SidebarSection>) -> Self {
        Self {
            root,
            saved: titles(saved),
            pending: Arc::default(),
        }
    }

    /// Writes `now` in the background when it differs from what was last written.
    pub(super) fn sync(&mut self, now: Vec<String>, cx: &mut gpui_kit::App) {
        if now == self.saved {
            return;
        }
        self.saved = now.clone();
        if let Ok(mut p) = self.pending.lock() {
            *p = Some(now);
        }
        let (root, pending) = (self.root.clone(), self.pending.clone());
        cx.background_spawn(async move {
            let _guard = STATE_WRITE.lock();
            let Ok(mut p) = pending.lock() else { return };
            let Some(titles) = p.take() else { return };
            let path = gitpoulpi_link::repo_state_path::repo_state_path(&root);
            let mut state = RepoState::load(&path).unwrap_or_default();
            if state.folds.sidebar_sections == titles {
                return;
            }
            state.folds.sidebar_sections = titles;
            let _ = state.save(&path);
        })
        .detach();
    }
}

impl super::RefsPanel {
    /// The sections folded by the user now, the hosting lists' included; while a section is maximized, the
    /// folds it parked.
    pub(super) fn folded_sections(&self, cx: &gpui_kit::App) -> HashSet<SidebarSection> {
        let (refs, hosting) = match &self.maximized {
            Some(m) => {
                let (refs, hosting) = m.parked();
                (refs.clone(), hosting.clone())
            }
            None => (self.closed.clone(), self.hosting.read(cx).closed_sections()),
        };
        refs.into_iter()
            .map(|k| k.section())
            .chain(crate::panels::hosting::sections_of(&hosting))
            .collect()
    }

    /// Saves the folds when they changed (from the render).
    pub(super) fn save_folds(&mut self, cx: &mut gpui_kit::App) {
        let now = titles(&self.folded_sections(cx));
        self.fold_saver.sync(now, cx);
    }

    /// Whether `kind` is folded to its header.
    pub fn is_section_folded(&self, kind: super::model::Kind) -> bool {
        self.closed.contains(&kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_the_stable_names_sorted() {
        let set: HashSet<SidebarSection> = [SidebarSection::Tags, SidebarSection::Issues].into();
        assert_eq!(titles(&set), vec!["ISSUES".to_string(), "TAGS".to_string()]);
    }
}
