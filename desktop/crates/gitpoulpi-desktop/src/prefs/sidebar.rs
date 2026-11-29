//! Which left-pane sections are hidden, and whose choice that is.
//!
//! A repository has its own set (its state file) when the user made one; otherwise it follows the
//! default (`ui.sidebar_sections_hidden`). Under `ui.sidebar_sections_scope = global` the default is the
//! only set, and every change writes it. The repository's own choice is kept for when the setting is
//! switched back. The same rules the terminal UI follows (`sections_scope.rs`).

use std::collections::HashSet;
use std::path::Path;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::refs_sections::{hidden_from_names, hidden_to_names};
use gitpoulpi_config::SidebarSectionsScope;
use gitpoulpi_session::RepoState;
use gpui_kit::App;

use super::PrefsStore;

fn state_path(root: &Path) -> std::path::PathBuf {
    gitpoulpi_link::repo_state_path::repo_state_path(root)
}

/// `ui.sidebar_sections_scope` is `global`.
pub fn is_global(cx: &App) -> bool {
    PrefsStore::get(cx).ui().sidebar_sections_scope == SidebarSectionsScope::Global
}

fn default_set(cx: &App) -> HashSet<SidebarSection> {
    hidden_from_names(&PrefsStore::get(cx).ui().sidebar_sections_hidden)
}

fn own_of(root: &Path) -> Option<Vec<String>> {
    RepoState::load(&state_path(root))
        .ok()
        .and_then(|s| s.sidebar_sections_hidden)
}

fn save_own(root: &Path, own: Option<Vec<String>>) {
    let path = state_path(root);
    let mut state = RepoState::load(&path).unwrap_or_default();
    state.sidebar_sections_hidden = own;
    let _ = state.save(&path);
}

/// Writes the default after the current update (it re-reads every window's settings, which cannot
/// happen while a window's state is being updated).
fn save_default(cx: &mut App, set: &HashSet<SidebarSection>) -> Result<(), String> {
    let names = hidden_to_names(set);
    cx.defer(move |cx| {
        if let Err(why) = PrefsStore::set_list(cx, "ui.sidebar_sections_hidden", &names) {
            crate::commands::status::set(cx, why);
        }
    });
    Ok(())
}

/// The set the pane is painted from for the repository at `root`.
pub fn effective(cx: &App, root: &Path) -> HashSet<SidebarSection> {
    if is_global(cx) {
        return default_set(cx);
    }
    own_of(root)
        .map(|names| hidden_from_names(&names))
        .unwrap_or_else(|| default_set(cx))
}

/// A toggle was made: `set` is stored where the scope says (the default when global, else the
/// repository's own).
pub fn store(cx: &mut App, root: &Path, set: &HashSet<SidebarSection>) -> Result<(), String> {
    if is_global(cx) {
        save_default(cx, set)
    } else {
        save_own(root, Some(hidden_to_names(set)));
        Ok(())
    }
}

/// "Reset to default": the repository's own choice is dropped (under `global`, every section shows).
/// Returns the set now on screen.
pub fn reset(cx: &mut App, root: &Path) -> Result<HashSet<SidebarSection>, String> {
    if is_global(cx) {
        let none = HashSet::new();
        save_default(cx, &none)?;
        Ok(none)
    } else {
        save_own(root, None);
        Ok(default_set(cx))
    }
}

/// "Use for all repositories": `set` becomes the default (and this repository's own).
pub fn use_for_all(cx: &mut App, root: &Path, set: &HashSet<SidebarSection>) -> Result<(), String> {
    save_default(cx, set)?;
    if !is_global(cx) {
        save_own(root, Some(hidden_to_names(set)));
    }
    Ok(())
}
