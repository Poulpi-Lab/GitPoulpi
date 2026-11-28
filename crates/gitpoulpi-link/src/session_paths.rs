//! Where a config folder keeps its files, and what counts as a repository
//! folder. The seams the terminal UI's session store and the Radar's scope
//! share, so a second frontend reads the same files: [`paths_in`] for the
//! layout of a config folder, [`session_file_in`] for a session's file,
//! [`is_repository`] for the guard every recording of a repository goes
//! through.

use std::path::{Path, PathBuf};

/// The paths seam for `config_dir`: the discovered paths (environment
/// layout) when `config_dir` is the real config folder, else the flat layout
/// of that folder (what the tests, which pass a temp dir, rely on).
pub fn paths_in(config_dir: &Path) -> gitpoulpi_config::ConfigPaths {
    match gitpoulpi_config::ConfigPaths::discover() {
        Some(paths) if paths.config_dir() == config_dir => paths,
        _ => gitpoulpi_config::ConfigPaths::for_dir(config_dir),
    }
}

/// The file session `session` keeps its tabs and layout in.
pub fn session_file_in(config_dir: &Path, session: &str) -> PathBuf {
    paths_in(config_dir).session_file(session)
}

/// Whether `path` *is* a repository: the root of one, not merely somewhere
/// inside one.
///
/// This guard keeps the recent list honest. The TUI falls back to the
/// working directory when no `.git` is found above it (`repo_ref_for`), so
/// recording that directory unconditionally would put a home directory in
/// the picker forever, as a repository that opens to a backend error. The
/// one place every recording goes through enforces it.
///
/// Both layouts count: an ordinary repository (`.git`, a directory, or a
/// *file* for a linked worktree) and a bare one (`HEAD` + `objects` +
/// `refs` in the directory itself), which is what `GitBackend::discover`
/// reports as `is_bare`.
pub fn is_repository(path: &Path) -> bool {
    if path.join(".git").exists() {
        return true;
    }
    path.join("HEAD").is_file() && path.join("objects").is_dir() && path.join("refs").is_dir()
}
