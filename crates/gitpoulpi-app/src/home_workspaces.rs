//! The Home Workspaces page's model: the workspaces as rows, the selection,
//! the expanded set and what a row asks for (`WsAction`). A frontend loads the
//! entries from `gitpoulpi_link::workspaces_store`, paints the rows of
//! [`WorkspacesPage::rows`] and carries out the returned [`WsAction`].

use std::collections::HashSet;
use std::path::PathBuf;

/// What the management window shows: the Home list, or (while the
/// Workspaces tab is selected) the Workspaces view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomePage {
    Repositories,
    Workspaces,
}

/// One repository of a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsRepo {
    pub path: PathBuf,
    pub name: String,
    /// The folder is there and is a repository.
    pub present: bool,
    /// The recorded `origin` URL, what Clone uses.
    pub remote: Option<String>,
}

/// One workspace, as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsEntry {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub description: String,
    /// The default profile's name, when it names an existing profile.
    pub profile: Option<String>,
    pub repos: Vec<WsRepo>,
}

impl WsEntry {
    pub fn missing(&self) -> impl Iterator<Item = &WsRepo> {
        self.repos.iter().filter(|r| !r.present)
    }
}

/// One row of the page, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsRow {
    /// Indexes [`WorkspacesPage::entries`].
    Workspace(usize),
    Repo {
        ws: usize,
        repo: usize,
    },
    /// An expanded workspace with no repository.
    Empty(usize),
}

/// Where a click landed on the page. Row indices index [`WorkspacesPage::rows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsHit {
    New,
    FromTabs,
    Row(usize),
    Open(usize),
    Edit(usize),
    Menu(usize),
    /// A missing repository's Locate...
    Locate(usize),
    Clone(usize),
    Remove(usize),
}

/// What the Home page asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsAction {
    /// Make the workspace active and show its tabs.
    Open(String),
    New,
    /// New workspace pre-filled with the open tabs.
    FromTabs,
    Edit(String),
    /// Asks first; never touches the repositories.
    Delete(String),
    FetchAll(String),
    PullAll(String),
    /// Clone every missing repository that has a recorded remote.
    CloneMissing(String),
    /// Open (or focus) the repository as a tab.
    OpenRepo(PathBuf),
    Locate {
        id: String,
        path: PathBuf,
    },
    CloneRepo {
        id: String,
        path: PathBuf,
    },
    RemoveRepo {
        id: String,
        path: PathBuf,
    },
    /// The row's menu, hung under the pointer or the selected row.
    Menu {
        id: String,
        repo: Option<PathBuf>,
    },
}

/// The page's state.
#[derive(Debug, Clone, Default)]
pub struct WorkspacesPage {
    pub entries: Vec<WsEntry>,
    /// The window's active workspace id.
    pub active: Option<String>,
    /// Ids of the expanded workspaces.
    pub expanded: HashSet<String>,
    pub selected: usize,
    pub scroll: usize,
    /// Whether the next paint scrolls to keep the selection in view.
    pub follow: bool,
    /// Rows the last paint had room for, for paging.
    pub list_height: usize,
    /// What a walk over a workspace is doing right now ("fetching Acme: 2
    /// of 5..."), shown on the footer line until it ends.
    pub progress: Option<String>,
    /// `workspace_ui::apply::epoch()` the entries were loaded at.
    pub epoch: u64,
}

impl WorkspacesPage {
    pub fn set_entries(&mut self, entries: Vec<WsEntry>, active: Option<String>) {
        let was = self.selected_key();
        self.entries = entries;
        self.active = active;
        self.expanded
            .retain(|id| self.entries.iter().any(|e| e.id == *id));
        if let Some(key) = was {
            if let Some(i) = self.rows().iter().position(|r| self.key_of(*r) == key) {
                self.selected = i;
            }
        }
        self.clamp();
    }

    pub fn key_of(&self, row: WsRow) -> (String, Option<PathBuf>) {
        match row {
            WsRow::Workspace(i) | WsRow::Empty(i) => (self.entries[i].id.clone(), None),
            WsRow::Repo { ws, repo } => (
                self.entries[ws].id.clone(),
                Some(self.entries[ws].repos[repo].path.clone()),
            ),
        }
    }

    pub fn selected_key(&self) -> Option<(String, Option<PathBuf>)> {
        self.rows().get(self.selected).map(|r| self.key_of(*r))
    }

    pub fn rows(&self) -> Vec<WsRow> {
        let mut rows = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            rows.push(WsRow::Workspace(i));
            if self.expanded.contains(&e.id) {
                if e.repos.is_empty() {
                    rows.push(WsRow::Empty(i));
                }
                rows.extend((0..e.repos.len()).map(|repo| WsRow::Repo { ws: i, repo }));
            }
        }
        rows
    }

    pub fn selected_row(&self) -> Option<WsRow> {
        self.rows().get(self.selected).copied()
    }

    /// The workspace the cursor is in (on its row or one of its repositories).
    pub fn selected_workspace(&self) -> Option<&WsEntry> {
        match self.selected_row()? {
            WsRow::Workspace(i) | WsRow::Empty(i) | WsRow::Repo { ws: i, .. } => {
                self.entries.get(i)
            }
        }
    }

    pub fn selected_repo(&self) -> Option<(&WsEntry, &WsRepo)> {
        match self.selected_row()? {
            WsRow::Repo { ws, repo } => {
                let e = self.entries.get(ws)?;
                Some((e, e.repos.get(repo)?))
            }
            _ => None,
        }
    }

    pub fn clamp(&mut self) {
        let len = self.rows().len();
        self.selected = self.selected.min(len.saturating_sub(1));
        self.follow = true;
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.rows().len();
        if len == 0 {
            return;
        }
        self.selected =
            (self.selected as isize + delta).clamp(0, (len as isize - 1).max(0)) as usize;
        self.follow = true;
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let len = self.rows().len();
        let max = len.saturating_sub(self.list_height.max(1));
        self.scroll = (self.scroll as isize + delta).clamp(0, max as isize) as usize;
        self.follow = false;
    }

    pub fn toggle(&mut self, id: &str) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.to_string());
        }
        self.clamp();
    }

    pub fn set_all(&mut self, open: bool) {
        if open {
            self.expanded = self.entries.iter().map(|e| e.id.clone()).collect();
        } else {
            self.expanded.clear();
            // The cursor follows its workspace's row.
            if let Some(ws) = self.selected_workspace().map(|e| e.id.clone()) {
                if let Some(i) = self
                    .rows()
                    .iter()
                    .position(|r| matches!(r, WsRow::Workspace(w) if self.entries[*w].id == ws))
                {
                    self.selected = i;
                }
            }
        }
        self.clamp();
    }

    pub fn row_action(&self, row: WsRow) -> Option<WsAction> {
        Some(match row {
            WsRow::Workspace(i) | WsRow::Empty(i) => WsAction::Open(self.entries[i].id.clone()),
            WsRow::Repo { ws, repo } => {
                let r = &self.entries[ws].repos[repo];
                if r.present {
                    WsAction::OpenRepo(r.path.clone())
                } else {
                    WsAction::Locate {
                        id: self.entries[ws].id.clone(),
                        path: r.path.clone(),
                    }
                }
            }
        })
    }

    pub fn menu_for(&self, row: WsRow) -> WsAction {
        match row {
            WsRow::Workspace(i) | WsRow::Empty(i) => WsAction::Menu {
                id: self.entries[i].id.clone(),
                repo: None,
            },
            WsRow::Repo { ws, repo } => WsAction::Menu {
                id: self.entries[ws].id.clone(),
                repo: Some(self.entries[ws].repos[repo].path.clone()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, repos: &[(&str, bool)]) -> WsEntry {
        WsEntry {
            id: id.into(),
            name: id.into(),
            color: None,
            description: String::new(),
            profile: None,
            repos: repos
                .iter()
                .map(|(n, present)| WsRepo {
                    path: PathBuf::from(format!("/w/{n}")),
                    name: (*n).into(),
                    present: *present,
                    remote: None,
                })
                .collect(),
        }
    }

    #[test]
    fn rows_list_expanded_workspaces_with_their_repositories() {
        let mut page = WorkspacesPage::default();
        page.set_entries(vec![entry("a", &[("x", true)]), entry("b", &[])], None);
        assert_eq!(page.rows().len(), 2, "collapsed: one row each");
        page.set_all(true);
        assert_eq!(
            page.rows(),
            vec![
                WsRow::Workspace(0),
                WsRow::Repo { ws: 0, repo: 0 },
                WsRow::Workspace(1),
                WsRow::Empty(1),
            ]
        );
    }

    #[test]
    fn a_missing_repository_asks_to_be_located_and_a_present_one_opens() {
        let mut page = WorkspacesPage::default();
        page.set_entries(vec![entry("a", &[("x", true), ("y", false)])], None);
        page.set_all(true);
        assert_eq!(
            page.row_action(WsRow::Repo { ws: 0, repo: 0 }),
            Some(WsAction::OpenRepo(PathBuf::from("/w/x")))
        );
        assert_eq!(
            page.row_action(WsRow::Repo { ws: 0, repo: 1 }),
            Some(WsAction::Locate {
                id: "a".into(),
                path: PathBuf::from("/w/y")
            })
        );
        assert_eq!(page.entries[0].missing().count(), 1);
    }
}
