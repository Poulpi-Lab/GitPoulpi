//! Which repositories the Radar asks: the open tabs, a workspace, or the repositories found in one of the
//! two folders of the settings. The terminal UI keeps these rules private to its crate (`radar/scope.rs`),
//! so they are restated here over the shared `gitpoulpi_session` types; a scope picked in either frontend is
//! kept in the same `radar.toml`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use gitpoulpi_config::ConfigPaths;
use gitpoulpi_session::{GlobalSession, RecentRepos, Workspaces};

use crate::app::tabs::store::{is_repository, name_for};

/// The scope id of "the open tabs".
pub const OPEN_TABS: &str = "";
/// The scope ids of the two folders of the settings.
pub const CLONE_FOLDER: &str = "@clone";
pub const BROWSE_FOLDER: &str = "@browse";

pub fn is_folder_scope(scope: &str) -> bool {
    scope == CLONE_FOLDER || scope == BROWSE_FOLDER
}

/// A repository of the scope, as the Radar names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRepo {
    pub path: PathBuf,
    pub name: String,
    /// The colour of the workspace it comes from.
    pub color: Option<String>,
}

/// An entry of the Scope list besides the open tabs and the two folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeChoice {
    pub id: String,
    pub name: String,
}

/// The folder of a folder scope, when it is set and exists.
pub fn folder_of(dir: &Path, scope: &str) -> Option<PathBuf> {
    let config = gitpoulpi_config::Config::load(&dir.join("config.toml")).ok()?;
    let folder = match scope {
        CLONE_FOLDER => config.repos.clone_root_or_default(),
        BROWSE_FOLDER => config.repos.browse_root_override(),
        _ => None,
    }?;
    folder.is_dir().then_some(folder)
}

const MAX_FOLDER_REPOS: usize = 200;

/// The repositories of a folder, two levels deep: the folders directly in it, and the folders inside those
/// that are not repositories themselves. Hidden folders are skipped, a repository is never entered.
pub fn discover_repos(root: &Path) -> Vec<PathBuf> {
    fn subfolders(dir: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        out.sort_by_key(|p| p.to_string_lossy().to_lowercase());
        out
    }
    if is_repository(root) {
        return vec![root.to_path_buf()];
    }
    let mut found = Vec::new();
    'top: for child in subfolders(root) {
        let level: Vec<PathBuf> = if is_repository(&child) {
            vec![child]
        } else {
            subfolders(&child)
                .into_iter()
                .filter(|p| is_repository(p))
                .collect()
        };
        for repo in level {
            found.push(repo);
            if found.len() >= MAX_FOLDER_REPOS {
                break 'top;
            }
        }
    }
    found
}

type Cache = Mutex<HashMap<PathBuf, Vec<PathBuf>>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// What the last scan of `root` found, until a refresh scans again.
pub fn cached_repos(root: &Path) -> Option<Vec<PathBuf>> {
    cache().lock().ok()?.get(root).cloned()
}

pub fn scan_and_cache(root: &Path) -> Vec<PathBuf> {
    let found = discover_repos(root);
    if let Ok(mut c) = cache().lock() {
        c.insert(root.to_path_buf(), found.clone());
    }
    found
}

pub fn folder_repos(paths: Vec<PathBuf>) -> Vec<ScopeRepo> {
    disambiguate(
        paths
            .into_iter()
            .map(|p| ScopeRepo {
                name: name_for(&p),
                path: p,
                color: None,
            })
            .collect(),
    )
}

/// The workspaces of the machine, for the Scope list.
pub fn choices_in(dir: &Path) -> Vec<ScopeChoice> {
    Workspaces::load(&Workspaces::file_in(dir))
        .workspaces
        .into_iter()
        .map(|w| ScopeChoice {
            id: w.id,
            name: w.name,
        })
        .collect()
}

fn session_file(dir: &Path, session: &str) -> PathBuf {
    ConfigPaths::for_dir(dir).session_file(session)
}

/// The scope a first open lands on: the session's active workspace while it exists, else the open tabs.
pub fn default_scope_in(dir: &Path, session: &str) -> String {
    let active = GlobalSession::load(&session_file(dir, session))
        .ok()
        .and_then(|s| s.active_workspace);
    match active {
        Some(id)
            if Workspaces::load(&Workspaces::file_in(dir))
                .get(&id)
                .is_some() =>
        {
            id
        }
        _ => OPEN_TABS.to_string(),
    }
}

/// Two clones with one folder name are told apart by their parent folder.
fn disambiguate(mut repos: Vec<ScopeRepo>) -> Vec<ScopeRepo> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for r in &repos {
        *counts.entry(r.name.to_lowercase()).or_default() += 1;
    }
    for r in repos
        .iter_mut()
        .filter(|r| counts[&r.name.to_lowercase()] > 1)
    {
        if let Some(parent) = r.path.parent().and_then(Path::file_name) {
            r.name = format!("{} ({})", r.name, parent.to_string_lossy());
        }
    }
    repos
}

pub fn repos_in(dir: &Path, session: &str, scope: &str) -> Vec<ScopeRepo> {
    disambiguate(repos_of(dir, session, scope))
}

fn repos_of(dir: &Path, session: &str, scope: &str) -> Vec<ScopeRepo> {
    if is_folder_scope(scope) {
        return folder_of(dir, scope)
            .and_then(|root| cached_repos(&root))
            .map(folder_repos)
            .unwrap_or_default();
    }
    if scope != OPEN_TABS {
        let all = Workspaces::load(&Workspaces::file_in(dir));
        if let Some(w) = all.get(scope) {
            return w
                .repos
                .iter()
                .map(|p| ScopeRepo {
                    path: p.clone(),
                    name: name_for(p),
                    color: w.color.clone(),
                })
                .collect();
        }
    }
    let recents = RecentRepos::load(&RecentRepos::file_in(dir));
    GlobalSession::load(&session_file(dir, session))
        .map(|s| s.tabs)
        .unwrap_or_default()
        .into_iter()
        .map(|tab| ScopeRepo {
            name: recents
                .iter()
                .find(|r| r.path == tab.repo_path)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| name_for(&tab.repo_path)),
            path: tab.repo_path,
            color: None,
        })
        .collect()
}

/// The scope to open on: the saved one while it still exists, else the default.
pub fn radar_scope_saved(
    dir: &Path,
    session: &str,
    saved: Option<&str>,
) -> (String, Vec<ScopeRepo>) {
    let still_valid = |id: &str| {
        id == OPEN_TABS
            || (is_folder_scope(id) && folder_of(dir, id).is_some())
            || Workspaces::load(&Workspaces::file_in(dir))
                .get(id)
                .is_some()
    };
    let scope = match saved {
        Some(id) if still_valid(id) => id.to_string(),
        _ => default_scope_in(dir, session),
    };
    let repos = repos_in(dir, session, &scope);
    (scope, repos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_with(dir: &Path, tabs: &[&str], active: Option<&str>) {
        let mut session = GlobalSession {
            active_workspace: active.map(str::to_string),
            ..GlobalSession::default()
        };
        for p in tabs {
            session.tabs.push(gitpoulpi_session::TabEntry {
                repo_path: PathBuf::from(p),
                active: false,
            });
        }
        let file = session_file(dir, "s");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        session.save(&file).unwrap();
    }

    fn workspace(dir: &Path, name: &str, repos: &[&str]) -> String {
        let file = Workspaces::file_in(dir);
        let mut all = Workspaces::load(&file);
        let w = all.create(name);
        w.color = Some("teal".into());
        for r in repos {
            w.add_repo(Path::new(r), None);
        }
        let id = w.id.clone();
        all.save(&file).unwrap();
        id
    }

    #[test]
    fn the_open_tabs_are_the_scope_until_a_workspace_is_active() {
        let dir = tempfile::tempdir().unwrap();
        session_with(dir.path(), &["/r/a", "/r/b"], None);
        let (scope, repos) = radar_scope_saved(dir.path(), "s", None);
        assert_eq!(scope, OPEN_TABS);
        let names: Vec<&str> = repos.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
        let id = workspace(dir.path(), "Acme", &["/w/x", "/w/y"]);
        session_with(dir.path(), &["/r/a"], Some(&id));
        let (scope, repos) = radar_scope_saved(dir.path(), "s", None);
        assert_eq!((scope.as_str(), repos.len()), (id.as_str(), 2));
        let (scope, _) = radar_scope_saved(dir.path(), "s", Some("gone"));
        assert_eq!(scope, id, "a deleted scope falls back");
        let (scope, repos) = radar_scope_saved(dir.path(), "s", Some(OPEN_TABS));
        assert_eq!((scope.as_str(), repos.len()), (OPEN_TABS, 1));
    }

    #[test]
    fn two_clones_with_one_name_are_told_apart_by_their_folder() {
        let dir = tempfile::tempdir().unwrap();
        session_with(dir.path(), &["/a/app", "/b/app", "/b/lib"], None);
        let names: Vec<String> = repos_in(dir.path(), "s", OPEN_TABS)
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, ["app (a)", "app (b)", "lib"]);
    }

    #[test]
    fn discovery_goes_two_levels_deep_and_never_into_a_repository_or_a_hidden_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for rel in ["a", "work/b", "work/deep/c", "a/inner", ".hidden/d"] {
            std::fs::create_dir_all(root.join(rel).join(".git")).unwrap();
        }
        let names: Vec<String> = discover_repos(root)
            .iter()
            .map(|p| {
                p.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(names, ["a", "work/b"]);
    }
}
