//! Workspaces on disk live in `gitpoulpi_link::workspaces_store` (shared with
//! the desktop frontend); this file keeps the test that reads the terminal
//! UI's own search and Radar scopes.

pub(crate) use gitpoulpi_link::workspaces_store::*;

#[cfg(all(test, feature = "global-search"))]
mod tests {
    use super::*;
    use crate::session_store::load_session_in;
    use gitpoulpi_session::Workspaces;
    use std::path::{Path, PathBuf};

    fn repo(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::create_dir_all(p.join(".git")).unwrap();
        p
    }

    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (repo(dir.path(), "a"), repo(dir.path(), "b"));
        let mut all = Workspaces::default();
        let acme = all.create("Acme"); // i18n-english
        acme.add_repo(&a, None);
        acme.add_repo(&b, None);
        save_in(dir.path(), &all);
        (dir, a, b)
    }

    /// The workspace search and the Radar read the session file the swap
    /// writes: with a workspace active their scope is its repositories, and
    /// after leaving it, the open tabs.
    #[test]
    fn the_search_and_radar_scopes_follow_the_active_workspace() {
        let (dir, a, b) = setup();
        let other = repo(dir.path(), "other");
        let (file, mut s) = load_session_in(dir.path(), "s");
        s.open(&other);
        s.save(&file).unwrap();
        let tab = crate::repo_switcher::RepoTab {
            path: other.clone(),
            name: "other".into(),
            branch: None,
        };
        switch_in(dir.path(), "s", Some("acme"));
        let scope =
            crate::workspace_search::search_scope_in(dir.path(), "s", std::slice::from_ref(&tab));
        assert_eq!(scope.workspace.as_deref(), Some("Acme"));
        let roots: Vec<_> = scope.repos.iter().map(|r| r.path.clone()).collect();
        assert_eq!(roots.len(), 2);
        assert!(roots
            .iter()
            .any(|p| gitpoulpi_session::same_repo_path(p, &a)));
        assert!(roots
            .iter()
            .any(|p| gitpoulpi_session::same_repo_path(p, &b)));
        #[cfg(all(feature = "hosting", feature = "radar"))]
        {
            let (name, repos) = crate::radar::scope::radar_scope_in(dir.path(), "s");
            assert_eq!(repos.len(), 2, "{name}");
        }
        switch_in(dir.path(), "s", None);
        let scope =
            crate::workspace_search::search_scope_in(dir.path(), "s", std::slice::from_ref(&tab));
        assert_eq!(scope.workspace, None);
        assert_eq!(scope.repos.len(), 1);
    }
}
