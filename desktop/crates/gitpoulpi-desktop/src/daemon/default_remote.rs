//! The remote the user chose as this repository's default ("Set as default remote"): kept in the
//! repository's state file, where the terminal UI keeps it too, and read by Push and the link to a remote.

use std::path::Path;

use gitpoulpi_session::RepoState;

fn state_path(root: &Path) -> std::path::PathBuf {
    gitpoulpi_link::repo_state_path::repo_state_path(root)
}

/// The chosen default remote of the repository at `root`, if there is one.
pub fn load(root: &Path) -> Option<String> {
    RepoState::load(&state_path(root))
        .ok()
        .and_then(|s| s.default_remote)
}

/// Chooses (or, with `None`, forgets) the default remote, leaving the rest of the state file alone.
pub fn save(root: &Path, chosen: Option<&str>) {
    let path = state_path(root);
    let mut state = RepoState::load(&path).unwrap_or_default();
    state.default_remote = chosen.map(str::to_string);
    let _ = state.save(&path);
}
