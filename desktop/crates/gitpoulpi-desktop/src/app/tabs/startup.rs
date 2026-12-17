//! Which tab a start opens on (`general.startup_tab_in_repo`, `general.startup_tab_outside_repo`,
//! `general.startup_tab_launcher`), the terminal UI's rule restated over the shared config types (its
//! `startup_tab.rs` is private to that crate). A pure function of the launch facts and the settings.
//! The Radar is not part of the desktop yet, so a start that asks for it opens Home.

use std::path::PathBuf;

use gitpoulpi_config::{GeneralConfig, StartupTab};

/// What the start folder, the command line and the saved session say.
#[derive(Debug, Clone, Default)]
pub struct LaunchFacts {
    /// The git work tree the start folder (or the path argument) is in.
    pub in_repo: Option<PathBuf>,
    /// A repository path was given on the command line: that repository is opened whatever the
    /// settings say.
    pub explicit_repo: bool,
    /// Started from a desktop or Start menu shortcut.
    pub launcher: bool,
    /// `general.remember_tabs`: without it nothing is "last".
    pub remember: bool,
    /// The repository tab that was active when the session last quit, if it is still a repository.
    pub last: Option<PathBuf>,
}

/// What the window opens on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// This repository's tab.
    Repo(PathBuf),
    /// The Home tab.
    Home,
}

/// The setting that applies to this start: a launcher start wins, then the start folder decides.
pub fn setting_for(facts: &LaunchFacts, general: &GeneralConfig) -> StartupTab {
    if facts.launcher {
        general.startup_tab_launcher
    } else if facts.in_repo.is_some() {
        general.startup_tab_in_repo
    } else {
        general.startup_tab_outside_repo
    }
}

/// The tab to open on.
pub fn decide(facts: &LaunchFacts, general: &GeneralConfig) -> Start {
    if facts.explicit_repo {
        return facts.in_repo.clone().map_or(Start::Home, Start::Repo);
    }
    let last = || {
        facts
            .last
            .clone()
            .filter(|_| facts.remember)
            .map_or(Start::Home, Start::Repo)
    };
    match setting_for(facts, general) {
        StartupTab::CurrentRepo => facts.in_repo.clone().map_or_else(last, Start::Repo),
        StartupTab::Last => last(),
        StartupTab::Home | StartupTab::Radar => Start::Home,
    }
}

/// What a start was asked: the command line and how it was started.
#[derive(Debug, Clone, Default)]
pub struct Launch {
    /// The repository (or a folder inside one) from the command line, else the current directory.
    pub repo: PathBuf,
    /// A path was given on the command line.
    pub explicit_repo: bool,
    /// `--session NAME`; the repository's default session (the one the terminal UI and the CLI use for
    /// it) when absent.
    pub session: Option<String>,
    /// Started from a desktop or Start menu shortcut.
    pub launcher: bool,
}

/// What the window opens with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub session: String,
    /// The session's tabs in order (those that are still repositories).
    pub tabs: Vec<PathBuf>,
    /// The tab to show first; the Home when `None`.
    pub start: Option<PathBuf>,
}

/// The terminal UI's launch: the session's tabs are restored (seeded from the last session when
/// `general.remember_tabs` is on and the session is implicit), the start repository is added as a tab,
/// and the start settings pick the tab to show. The launch repository only becomes the active tab when the
/// start opens on it.
pub fn plan(
    paths: Option<gitpoulpi_config::ConfigPaths>,
    general: &GeneralConfig,
    launch: &Launch,
) -> Plan {
    use super::store::{is_repository, SessionStore};
    let session = launch
        .session
        .clone()
        .unwrap_or_else(|| gitpoulpi_config::default_session_name(&launch.repo));
    let store = SessionStore::new(paths, session.clone());
    let root = crate::daemon::find_root(&launch.repo).filter(|r| is_repository(r));
    let group = general.group_worktree_tabs;
    store.restore_launch(
        root.as_deref(),
        general.remember_tabs,
        launch.session.is_none(),
        false,
        group,
    );
    let facts = LaunchFacts {
        in_repo: root.clone(),
        explicit_repo: launch.explicit_repo,
        launcher: launch.launcher,
        remember: general.remember_tabs,
        last: store.active_path().filter(|p| is_repository(p)),
    };
    let start = match decide(&facts, general) {
        Start::Repo(p) => {
            store.open(&p, group);
            Some(p)
        }
        Start::Home => None,
    };
    let mut tabs: Vec<PathBuf> = store
        .tabs()
        .into_iter()
        .map(|t| t.path)
        .filter(|p| is_repository(p))
        .collect();
    if let Some(p) = &start {
        if !tabs.iter().any(|t| gitpoulpi_session::same_repo_path(t, p)) {
            tabs.push(p.clone());
        }
    }
    Plan {
        session,
        tabs,
        start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        PathBuf::from("/work/alpha")
    }

    fn beta() -> PathBuf {
        PathBuf::from("/work/beta")
    }

    fn facts() -> LaunchFacts {
        LaunchFacts {
            in_repo: Some(repo()),
            remember: true,
            last: Some(beta()),
            ..LaunchFacts::default()
        }
    }

    fn general(in_repo: StartupTab, outside: StartupTab, launcher: StartupTab) -> GeneralConfig {
        GeneralConfig {
            startup_tab_in_repo: in_repo,
            startup_tab_outside_repo: outside,
            startup_tab_launcher: launcher,
            ..GeneralConfig::default()
        }
    }

    #[test]
    fn the_defaults_open_the_current_repository_or_home() {
        let g = GeneralConfig::default();
        assert_eq!(decide(&facts(), &g), Start::Repo(repo()));
        let outside = LaunchFacts {
            in_repo: None,
            ..facts()
        };
        assert_eq!(decide(&outside, &g), Start::Home);
        let launcher = LaunchFacts {
            launcher: true,
            in_repo: None,
            ..facts()
        };
        assert_eq!(decide(&launcher, &g), Start::Repo(beta()));
    }

    #[test]
    fn an_explicit_repository_wins_over_every_setting() {
        let g = general(StartupTab::Home, StartupTab::Home, StartupTab::Home);
        let f = LaunchFacts {
            explicit_repo: true,
            ..facts()
        };
        assert_eq!(decide(&f, &g), Start::Repo(repo()));
    }

    #[test]
    fn last_needs_remember_tabs_and_a_known_tab() {
        let g = general(StartupTab::Last, StartupTab::Last, StartupTab::Last);
        assert_eq!(decide(&facts(), &g), Start::Repo(beta()));
        let forgetful = LaunchFacts {
            remember: false,
            ..facts()
        };
        assert_eq!(decide(&forgetful, &g), Start::Home);
        let none = LaunchFacts {
            last: None,
            ..facts()
        };
        assert_eq!(decide(&none, &g), Start::Home);
    }

    #[test]
    fn home_and_radar_open_home() {
        let g = general(StartupTab::Home, StartupTab::Radar, StartupTab::Home);
        assert_eq!(decide(&facts(), &g), Start::Home);
        let outside = LaunchFacts {
            in_repo: None,
            ..facts()
        };
        assert_eq!(decide(&outside, &g), Start::Home);
    }
}
