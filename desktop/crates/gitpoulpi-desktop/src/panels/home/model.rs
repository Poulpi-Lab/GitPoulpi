//! The Home tab's data: every repository the session knows (its tabs, the favorites, the recent list,
//! joined by path), the four sections, the filter, the selection and the fold state. Pure: the terminal
//! UI's `repo_manager` rules restated over the shared session lists, tested without a window.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::facts::RepoFacts;
use gitpoulpi_i18n::msg;
use gitpoulpi_session::{repo_path_key, FavoriteRepos, RecentRepos};

use crate::app::tabs::store::{is_repository, name_for};

/// One repository as the lists see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownRepo {
    pub path: PathBuf,
    pub name: String,
    /// The branch the recent list remembered, shown until the probe says what is checked out now.
    pub branch_hint: Option<String>,
    pub exists: bool,
    pub is_repo: bool,
    /// Its index in the tab bar, when it is open.
    pub tab: Option<usize>,
    pub favorite: Option<usize>,
    pub recent: Option<usize>,
    /// `None` until the probe answers.
    pub facts: Option<RepoFacts>,
}

impl KnownRepo {
    pub fn available(&self) -> bool {
        self.exists && self.is_repo
    }

    /// The owner column: the default remote's owner, else the parent folder's name.
    pub fn owner_label(&self) -> String {
        if let Some(owner) = self.facts.as_ref().and_then(|f| f.owner.clone()) {
            return owner;
        }
        self.path
            .parent()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The branch column: the probe's answer, else the remembered one.
    pub fn branch_label(&self) -> Option<String> {
        self.facts
            .as_ref()
            .and_then(|f| f.branch.clone())
            .or_else(|| self.branch_hint.clone())
    }

    /// The one filter of the list: the name, the path or the branch (lower-cased `filter`).
    pub fn matches(&self, filter: &str) -> bool {
        filter.is_empty()
            || self.name.to_lowercase().contains(filter)
            || self.path.to_string_lossy().to_lowercase().contains(filter)
            || self
                .branch_label()
                .is_some_and(|b| b.to_lowercase().contains(filter))
    }
}

/// The four collapsible sections, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Open,
    Favorites,
    Recent,
    All,
}

impl Section {
    pub const ORDER: [Section; 4] = [
        Section::Open,
        Section::Favorites,
        Section::Recent,
        Section::All,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Open => msg::home::SECTION_OPEN.get(),
            Section::Favorites => msg::home::SECTION_FAVORITES.get(),
            Section::Recent => msg::home::SECTION_RECENT.get(),
            Section::All => msg::home::SECTION_ALL.get(),
        }
    }

    /// The section's own button, right-aligned on its header row.
    pub fn action_label(self) -> Option<&'static str> {
        match self {
            Section::Open => Some(msg::home::CLOSE_ALL_TABS.get()),
            Section::Recent => Some(msg::home::REMOVE_ALL.get()),
            Section::Favorites | Section::All => None,
        }
    }

    pub fn empty_text(self) -> &'static str {
        match self {
            Section::Open => msg::home::EMPTY_OPEN.get(),
            Section::Favorites => msg::home::EMPTY_FAVORITES.get(),
            Section::Recent => msg::home::EMPTY_RECENT.get(),
            Section::All => msg::home::EMPTY_ALL.get(),
        }
    }

    fn contains(self, repo: &KnownRepo) -> bool {
        match self {
            Section::Open => repo.tab.is_some(),
            Section::Favorites => repo.favorite.is_some(),
            Section::Recent => repo.recent.is_some(),
            Section::All => true,
        }
    }
}

/// One row of the list, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Header(Section),
    /// `repo` indexes [`HomeModel::repos`].
    Repo {
        section: Section,
        repo: usize,
    },
    /// A section with nothing (matching) in it says so.
    Empty(Section),
}

/// What Enter, the row's close button and `x` do on a row, decided by the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowAct {
    Nothing,
    /// Open the repository as a tab (or switch to its tab).
    Open(PathBuf),
    /// The repository is gone: say so.
    Gone(String),
    CloseTab(usize),
    RemoveRecent(PathBuf),
    ToggleFavorite(PathBuf),
    RemoveFromList(PathBuf),
}

#[derive(Debug, Clone, Default)]
pub struct HomeModel {
    pub repos: Vec<KnownRepo>,
    pub query: String,
    pub collapsed: HashSet<Section>,
    /// Index into [`HomeModel::rows`].
    pub selected: usize,
}

/// Every repository the Home tab knows: the union of the session's tabs, the favorites and the recent
/// list, joined by path. `facts` carries the probe's cached answers.
pub fn build_known(
    tabs: &[PathBuf],
    favorites: &FavoriteRepos,
    recents: &RecentRepos,
    facts: &dyn Fn(&Path) -> Option<RepoFacts>,
) -> Vec<KnownRepo> {
    let mut out: Vec<KnownRepo> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut entry = |path: &Path, name: &str| -> usize {
        let key = repo_path_key(path);
        match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                keys.push(key);
                out.push(KnownRepo {
                    path: path.to_path_buf(),
                    name: name.to_string(),
                    branch_hint: None,
                    exists: path.exists(),
                    is_repo: is_repository(path),
                    tab: None,
                    favorite: None,
                    recent: None,
                    facts: facts(path),
                });
                out.len() - 1
            }
        }
    };
    let mut set: Vec<(usize, u8, usize, Option<String>)> = Vec::new();
    for (i, p) in tabs.iter().enumerate() {
        set.push((entry(p, &name_for(p)), 0, i, None));
    }
    for (i, f) in favorites.iter().enumerate() {
        set.push((entry(&f.path, &f.name), 1, i, None));
    }
    for (i, r) in recents.iter().enumerate() {
        set.push((entry(&r.path, &r.name), 2, i, r.branch.clone()));
    }
    for (at, kind, i, branch) in set {
        let k = &mut out[at];
        match kind {
            0 => k.tab = Some(i),
            1 => k.favorite = Some(i),
            _ => {
                k.recent = Some(i);
                if k.branch_hint.is_none() {
                    k.branch_hint = branch;
                }
            }
        }
    }
    out
}

impl HomeModel {
    pub fn new(repos: Vec<KnownRepo>) -> Self {
        let mut m = Self {
            repos,
            ..Self::default()
        };
        m.select_first_repo();
        m
    }

    /// Replaces the list (something changed one of the lists), keeping the selection on the same
    /// repository when it is still shown.
    pub fn set_repos(&mut self, repos: Vec<KnownRepo>) {
        let keep = self.selected_repo().map(|r| repo_path_key(&r.path));
        self.repos = repos;
        match keep.and_then(|k| {
            self.rows().iter().position(|row| match row {
                Row::Repo { repo, .. } => repo_path_key(&self.repos[*repo].path) == k,
                _ => false,
            })
        }) {
            Some(at) => self.selected = at,
            None => self.clamp(),
        }
    }

    fn filter(&self) -> String {
        self.query.trim().to_lowercase()
    }

    pub fn section_repos(&self, section: Section) -> Vec<usize> {
        let filter = self.filter();
        let mut out: Vec<usize> = (0..self.repos.len())
            .filter(|&i| section.contains(&self.repos[i]) && self.repos[i].matches(&filter))
            .collect();
        match section {
            Section::Open => out.sort_by_key(|&i| self.repos[i].tab),
            Section::Favorites => out.sort_by_key(|&i| self.repos[i].favorite),
            Section::Recent => out.sort_by_key(|&i| self.repos[i].recent),
            Section::All => out.sort_by(|&a, &b| {
                self.repos[a]
                    .name
                    .to_lowercase()
                    .cmp(&self.repos[b].name.to_lowercase())
                    .then_with(|| self.repos[a].path.cmp(&self.repos[b].path))
            }),
        }
        out
    }

    /// Every row in display order: the one list the drawing, the keyboard and the mouse all read.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for section in Section::ORDER {
            rows.push(Row::Header(section));
            if self.collapsed.contains(&section) {
                continue;
            }
            let repos = self.section_repos(section);
            if repos.is_empty() {
                rows.push(Row::Empty(section));
            }
            rows.extend(repos.into_iter().map(|repo| Row::Repo { section, repo }));
        }
        rows
    }

    pub fn selected_row(&self) -> Option<Row> {
        self.rows().get(self.selected).copied()
    }

    pub fn selected_repo(&self) -> Option<&KnownRepo> {
        match self.selected_row()? {
            Row::Repo { repo, .. } => self.repos.get(repo),
            _ => None,
        }
    }

    fn clamp(&mut self) {
        self.selected = self.selected.min(self.rows().len().saturating_sub(1));
    }

    /// Lands on the first repository row, so Enter right after typing opens the best match.
    pub fn select_first_repo(&mut self) {
        self.selected = self.first_repo_row().unwrap_or(0);
    }

    /// The row of the first repository listed, if the search leaves any.
    pub fn first_repo_row(&self) -> Option<usize> {
        self.rows()
            .iter()
            .position(|r| matches!(r, Row::Repo { .. }))
    }

    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_string();
        self.select_first_repo();
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.rows().len() as isize;
        if len == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).clamp(0, len - 1) as usize;
    }

    pub fn section_of(&self, at: usize) -> Section {
        match self.rows().get(at) {
            Some(Row::Header(s) | Row::Empty(s) | Row::Repo { section: s, .. }) => *s,
            None => Section::Open,
        }
    }

    /// Folds or unfolds the section; the selection lands on its header.
    pub fn toggle_section(&mut self, section: Section) {
        if !self.collapsed.remove(&section) {
            self.collapsed.insert(section);
        }
        self.selected = self
            .rows()
            .iter()
            .position(|r| *r == Row::Header(section))
            .unwrap_or(0);
    }

    pub fn set_collapsed_all(&mut self, collapsed: bool) {
        if collapsed {
            self.collapsed = Section::ORDER.into_iter().collect();
        } else {
            self.collapsed.clear();
        }
        self.clamp();
    }

    /// Enter on a row (or its Open / Switch button): the repository is opened or switched to; a gone
    /// repository is said so, a header folds.
    pub fn activate(&self, row: Row, remove_key: &str) -> RowAct {
        let Row::Repo { repo, .. } = row else {
            return RowAct::Nothing;
        };
        let Some(known) = self.repos.get(repo) else {
            return RowAct::Nothing;
        };
        if !known.available() {
            let path = known.path.display();
            return RowAct::Gone(if known.exists {
                msg::home::not_a_repo_any_more(path, remove_key)
            } else {
                msg::home::gone_from_disk_msg(path, remove_key)
            });
        }
        RowAct::Open(known.path.clone())
    }

    /// The row's close / remove button and `x`: close the tab in Open, drop the entry in Recent, un-star
    /// it in Favorites, forget it in All.
    pub fn close_or_remove(&self, row: Row) -> RowAct {
        let Row::Repo { section, repo } = row else {
            return RowAct::Nothing;
        };
        let Some(known) = self.repos.get(repo) else {
            return RowAct::Nothing;
        };
        match section {
            Section::Open => known.tab.map_or(RowAct::Nothing, RowAct::CloseTab),
            Section::Recent => RowAct::RemoveRecent(known.path.clone()),
            Section::Favorites => RowAct::ToggleFavorite(known.path.clone()),
            Section::All => RowAct::RemoveFromList(known.path.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_session::{FavoriteRepo, RecentRepo};

    fn lists(dir: &Path) -> (Vec<PathBuf>, FavoriteRepos, RecentRepos) {
        let mk = |n: &str| {
            let p = dir.join(n);
            std::fs::create_dir_all(p.join(".git")).unwrap();
            p
        };
        let (a, b, c) = (mk("alpha"), mk("beta"), mk("gamma"));
        let favorites = FavoriteRepos {
            repos: vec![FavoriteRepo {
                path: b.clone(),
                name: "beta".into(),
            }],
        };
        let recents = RecentRepos {
            repos: vec![
                RecentRepo {
                    path: c,
                    name: "gamma".into(),
                    last_opened: 2,
                    branch: Some("main".into()),
                },
                RecentRepo {
                    path: a.clone(),
                    name: "alpha".into(),
                    last_opened: 1,
                    branch: None,
                },
            ],
        };
        (vec![a, b], favorites, recents)
    }

    fn model(dir: &Path) -> HomeModel {
        let (tabs, f, r) = lists(dir);
        HomeModel::new(build_known(&tabs, &f, &r, &|_| None))
    }

    #[test]
    fn the_lists_are_joined_by_path_into_four_sections() {
        let d = tempfile::tempdir().unwrap();
        let m = model(d.path());
        assert_eq!(m.repos.len(), 3);
        assert_eq!(m.section_repos(Section::Open).len(), 2);
        assert_eq!(m.section_repos(Section::Favorites).len(), 1);
        let recent: Vec<&str> = m
            .section_repos(Section::Recent)
            .iter()
            .map(|&i| m.repos[i].name.as_str())
            .collect();
        assert_eq!(recent, ["gamma", "alpha"]);
        let all: Vec<&str> = m
            .section_repos(Section::All)
            .iter()
            .map(|&i| m.repos[i].name.as_str())
            .collect();
        assert_eq!(all, ["alpha", "beta", "gamma"]);
        // The recent list's branch is the hint of a repository that is not open.
        let gamma = m.repos.iter().find(|r| r.name == "gamma").unwrap();
        assert_eq!(gamma.branch_label().as_deref(), Some("main"));
    }

    #[test]
    fn the_search_filters_every_section_and_selects_the_best_match() {
        let d = tempfile::tempdir().unwrap();
        let mut m = model(d.path());
        m.set_query("GAM");
        let rows = m.rows();
        assert!(rows.contains(&Row::Empty(Section::Open)));
        assert_eq!(m.selected_repo().unwrap().name, "gamma");
        m.set_query("main");
        assert_eq!(m.selected_repo().unwrap().name, "gamma", "by branch");
        m.set_query("zzz");
        assert!(m.selected_repo().is_none());
    }

    #[test]
    fn folding_hides_rows_and_the_selection_follows_the_header() {
        let d = tempfile::tempdir().unwrap();
        let mut m = model(d.path());
        let before = m.rows().len();
        m.toggle_section(Section::Open);
        assert_eq!(m.rows().len(), before - 2);
        assert_eq!(m.selected_row(), Some(Row::Header(Section::Open)));
        m.set_collapsed_all(true);
        assert_eq!(m.rows().len(), 4);
        m.set_collapsed_all(false);
        assert_eq!(m.rows().len(), before);
    }

    #[test]
    fn the_row_actions_follow_the_section() {
        let d = tempfile::tempdir().unwrap();
        let m = model(d.path());
        let find = |section, name: &str| {
            m.rows()
                .into_iter()
                .find(|r| matches!(r, Row::Repo { section: s, repo } if *s == section && m.repos[*repo].name == name))
                .unwrap()
        };
        assert!(matches!(
            m.close_or_remove(find(Section::Open, "alpha")),
            RowAct::CloseTab(0)
        ));
        assert!(matches!(
            m.close_or_remove(find(Section::Recent, "gamma")),
            RowAct::RemoveRecent(_)
        ));
        assert!(matches!(
            m.close_or_remove(find(Section::Favorites, "beta")),
            RowAct::ToggleFavorite(_)
        ));
        assert!(matches!(
            m.close_or_remove(find(Section::All, "beta")),
            RowAct::RemoveFromList(_)
        ));
        assert!(matches!(
            m.activate(find(Section::All, "gamma"), "x"),
            RowAct::Open(_)
        ));
    }

    #[test]
    fn a_gone_repository_is_said_so_not_opened() {
        let d = tempfile::tempdir().unwrap();
        let (tabs, f, mut r) = lists(d.path());
        r.repos[0].path = d.path().join("vanished");
        let m = HomeModel::new(build_known(&tabs, &f, &r, &|_| None));
        let row = m
            .rows()
            .into_iter()
            .find(|row| matches!(row, Row::Repo { section: Section::Recent, repo } if m.repos[*repo].name == "gamma"))
            .unwrap();
        assert!(matches!(m.activate(row, "x"), RowAct::Gone(_)));
    }

    #[test]
    fn replacing_the_list_keeps_the_selection_on_the_same_repository() {
        let d = tempfile::tempdir().unwrap();
        let mut m = model(d.path());
        m.set_query("beta");
        let name = m.selected_repo().unwrap().path.clone();
        let (tabs, f, r) = lists(d.path());
        m.set_repos(build_known(&tabs, &f, &r, &|_| None));
        assert_eq!(m.selected_repo().unwrap().path, name);
    }
}
