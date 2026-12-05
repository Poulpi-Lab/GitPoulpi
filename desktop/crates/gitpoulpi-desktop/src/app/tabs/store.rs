//! The tab list of a named session, persisted exactly as the terminal UI persists it: the session file
//! `sessions/<name>.toml` of `gitpoulpi-session` (`GlobalSession`), the `last-session` pointer, and the
//! favorites and recent lists. The terminal UI keeps this logic private to its crate (`session_store.rs`),
//! so the same rules are restated here over the shared `gitpoulpi_session` types; a tab opened in either
//! frontend shows up in the other on the same session.
//!
//! Everything is best-effort like the terminal UI's: an unwritable config folder loses the tab list, it
//! never stops the window. `paths: None` (no config folder) persists nothing.

use std::path::{Path, PathBuf};

use gitpoulpi_config::ConfigPaths;
use gitpoulpi_session::{
    linked_worktree_main, same_repo_path, FavoriteRepos, GlobalSession, RecentRepos, TabEntry,
};

/// One remembered tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub path: PathBuf,
    pub active: bool,
}

/// The session file of one named session, and the lists beside it.
#[derive(Clone)]
pub struct SessionStore {
    paths: Option<ConfigPaths>,
    session: String,
}

/// Whether `path` is a repository root: a work tree (`.git` entry, a file for a linked worktree) or a
/// bare repository.
pub fn is_repository(path: &Path) -> bool {
    if path.join(".git").exists() {
        return true;
    }
    path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir()
}

/// The label of a repository path: its folder name.
pub fn name_for(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

impl SessionStore {
    pub fn new(paths: Option<ConfigPaths>, session: impl Into<String>) -> Self {
        Self {
            paths,
            session: session.into(),
        }
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    fn load(&self) -> Option<(PathBuf, GlobalSession)> {
        let file = self.paths.as_ref()?.session_file(&self.session);
        let loaded = GlobalSession::load(&file).unwrap_or_default();
        Some((file, loaded))
    }

    fn edit(&self, change: impl FnOnce(&mut GlobalSession) -> bool) {
        if let Some((file, mut loaded)) = self.load() {
            if change(&mut loaded) {
                let _ = loaded.save(&file);
            }
        }
    }

    /// The session file's fingerprint (modification time, length): something else, `gitpoulpi repo
    /// open|close`, rewrote it when it moves.
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        let file = self.paths.as_ref()?.session_file(&self.session);
        let meta = std::fs::metadata(file).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// The remembered tabs in their order.
    pub fn tabs(&self) -> Vec<Stored> {
        self.load()
            .map(|(_, s)| {
                s.tabs
                    .into_iter()
                    .map(|t| Stored {
                        path: t.repo_path,
                        active: t.active,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether the user closed this session's Radar tab (it stays closed across restarts).
    pub fn radar_closed(&self) -> bool {
        self.load().is_some_and(|(_, s)| s.radar_closed)
    }

    /// Closes (or reopens) this session's Radar tab, persistently.
    pub fn set_radar_closed(&self, closed: bool) {
        self.edit(|s| {
            let changed = s.radar_closed != closed;
            s.radar_closed = closed;
            changed
        });
    }

    /// Whether this session's Workspaces tab is open (it persists).
    pub fn workspaces_open(&self) -> bool {
        self.load().is_some_and(|(_, s)| s.workspaces_open)
    }

    /// Opens (or closes) this session's Workspaces tab, persistently.
    pub fn set_workspaces_open(&self, open: bool) {
        self.edit(|s| {
            let changed = s.workspaces_open != open;
            s.workspaces_open = open;
            changed
        });
    }

    /// The folder picker's left column as a share of its pane row, per mille (`None`: the default).
    pub fn picker_split_permille(&self) -> Option<u16> {
        let (_, s) = self.load()?;
        let s = s.layout.sanitized().picker_split_permille;
        (s > 0).then_some(s)
    }

    /// Remembers the folder picker's splitter (0 = back to the default).
    pub fn set_picker_split_permille(&self, permille: u16) {
        self.edit(|s| {
            let changed = s.layout.picker_split_permille != permille;
            s.layout.picker_split_permille = permille;
            changed
        });
    }

    /// The repository path of the tab last focused, if any.
    pub fn active_path(&self) -> Option<PathBuf> {
        let (_, s) = self.load()?;
        s.tabs.get(s.active_index()?).map(|t| t.repo_path.clone())
    }

    /// Opens `path` as a tab and focuses it, or focuses the existing one; with `group` a worktree's tab is
    /// moved right behind its repository's (`general.group_worktree_tabs`).
    pub fn open(&self, path: &Path, group: bool) {
        self.edit(|s| {
            s.open(path);
            if group {
                s.group_worktrees(linked_worktree_main);
            }
            true
        });
    }

    /// Closes the tabs of `paths` (by path: indices shift while closing).
    pub fn close(&self, paths: &[PathBuf]) {
        self.edit(|s| {
            for p in paths {
                s.close_path(p);
            }
            true
        });
    }

    /// Moves the tab at `from` to `to`; with `group` a worktree tab dropped away from its repository
    /// snaps back beside it.
    pub fn move_tab(&self, from: usize, to: usize, group: bool) {
        self.edit(|s| {
            let moved = s.move_tab(from, to);
            let regrouped = group && s.group_worktrees(linked_worktree_main);
            moved || regrouped
        });
    }

    /// Regroups the worktree tabs behind their repositories' tabs (the moment the setting is turned on).
    pub fn regroup(&self) {
        self.edit(|s| s.group_worktrees(linked_worktree_main));
    }

    /// Focuses the tab at `index` so the next start of the session opens on it.
    pub fn activate(&self, index: usize) {
        self.edit(|s| s.activate(index));
    }

    /// What a launch does to the tab list (`general.remember_tabs`), as the terminal UI does it:
    ///
    /// * `remember` and `implicit_session` (no `--session`): the session is seeded with the tabs of the
    ///   last session (its own extra tabs after them, deduplicated), then the launch repository is opened:
    ///   added if absent and active unless `activate_launch` is off. Outside a repository
    ///   (`launch == None`) the remembered active tab stays active.
    /// * `remember` off: one tab, the launch repository; outside a repository none.
    ///
    /// Finally the session becomes the last session.
    pub fn restore_launch(
        &self,
        launch: Option<&Path>,
        remember: bool,
        implicit_session: bool,
        activate_launch: bool,
        group: bool,
    ) {
        let Some(paths) = self.paths.as_ref() else {
            return;
        };
        paths.seed_env_from_legacy();
        let last_file = paths.last_session_file();
        if remember && implicit_session {
            let last = std::fs::read_to_string(&last_file)
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if !last.is_empty() && last != self.session {
                let source = GlobalSession::load(&paths.session_file(&last)).unwrap_or_default();
                if let Some((file, mut own)) = self.load() {
                    let mut merged = source.clone();
                    for tab in &own.tabs {
                        if merged.index_of(&tab.repo_path).is_none() {
                            merged.tabs.push(TabEntry {
                                repo_path: tab.repo_path.clone(),
                                active: false,
                            });
                        }
                    }
                    if !merged.tabs.is_empty() {
                        own.tabs = merged.tabs;
                        let _ = own.save(&file);
                    }
                }
            }
        }
        if let Some(repo) = launch {
            let keep_active = if activate_launch {
                None
            } else {
                self.active_path()
            };
            self.open(repo, group);
            if let Some(previous) = keep_active {
                self.edit(|s| match s.index_of(&previous) {
                    Some(i) => s.activate(i),
                    None => false,
                });
            }
            if !remember {
                self.edit(|s| {
                    s.tabs.retain(|t| same_repo_path(&t.repo_path, repo));
                    if !s.tabs.is_empty() {
                        s.activate(0);
                    }
                    true
                });
            }
        } else if !remember {
            self.edit(|s| {
                let had = !s.tabs.is_empty();
                s.tabs.clear();
                had
            });
        }
        if let Some(parent) = last_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&last_file, &self.session);
    }

    // ---- the lists beside the session ----------------------------------------------------------------

    pub fn config_dir(&self) -> Option<&Path> {
        self.paths.as_ref().map(|p| p.config_dir())
    }

    /// Stars or un-stars `path`; whether it is a favorite afterwards.
    pub fn toggle_favorite(&self, path: &Path) -> bool {
        let Some(dir) = self.config_dir() else {
            return false;
        };
        let file = FavoriteRepos::file_in(dir);
        let mut favorites = FavoriteRepos::load(&file);
        let name = RecentRepos::load(&RecentRepos::file_in(dir))
            .iter()
            .find(|r| r.path == path)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| name_for(path));
        let now = favorites.toggle(path, &name);
        let _ = favorites.save(&file);
        now
    }

    pub fn favorites(&self) -> FavoriteRepos {
        self.config_dir()
            .map(|d| FavoriteRepos::load(&FavoriteRepos::file_in(d)))
            .unwrap_or_default()
    }

    pub fn recents(&self) -> RecentRepos {
        self.config_dir()
            .map(|d| RecentRepos::load(&RecentRepos::file_in(d)))
            .unwrap_or_default()
    }

    /// Loads both lists and writes back what a stored file got wrong: spellings of one directory
    /// collapsed, and recent entries whose folder is gone dropped (a gone favorite stays: starring was
    /// deliberate).
    pub fn tidy_lists(&self) -> (FavoriteRepos, RecentRepos) {
        let Some(dir) = self.config_dir() else {
            return Default::default();
        };
        let (ff, rf) = (FavoriteRepos::file_in(dir), RecentRepos::file_in(dir));
        let mut favorites = FavoriteRepos::load(&ff);
        if favorites.dedupe() > 0 {
            let _ = favorites.save(&ff);
        }
        let mut recents = RecentRepos::load(&rf);
        if recents.dedupe() + recents.prune_missing() > 0 {
            let _ = recents.save(&rf);
        }
        (favorites, recents)
    }

    /// Forgets `path` in the recent list.
    pub fn forget_recent(&self, path: &Path) {
        if let Some(dir) = self.config_dir() {
            let file = RecentRepos::file_in(dir);
            let mut recents = RecentRepos::load(&file);
            if recents.remove(path) {
                let _ = recents.save(&file);
            }
        }
    }

    /// Forgets `path` in the recent list and the favorites. Open tabs and the disk are untouched.
    pub fn forget_everywhere(&self, path: &Path) {
        self.forget_recent(path);
        if let Some(dir) = self.config_dir() {
            let file = FavoriteRepos::file_in(dir);
            let mut favorites = FavoriteRepos::load(&file);
            if favorites.remove(path) {
                let _ = favorites.save(&file);
            }
        }
    }

    /// Empties the recent list.
    pub fn clear_recent(&self) {
        if let Some(dir) = self.config_dir() {
            let file = RecentRepos::file_in(dir);
            let mut recents = RecentRepos::load(&file);
            recents.repos.clear();
            let _ = recents.save(&file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, SessionStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = SessionStore::new(Some(ConfigPaths::for_dir(dir.path())), "main");
        (dir, s)
    }

    fn paths(s: &SessionStore) -> Vec<String> {
        s.tabs()
            .iter()
            .map(|t| t.path.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn open_focuses_an_existing_tab_and_close_goes_by_path() {
        let (_d, s) = store();
        s.open(Path::new("/r/a"), false);
        s.open(Path::new("/r/b"), false);
        s.open(Path::new("/r/a"), false);
        assert_eq!(paths(&s), ["/r/a", "/r/b"]);
        assert_eq!(s.active_path(), Some(PathBuf::from("/r/a")));
        s.close(&[PathBuf::from("/r/a")]);
        assert_eq!(paths(&s), ["/r/b"]);
    }

    #[test]
    fn move_and_activate_persist() {
        let (_d, s) = store();
        for p in ["/r/a", "/r/b", "/r/c"] {
            s.open(Path::new(p), false);
        }
        s.move_tab(2, 0, false);
        assert_eq!(paths(&s), ["/r/c", "/r/a", "/r/b"]);
        s.activate(1);
        assert_eq!(s.active_path(), Some(PathBuf::from("/r/a")));
    }

    #[test]
    fn a_launch_without_remember_keeps_only_the_launch_repository() {
        let (_d, s) = store();
        s.open(Path::new("/r/a"), false);
        s.open(Path::new("/r/b"), false);
        s.restore_launch(Some(Path::new("/r/b")), false, true, true, false);
        assert_eq!(paths(&s), ["/r/b"]);
        s.restore_launch(None, false, true, true, false);
        assert!(s.tabs().is_empty());
    }

    #[test]
    fn a_launch_with_remember_restores_the_last_session_and_adds_the_launch_repository() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::for_dir(dir.path());
        let old = SessionStore::new(Some(paths.clone()), "old");
        old.open(Path::new("/r/a"), false);
        old.open(Path::new("/r/b"), false);
        old.restore_launch(None, true, true, true, false);
        let new = SessionStore::new(Some(paths), "new");
        new.restore_launch(Some(Path::new("/r/c")), true, true, true, false);
        assert_eq!(
            new.tabs()
                .iter()
                .map(|t| t.path.clone())
                .collect::<Vec<_>>(),
            [
                PathBuf::from("/r/a"),
                PathBuf::from("/r/b"),
                PathBuf::from("/r/c")
            ]
        );
        assert_eq!(new.active_path(), Some(PathBuf::from("/r/c")));
        // A named session does not borrow another session's tabs.
        let named = SessionStore::new(Some(ConfigPaths::for_dir(dir.path())), "named");
        named.restore_launch(Some(Path::new("/r/z")), true, false, true, false);
        assert_eq!(named.tabs().len(), 1);
    }

    #[test]
    fn a_launch_that_does_not_activate_keeps_the_active_tab() {
        let (_d, s) = store();
        s.open(Path::new("/r/a"), false);
        s.open(Path::new("/r/b"), false);
        s.activate(0);
        s.restore_launch(Some(Path::new("/r/c")), true, true, false, false);
        assert_eq!(s.active_path(), Some(PathBuf::from("/r/a")));
        assert_eq!(s.tabs().len(), 3);
    }

    #[test]
    fn favorites_toggle_and_forgetting_leaves_the_rest() {
        let (_d, s) = store();
        assert!(s.toggle_favorite(Path::new("/r/a")));
        assert!(s.favorites().contains(Path::new("/r/a")));
        s.forget_everywhere(Path::new("/r/a"));
        assert!(!s.favorites().contains(Path::new("/r/a")));
    }

    #[test]
    fn no_config_folder_persists_nothing() {
        let s = SessionStore::new(None, "x");
        s.open(Path::new("/r/a"), false);
        assert!(s.tabs().is_empty());
    }
}
