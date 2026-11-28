//! The Home list's model: the repositories a session knows about, the four
//! sections they are shown in and the row order, with no painting.
//!
//! A frontend builds the list with `gitpoulpi_link::session_store::known_repos`
//! (open tabs, favorites and recent entries joined by path), asks
//! [`rows`] for what to show under a search text and the collapsed sections,
//! and paints each [`ManagerRow`] its own way.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gitpoulpi_i18n::msg;

use crate::repo_facts::RepoFacts;

/// One tab: a repository open in this session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoTab {
    pub path: PathBuf,
    pub name: String,
    pub branch: Option<String>,
}

/// One repository the Home list knows about, from any of its sources: an open
/// tab, a favorite, a recent entry. The four sections are views over one
/// list of these, joined by path, so starring a repository in one section
/// stars it in all four.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownRepo {
    pub path: PathBuf,
    pub name: String,
    /// The branch the recent list remembered. Shown, dimmed, until the
    /// background probe says what is checked out now.
    pub branch_hint: Option<String>,
    pub exists: bool,
    pub is_repo: bool,
    /// Its index in the tab bar, when it is open.
    pub tab: Option<usize>,
    /// Its position in the favorites list, when it is starred.
    pub favorite: Option<usize>,
    /// Its position in the recent list (newest first), when it is in it.
    pub recent: Option<usize>,
    /// `None` until the probe answers - *still looking*.
    pub facts: Option<RepoFacts>,
}

impl KnownRepo {
    /// Whether the folder exists and is a repository: the row can be opened.
    pub fn available(&self) -> bool {
        self.exists && self.is_repo
    }

    /// The owner/namespace column: the default remote's owner once the
    /// probe has read it, else the parent folder's name - which is what
    /// tells two clones called `app` apart when neither has a remote.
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

    /// What the owner column shows. When another known repository has the
    /// same name (`ambiguous`, from [`duplicate_names`]), the parent folder is
    /// appended so the two can be told apart (`my-org  work/tools`).
    pub fn column_text(&self, ambiguous: bool) -> String {
        let owner = self.owner_label();
        if !ambiguous {
            return owner;
        }
        let parent = self
            .path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parent = parent.trim_end_matches(['/', '\\']);
        let tail: Vec<&str> = parent.rsplit(['/', '\\']).take(2).collect();
        let tail = tail.into_iter().rev().collect::<Vec<_>>().join("/");
        if tail.is_empty() || tail == owner {
            owner
        } else {
            format!("{owner} \u{b7} {tail}")
        }
    }

    /// The one filter of the Home list: the name, the path or the branch
    /// (the probe's answer, else the one the recent list remembered).
    /// `filter` is lower-cased already ([`filter_text`]).
    pub fn matches(&self, filter: &str) -> bool {
        filter.is_empty()
            || self.name.to_lowercase().contains(filter)
            || self.path.to_string_lossy().to_lowercase().contains(filter)
            || self
                .facts
                .as_ref()
                .and_then(|f| f.branch.as_deref())
                .or(self.branch_hint.as_deref())
                .is_some_and(|b| b.to_lowercase().contains(filter))
    }
}

/// Lower-cased names carried by more than one known repository.
pub fn duplicate_names(repos: &[KnownRepo]) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut dup = HashSet::new();
    for r in repos {
        let name = r.name.to_lowercase();
        if !seen.insert(name.clone()) {
            dup.insert(name);
        }
    }
    dup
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

    /// What a section with nothing (matching) in it says.
    pub fn empty_text(self) -> &'static str {
        match self {
            Section::Open => msg::home::EMPTY_OPEN.get(),
            Section::Favorites => msg::home::EMPTY_FAVORITES.get(),
            Section::Recent => msg::home::EMPTY_RECENT.get(),
            Section::All => msg::home::EMPTY_ALL.get(),
        }
    }

    /// Whether `repo` belongs to this section.
    pub fn contains(self, repo: &KnownRepo) -> bool {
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
pub enum ManagerRow {
    Header(Section),
    /// `repo` indexes the list given to [`rows`].
    Repo {
        section: Section,
        repo: usize,
    },
    /// A section with nothing (matching) in it says so, rather than
    /// showing a header with nothing under it.
    Empty(Section),
}

/// The search text as the filter every row is matched against.
pub fn filter_text(query: &str) -> String {
    query.trim().to_lowercase()
}

/// The repositories one section shows, filtered, in that section's order:
/// tab order, starring order, most recent first, and by name for *All*.
/// Indices into `repos`.
pub fn section_repos(repos: &[KnownRepo], filter: &str, section: Section) -> Vec<usize> {
    let mut out: Vec<usize> = (0..repos.len())
        .filter(|&i| section.contains(&repos[i]) && repos[i].matches(filter))
        .collect();
    match section {
        Section::Open => out.sort_by_key(|&i| repos[i].tab),
        Section::Favorites => out.sort_by_key(|&i| repos[i].favorite),
        Section::Recent => out.sort_by_key(|&i| repos[i].recent),
        Section::All => out.sort_by(|&a, &b| {
            repos[a]
                .name
                .to_lowercase()
                .cmp(&repos[b].name.to_lowercase())
                .then_with(|| repos[a].path.cmp(&repos[b].path))
        }),
    }
    out
}

/// Every row, in display order. The one function the render walk, the
/// keyboard and the mouse all read, so none of them can count a collapsed
/// section differently.
pub fn rows(repos: &[KnownRepo], filter: &str, collapsed: &HashSet<Section>) -> Vec<ManagerRow> {
    let mut rows = Vec::new();
    for section in Section::ORDER {
        rows.push(ManagerRow::Header(section));
        if collapsed.contains(&section) {
            continue;
        }
        let found = section_repos(repos, filter, section);
        if found.is_empty() {
            rows.push(ManagerRow::Empty(section));
        }
        rows.extend(
            found
                .into_iter()
                .map(|repo| ManagerRow::Repo { section, repo }),
        );
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, tab: Option<usize>, recent: Option<usize>) -> KnownRepo {
        KnownRepo {
            path: PathBuf::from(format!("/work/{name}")),
            name: name.into(),
            branch_hint: None,
            exists: true,
            is_repo: true,
            tab,
            favorite: None,
            recent,
            facts: None,
        }
    }

    #[test]
    fn a_collapsed_section_keeps_only_its_header() {
        let repos = vec![repo("a", Some(0), Some(0)), repo("b", None, Some(1))];
        let mut collapsed = HashSet::new();
        collapsed.insert(Section::Recent);
        let r = rows(&repos, "", &collapsed);
        assert!(r.contains(&ManagerRow::Header(Section::Recent)));
        assert!(!r.iter().any(|x| matches!(
            x,
            ManagerRow::Repo {
                section: Section::Recent,
                ..
            }
        )));
        assert!(r.contains(&ManagerRow::Empty(Section::Favorites)));
    }

    #[test]
    fn sections_order_by_their_own_key_and_all_by_name() {
        let repos = vec![repo("zed", Some(1), Some(0)), repo("Amy", Some(0), Some(1))];
        assert_eq!(section_repos(&repos, "", Section::Open), vec![1, 0]);
        assert_eq!(section_repos(&repos, "", Section::Recent), vec![0, 1]);
        assert_eq!(section_repos(&repos, "", Section::All), vec![1, 0]);
    }

    #[test]
    fn the_filter_matches_name_path_or_branch_hint() {
        let mut r = repo("alpha", None, None);
        r.branch_hint = Some("Release".into());
        assert!(r.matches("alp") && r.matches("/work/") && r.matches("release"));
        assert!(!r.matches("nope"));
        assert_eq!(filter_text("  AlP "), "alp");
    }

    #[test]
    fn duplicate_names_tell_clones_apart_by_their_parent_folder() {
        let a = repo("app", None, None);
        let mut b = repo("App", None, None);
        b.path = PathBuf::from("/other/place/App");
        let dup = duplicate_names(&[a.clone(), b.clone()]);
        assert!(dup.contains("app"));
        assert_eq!(b.column_text(true), "place \u{b7} other/place");
        assert_eq!(a.column_text(false), "work");
    }
}
