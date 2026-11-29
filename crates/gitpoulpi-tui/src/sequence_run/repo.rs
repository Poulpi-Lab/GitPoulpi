//! The repository's own sequences (`.gitpoulpi/sequences.toml`) in the
//! window. The watch itself (what the active repository's file holds, whether
//! the user trusted exactly that, the notice) is
//! `gitpoulpi_link::sequence_repo::RepoSequenceWatch`, shared by every
//! frontend; this module is the terminal's process-wide instance of it plus
//! what follows a re-read: the registry and the keymap (`registry::rebuild`)
//! and a redraw.
//!
//! The window calls [`sync`] once a frame with its repository's root: it
//! looks at two file stamps and re-reads only when one moved, so a file that
//! changed under a running window asks again within a frame.

use super::registry;
use gitpoulpi_config::sequences::SequenceDef;
pub(crate) use gitpoulpi_link::sequence_repo::Notice;
use gitpoulpi_link::sequence_repo::{self as watch, RepoSequenceWatch};
use std::path::{Path, PathBuf};

/// The active repository's file, as this window last read it. One slot per
/// process; unit tests get one per thread, like the registry beside it.
#[cfg(not(test))]
static REPO: std::sync::Mutex<RepoSequenceWatch> =
    std::sync::Mutex::new(RepoSequenceWatch::new(state_file));

#[cfg(test)]
thread_local! {
    static REPO: std::cell::RefCell<RepoSequenceWatch> =
        const { std::cell::RefCell::new(RepoSequenceWatch::new(state_file)) };
}

fn with<R>(f: impl FnOnce(&mut RepoSequenceWatch) -> R) -> R {
    #[cfg(not(test))]
    {
        f(&mut REPO.lock().unwrap_or_else(|e| e.into_inner()))
    }
    #[cfg(test)]
    {
        REPO.with(|r| f(&mut r.borrow_mut()))
    }
}

fn state_file(root: &Path) -> PathBuf {
    // Unit tests never read the machine's config.
    #[cfg(test)]
    {
        gitpoulpi_session::RepoState::path_for(root, ".gitpoulpi")
    }
    #[cfg(not(test))]
    {
        crate::fold_state::state_path(root)
    }
}

/// Once a frame: follows `root` and its file. Cheap (two `stat`s) unless
/// something moved.
pub(crate) fn sync(root: &Path) {
    if with(|w| w.sync(root)) {
        changed();
    }
}

/// Re-reads the file for `root` now and tells the registry (and, in a
/// running window, the keymap).
#[cfg(test)]
pub(crate) fn load(root: &Path) {
    with(|w| w.load(root));
    changed();
}

fn changed() {
    registry::rebuild();
    crate::redraw::poke();
}

/// The repository sequences that may be offered: the file's, when trusted.
pub(crate) fn trusted_defs() -> Vec<SequenceDef> {
    with(|w| w.trusted_defs())
}

/// The trusted sequences of `root` read from disk right now (what a run
/// starts from: what runs is what is trusted at that moment).
pub(crate) fn fresh_trusted(root: &Path) -> Vec<SequenceDef> {
    watch::fresh_trusted(root, state_file)
}

/// The question to ask, when there is one for the active repository.
pub(crate) fn notice() -> Option<Notice> {
    with(|w| w.notice())
}

/// The file waits for an answer (ignored or not): what the palette commands
/// need.
pub(crate) fn pending() -> Option<Notice> {
    with(|w| w.pending())
}

/// The file's sequences, for the review (trusted or not).
pub(crate) fn reviewed() -> Vec<SequenceDef> {
    with(|w| w.reviewed())
}

/// Hides the notice until the file changes (or the window restarts).
pub(crate) fn ignore() {
    with(|w| w.ignore());
    crate::redraw::poke();
}

/// Trusts the file as it is on disk now. Returns the number of sequences
/// trusted, or why it could not be saved.
pub(crate) fn trust() -> Result<usize, String> {
    let done = with(|w| w.trust());
    if done.as_ref().is_ok_and(|n| *n > 0) {
        changed();
    }
    done
}

/// Whether the user's own edit of the file may count as trusted.
pub(crate) fn trusted_before_edit(root: &Path) -> bool {
    watch::trusted_before_edit(root, state_file)
}

/// After the user wrote the file in Settings: trusts it again when it was
/// trusted before the edit.
pub(crate) fn retrust_after_edit(root: &Path, was_trusted: bool) {
    with(|w| w.retrust_after_edit(root, was_trusted));
    changed();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn write(root: &Path, text: &str) {
        let file = gitpoulpi_config::sequences::repo_file(root);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    const ONE: &str = "[[sequences]]\nid = \"ship\"\nname = \"Ship it\"\n[[sequences.steps]]\nrun = \"stage_all\"\n";

    #[test]
    fn only_a_trusted_file_reaches_the_registry_and_so_the_palette_and_the_keys() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ONE);
        load(dir.path());
        let config = gitpoulpi_config::Config::default();
        registry::refresh(&config, "x");
        assert_eq!(registry::slot_of("ship"), None, "untrusted: not offered");
        trust().unwrap();
        registry::refresh(&config, "x");
        let slot = registry::slot_of("ship").expect("trusted: offered");
        assert_eq!(registry::info(slot).unwrap().name, "Ship it");
        write(dir.path(), &ONE.replace("stage_all", "push"));
        load(dir.path());
        registry::refresh(&config, "x");
        assert_eq!(registry::slot_of("ship"), None, "changed: asks again");
    }
}
