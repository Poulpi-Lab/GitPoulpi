//! Which left-pane sections are hidden, and whose choice that is.
//!
//! A repository has its own set (its state file) when the user made one; otherwise it follows the
//! default (`ui.sidebar_sections_hidden`). Under `ui.sidebar_sections_scope = global` the default is the
//! only set, and every change writes it. The repository's own choice is kept for when the setting is
//! switched back. The rules are the terminal UI's own (`gitpoulpi_app::sections_scope`).

use std::collections::HashSet;
use std::path::Path;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::refs_sections::{hidden_from_names, hidden_to_names};
use gitpoulpi_app::sections_scope::{load_own, save_own, SectionsScope};
use gitpoulpi_config::SidebarSectionsScope;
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
    load_own(&state_path(root))
}

/// The scope for the repository at `root`, and the set it paints.
fn resolve(cx: &App, root: &Path) -> (HashSet<SidebarSection>, SectionsScope) {
    SectionsScope::resolve(default_set(cx), own_of(root).as_deref(), is_global(cx))
}

/// Writes what `scope` changed: the default after the current update (it re-reads every window's
/// settings, which cannot happen while a window's state is being updated), the repository's own now.
fn save_changes(cx: &mut App, root: &Path, scope: &mut SectionsScope) {
    let (default, own) = scope.take_changes();
    if let Some(own) = own {
        save_own(&state_path(root), own);
    }
    if let Some(set) = default {
        let names = hidden_to_names(&set);
        cx.defer(move |cx| {
            if let Err(why) = PrefsStore::set_list(cx, "ui.sidebar_sections_hidden", &names) {
                crate::commands::status::set(cx, why);
            }
        });
    }
}

/// The set the pane is painted from for the repository at `root`.
pub fn effective(cx: &App, root: &Path) -> HashSet<SidebarSection> {
    resolve(cx, root).0
}

/// A toggle was made: `set` is stored where the scope says (the default when global, else the
/// repository's own).
pub fn store(cx: &mut App, root: &Path, set: &HashSet<SidebarSection>) -> Result<(), String> {
    let (_, mut scope) = resolve(cx, root);
    scope.touch(set);
    save_changes(cx, root, &mut scope);
    Ok(())
}

/// "Reset to default": the repository's own choice is dropped (under `global`, every section shows).
/// Returns the set now on screen.
pub fn reset(cx: &mut App, root: &Path) -> Result<HashSet<SidebarSection>, String> {
    let (mut hidden, mut scope) = resolve(cx, root);
    scope.reset(&mut hidden);
    save_changes(cx, root, &mut scope);
    Ok(hidden)
}

/// "Use for all repositories": `set` becomes the default (and this repository's own).
pub fn use_for_all(cx: &mut App, root: &Path, set: &HashSet<SidebarSection>) -> Result<(), String> {
    let (_, mut scope) = resolve(cx, root);
    scope.use_for_all(set);
    save_changes(cx, root, &mut scope);
    Ok(())
}
