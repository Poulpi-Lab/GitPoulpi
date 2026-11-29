//! The Sequences page's writers: what a commit, a removal and a reorder write
//! to `config.toml` and to the repository's sequences file, and the shortcut
//! that follows a renamed id.
//!
//! The trust of the repository's file around an edit (read before, restore
//! after) stays with the frontend, which knows its trust store; these writers
//! only touch the files, then the frontend reloads its config, its registry
//! and its keymap.

use gitpoulpi_config::sequences::{self as seqs, Scope, SequenceDef, KEYBINDINGS_CONTEXT};
use gitpoulpi_config::{reset_keybinding_in_file, set_keybinding_in_file};
use gitpoulpi_i18n::msg::settings_sequences as t;
use std::path::Path;

/// Where the writers write.
#[derive(Debug, Clone, Copy)]
pub struct WriteCtx<'a> {
    /// The `config.toml` that holds installation and machine sequences and
    /// the keybindings.
    pub config_file: &'a Path,
    /// The repository folder when it is one (a repository sequence needs it).
    pub repo: Option<&'a Path>,
    /// This installation's id.
    pub install_id: &'a str,
}

/// `[keybindings.sequence] <id>` as the file has it (a string or a list).
pub fn chords_in_file(path: &Path, id: &str) -> Vec<String> {
    // Through the loader: the bindings live in `tui.toml` once it exists.
    gitpoulpi_config::Config::load(path)
        .ok()
        .and_then(|c| {
            c.keybindings
                .get(KEYBINDINGS_CONTEXT, id)
                .map(<[String]>::to_vec)
        })
        .unwrap_or_default()
}

/// Writes `new` where its scope says, replacing `old` (renamed or moved to
/// the other storage), and moves the shortcut with a renamed id. `Err` is the
/// message to show.
pub fn commit(
    cx: &WriteCtx,
    old: Option<&SequenceDef>,
    new: &mut SequenceDef,
) -> Result<(), String> {
    if new.scope == Scope::Repo && cx.repo.is_none() {
        return Err(t::NO_REPO.get().into());
    }
    if new.scope != Scope::Installation {
        new.owner = None;
    }
    let path = cx.config_file;
    let id_changed = old.is_some_and(|o| o.id != new.id);
    let repo_changed = old.is_some_and(|o| (o.scope == Scope::Repo) != (new.scope == Scope::Repo));
    let chords = match old {
        Some(o) if id_changed => chords_in_file(path, &o.id),
        _ => Vec::new(),
    };
    if let Some(o) = old.filter(|_| id_changed || repo_changed) {
        seqs::remove_sequence(o.scope, &o.id, path, cx.repo).map_err(t::write_failed)?;
    }
    seqs::save_sequence(new, path, cx.install_id, cx.repo).map_err(t::write_failed)?;
    if let Some(o) = old {
        // The key follows an id; a repository sequence has none yet.
        if id_changed || (repo_changed && new.scope == Scope::Repo) {
            let _ = reset_keybinding_in_file(path, KEYBINDINGS_CONTEXT, &o.id);
            if id_changed && new.scope != Scope::Repo && !chords.is_empty() {
                let _ = set_keybinding_in_file(path, KEYBINDINGS_CONTEXT, &new.id, &chords);
            }
        }
    }
    Ok(())
}

/// Removes `def` from its storage and drops its shortcut.
pub fn remove(cx: &WriteCtx, def: &SequenceDef) -> Result<(), String> {
    seqs::remove_sequence(def.scope, &def.id, cx.config_file, cx.repo).map_err(t::write_failed)?;
    let _ = reset_keybinding_in_file(cx.config_file, KEYBINDINGS_CONTEXT, &def.id);
    Ok(())
}

/// Writes the new order of the installation's and the repository's ids (from
/// [`super::reorder_ids`]).
pub fn reorder(
    cx: &WriteCtx,
    installation_ids: &[String],
    repo_ids: &[String],
) -> Result<(), String> {
    seqs::reorder_sequences(Scope::Installation, installation_ids, cx.config_file, None)
        .and_then(|_| seqs::reorder_sequences(Scope::Repo, repo_ids, cx.config_file, cx.repo))
        .map(|_| ())
        .map_err(t::write_failed)
}
