//! The Kanban board's entry from the ISSUES section: what the board opens on (the linked source, the
//! profiles and the repository's saved status labels) and the effect that opens it. The view is
//! `panels::board`. Restated from the terminal UI's `hosting_ui::board`.

use std::path::PathBuf;

use gitpoulpi_config::Integration;
use gitpoulpi_i18n::msg;

use super::act::Effect;
use super::forms::IssueSeed;
use super::state::HostingUi;

/// What the board opens on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardTarget {
    /// The provider profile, and the project (an absolute folder for a local source): also what the New
    /// issue form opens with.
    pub seed: IssueSeed,
    /// Every configured profile (the token source reads them all).
    pub all: Vec<Integration>,
    /// The ISSUES section's extra query (Jira JQL, Azure WIQL, Trello lists).
    pub query: Option<String>,
    /// The repository the work tree belongs to (the saved label set lives in its state file).
    pub repo_root: PathBuf,
    /// The labels that are the columns of a host board, in order.
    pub labels: Vec<String>,
}

impl BoardTarget {
    /// What the title and the info line call the source: the project, or for a notes folder its last two
    /// path components.
    pub fn project_label(&self) -> String {
        if self.seed.integration.kind.capabilities().local_folder {
            let parts: Vec<String> = std::path::Path::new(&self.seed.project)
                .components()
                .filter_map(|c| match c {
                    std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            let from = parts.len().saturating_sub(2);
            parts[from..].join("/")
        } else {
            self.seed.project.clone()
        }
    }

    pub fn local(&self) -> bool {
        self.seed.integration.kind.capabilities().local_folder
    }
}

impl HostingUi {
    /// What the board opens on, `None` while the section is unlinked.
    pub fn board_target(&self) -> Option<BoardTarget> {
        let seed = self.issue_seed()?;
        let query = self
            .issues_source()
            .and_then(|s| s.filter.clone())
            .filter(|f| !f.trim().is_empty());
        let labels = gitpoulpi_session::RepoState::load(
            &gitpoulpi_link::repo_state_path::repo_state_path(self.repo_root()),
        )
        .map(|s| s.board_labels)
        .unwrap_or_default();
        Some(BoardTarget {
            all: seed.all.clone(),
            seed,
            query,
            repo_root: self.repo_root().to_path_buf(),
            labels,
        })
    }

    /// The effect of "open the board".
    pub fn board_effect(&self) -> Effect {
        match self.board_target() {
            Some(target) => Effect::Board(Box::new(target)),
            None => Effect::Message(msg::hosting_ui::ISSUES_PICK_BOTH.get().to_string()),
        }
    }
}
