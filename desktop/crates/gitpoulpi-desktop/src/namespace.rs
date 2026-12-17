//! The desktop's own daemon namespace, so the desktop and the terminal UI are two separate programs.
//!
//! Both programs find their daemons through the port files of one folder: `ConfigPaths::sessions_dir`,
//! `sessions/env/<environment>`, the environment being the installation's (`installation::environment`).
//! Two builds of one installation share it: a checkout's `target/release/gitpoulpi` and its
//! `desktop/target/release/gitpoulpi-desktop` are both the dev installation of that checkout
//! (`installation::identify`), and a release folder may hold both programs. Sharing it broke the terminal
//! UI while a desktop window was open:
//!
//! * `gitpoulpi launch` (what the terminal UI's shortcuts run) lists the windows of every session of that
//!   folder and raises the one focused last instead of starting a terminal: the desktop window registers
//!   there as a viewer, so a click on the terminal UI's shortcut brought the desktop forward and never
//!   started the terminal UI. `--add` and the folder menu joined the desktop window the same way.
//! * Both programs derive the same default session name for a folder, so they shared a daemon, and a
//!   daemon of another build is taken over (`gitpoulpi_link`'s `takeover_stale_daemon`: it is asked to shut
//!   down, or its jobs block the start with a build mismatch error): a dev desktop and an older terminal UI
//!   stopped each other's daemon.
//!
//! [`enter`] gives this process the environment `<environment>-desktop` (`GITPOULPI_ENV`, read by every
//! `ConfigPaths::discover`), first thing in `main`: the desktop's port files, tab lists and daemons live
//! in a folder the terminal UI never reads, and the desktop never sees the terminal UI's. Programs the
//! desktop starts (a terminal, an AI agent and its `gitpoulpi mcp`) inherit it, so an agent the desktop
//! opened still shows things in the desktop window.

use std::path::Path;

use gitpoulpi_config::installation::ENV_OVERRIDE_ENV;
use gitpoulpi_config::ConfigPaths;

/// The word that marks the desktop's environment.
pub const MARK: &str = "desktop";

/// Whether `env` is already a desktop environment (a desktop started by another desktop inherits it).
pub fn is_desktop(env: &str) -> bool {
    env == MARK || env.ends_with(&format!("-{MARK}"))
}

/// The desktop's environment for the installation's `base` one (`None`: the flat layout of a config
/// folder named by `GITPOULPI_CONFIG_DIR`, which then gets a desktop environment of its own).
pub fn env_for(base: Option<&str>) -> String {
    match base.map(str::trim).filter(|b| !b.is_empty()) {
        None => MARK.to_string(),
        Some(b) if is_desktop(b) => b.to_string(),
        Some(b) => format!("{b}-{MARK}"),
    }
}

/// Moves this process into the desktop's environment. Call it once, first thing in `main`, before any
/// thread starts (it sets a process environment variable). The first start in it copies the tab lists of
/// the installation's environment (never moves them), so an existing desktop keeps its tabs.
pub fn enter() {
    let before = ConfigPaths::discover();
    let base = before.as_ref().and_then(|p| p.env().map(str::to_owned));
    let env = env_for(base.as_deref());
    std::env::set_var(ENV_OVERRIDE_ENV, &env);
    if let (Some(before), Some(after)) = (before, ConfigPaths::discover()) {
        if base.as_deref() != Some(env.as_str()) {
            seed(&before.sessions_dir(), &after.sessions_dir());
        }
    }
}

/// Copies the tab lists (`*.toml`) and `last-session` of `from` into `to` when `to` does not exist yet
/// (once: a later start finds the folder). Never a port, token or pid file: those name a running daemon of
/// the other program. Best effort.
pub fn seed(from: &Path, to: &Path) {
    if to.exists() || !from.is_dir() || std::fs::create_dir_all(to).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        let wanted = path.extension().is_some_and(|e| e == "toml")
            || path.file_name().is_some_and(|n| n == "last-session");
        if let (true, Some(name)) = (wanted && path.is_file(), path.file_name()) {
            let _ = std::fs::copy(&path, to.join(name));
        }
    }
    // The flat layout's copy (`ConfigPaths::seed_env_from_legacy`) is not wanted on top of these.
    let _ = std::fs::write(to.join(".seeded"), "");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_environment_is_the_installations_with_a_mark() {
        assert_eq!(
            env_for(Some("ac58018e5c1008fa")),
            "ac58018e5c1008fa-desktop"
        );
        assert_eq!(env_for(None), "desktop");
        assert_eq!(env_for(Some("  ")), "desktop");
        // A desktop started by another desktop (a terminal it opened) keeps it: no `-desktop-desktop`.
        assert_eq!(env_for(Some("abc-desktop")), "abc-desktop");
        assert_eq!(env_for(Some("desktop")), "desktop");
        assert!(!is_desktop("ac58018e5c1008fa"));
    }

    #[test]
    fn the_first_start_copies_the_tab_lists_and_never_a_running_daemons_files() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to) = (tmp.path().join("base"), tmp.path().join("base-desktop"));
        std::fs::create_dir_all(&from).unwrap();
        for name in [
            "work.toml",
            "last-session",
            "work.port",
            "work.token",
            "work.pid",
        ] {
            std::fs::write(from.join(name), name).unwrap();
        }
        seed(&from, &to);
        let mut names: Vec<String> = std::fs::read_dir(&to)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, [".seeded", "last-session", "work.toml"]);
        // Once: a later start leaves the folder alone.
        std::fs::write(from.join("other.toml"), "x").unwrap();
        seed(&from, &to);
        assert!(!to.join("other.toml").exists());
    }
}
