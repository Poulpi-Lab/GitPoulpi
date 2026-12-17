//! Which paths a working-tree section lists, the status a row shows, and the
//! discard confirmation's prompt: the rules both frontends' Unstaged/Staged
//! lists follow.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{FileStatus, StatusEntry, WorkingTree};
use gitpoulpi_i18n::msg::status_pane as msg;

use crate::palette::vocab::status_pane::StatusSection;

/// Whether this row is an unmerged path: a file git holds at stages 1/2/3
/// rather than stage 0.
///
/// Porcelain v2 reports an unmerged path with BOTH columns set (`u` records
/// become `index: Conflicted, worktree: Conflicted`, see the cli backend's
/// `status.rs`), so the naive per-column split below would list the same
/// conflicted file in Unstaged *and* Staged at once.
pub fn entry_is_conflicted(entry: &StatusEntry) -> bool {
    entry.index == Some(FileStatus::Conflicted) || entry.worktree == Some(FileStatus::Conflicted)
}

/// Splits the working tree into the two sections. A file that is
/// both staged and further modified appears in both, which is why this
/// returns paths per section instead of partitioning.
///
/// A *conflicted* file is the exception: it is pinned to the Unstaged half
/// alone. It has work left to do, "unstage this conflict" is not a
/// `GitBackend` operation, and listing it twice would show Take Ours / Take
/// Theirs rows in a section where they read as already-resolved.
///
/// `hidden_unstaged` are the old paths of unstaged moves
/// (`gitpoulpi_link::rename_pairs::RenamePairs::hidden_unstaged_sources`):
/// an unstaged move is one row, at the new path, and the deleted file it came
/// from is not listed on its own.
pub fn section_paths_hiding(
    tree: &WorkingTree,
    section: StatusSection,
    hidden_unstaged: &HashSet<&Path>,
) -> Vec<PathBuf> {
    tree.files
        .iter()
        .filter(|f| match section {
            StatusSection::Staged => f.index.is_some() && !entry_is_conflicted(f),
            StatusSection::Unstaged => {
                f.worktree.is_some() && !hidden_unstaged.contains(f.path.as_path())
            }
        })
        .map(|f| f.path.clone())
        .collect()
}

/// The status a row should show: the index status in the staged section,
/// the worktree status in the unstaged one.
pub fn entry_status(entry: &StatusEntry, section: StatusSection) -> Option<FileStatus> {
    match section {
        StatusSection::Staged => entry.index,
        // The new side of an unstaged move reads as a rename, not as a new file.
        StatusSection::Unstaged if entry.renamed_from.is_some() && entry.index.is_none() => {
            Some(FileStatus::Renamed)
        }
        StatusSection::Unstaged => entry.worktree,
    }
}

/// The confirm modal's prompt for discarding `paths`: the total count and,
/// when any are untracked, how many ("Discard 12 files (3 untracked)?").
/// Untracked is read from each path's Unstaged status in `tree`, not
/// assumed, since a caller could be asked to discard a path this working
/// tree no longer has an entry for (a race with another client).
///
/// A discard is in the undo history (untracked files included), so while
/// Undo is on the prompt says Undo brings it back, with its key; with Undo
/// off nothing is recorded and it keeps "cannot be undone".
pub fn discard_confirmation_prompt(tree: &WorkingTree, paths: &[PathBuf]) -> String {
    let untracked = paths
        .iter()
        .filter(|p| {
            tree.files
                .iter()
                .any(|f| &f.path == *p && matches!(f.worktree, Some(FileStatus::Untracked)))
        })
        .count();
    let n = paths.len() as u64;
    match (untracked, crate::undo_note::enabled()) {
        (0, true) => msg::discard_prompt_undo(n, crate::undo_note::key()),
        (0, false) => msg::discard_prompt(n),
        (_, true) => msg::discard_prompt_untracked_undo(n, untracked, crate::undo_note::key()),
        (_, false) => msg::discard_prompt_untracked(n, untracked),
    }
}

/// The heights of the `Unstaged Files` and `Staged Files` boxes in a band
/// `avail` units tall (terminal rows, or pixels on the desktop), `expanded`
/// in [`StatusSection::ORDER`]'s order; `folded` is a folded box's height
/// (its header and borders).
///
/// Two open boxes share the band equally whatever their row counts (the odd
/// unit goes to the lower one), so the `Staged Files` header stays where it
/// is while files come and go; each scrolls inside. A folded box keeps only
/// its header and the other takes the rest. In a band too short for two
/// folded boxes the upper one keeps its header first.
pub fn section_heights(avail: u32, expanded: [bool; 2], folded: u32) -> [u32; 2] {
    if avail < 2 * folded {
        let top = avail.min(folded);
        return [top, avail - top];
    }
    match expanded {
        [true, true] => [avail / 2, avail - avail / 2],
        [true, false] => [avail - folded, folded],
        [false, true] => [folded, avail - folded],
        [false, false] => [folded, folded],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_open_boxes_split_the_band_in_halves_the_odd_unit_below() {
        assert_eq!(section_heights(20, [true, true], 2), [10, 10]);
        assert_eq!(section_heights(21, [true, true], 2), [10, 11]);
        assert_eq!(section_heights(301, [true, true], 28), [150, 151]);
    }

    #[test]
    fn a_folded_box_keeps_its_header_and_the_other_takes_the_rest() {
        assert_eq!(section_heights(20, [false, true], 2), [2, 18]);
        assert_eq!(section_heights(20, [true, false], 2), [18, 2]);
        assert_eq!(section_heights(20, [false, false], 2), [2, 2]);
    }

    #[test]
    fn a_short_band_keeps_the_upper_header_first() {
        assert_eq!(section_heights(3, [true, true], 2), [2, 1]);
        assert_eq!(section_heights(1, [true, true], 2), [1, 0]);
        assert_eq!(section_heights(0, [false, true], 2), [0, 0]);
    }

    fn entry(path: &str, index: Option<FileStatus>, worktree: Option<FileStatus>) -> StatusEntry {
        StatusEntry {
            path: path.into(),
            index,
            worktree,
            renamed_from: None,
        }
    }

    fn tree(files: Vec<StatusEntry>) -> WorkingTree {
        WorkingTree {
            files,
            ..WorkingTree::default()
        }
    }

    #[test]
    fn a_conflicted_file_is_listed_in_unstaged_only() {
        let t = tree(vec![entry(
            "c.rs",
            Some(FileStatus::Conflicted),
            Some(FileStatus::Conflicted),
        )]);
        let none = HashSet::new();
        assert_eq!(
            section_paths_hiding(&t, StatusSection::Unstaged, &none),
            vec![PathBuf::from("c.rs")]
        );
        assert!(section_paths_hiding(&t, StatusSection::Staged, &none).is_empty());
    }

    #[test]
    fn a_hidden_move_source_is_not_listed() {
        let t = tree(vec![
            entry("new.rs", None, Some(FileStatus::Untracked)),
            entry("old.rs", None, Some(FileStatus::Deleted)),
        ]);
        let hidden: HashSet<&Path> = [Path::new("old.rs")].into();
        assert_eq!(
            section_paths_hiding(&t, StatusSection::Unstaged, &hidden),
            vec![PathBuf::from("new.rs")]
        );
    }

    #[test]
    fn the_status_follows_the_section() {
        let e = entry("a.rs", Some(FileStatus::Added), Some(FileStatus::Modified));
        assert_eq!(
            entry_status(&e, StatusSection::Staged),
            Some(FileStatus::Added)
        );
        assert_eq!(
            entry_status(&e, StatusSection::Unstaged),
            Some(FileStatus::Modified)
        );
        let mut moved = entry("b.rs", None, Some(FileStatus::Untracked));
        moved.renamed_from = Some("a.rs".into());
        assert_eq!(
            entry_status(&moved, StatusSection::Unstaged),
            Some(FileStatus::Renamed)
        );
    }

    #[test]
    fn the_discard_prompt_counts_untracked_files() {
        let t = tree(vec![
            entry("u.rs", None, Some(FileStatus::Untracked)),
            entry("m.rs", None, Some(FileStatus::Modified)),
        ]);
        let both = vec![PathBuf::from("u.rs"), PathBuf::from("m.rs")];
        crate::undo_note::with_test_enabled(false, || {
            assert_eq!(
                discard_confirmation_prompt(&t, &both),
                msg::discard_prompt_untracked(2, 1)
            );
            assert_eq!(
                discard_confirmation_prompt(&t, &both[1..]),
                msg::discard_prompt(1)
            );
        });
    }

    /// A discard is journaled (untracked files included): with Undo on the
    /// prompt says so and names the key; only with Undo off does it warn.
    #[test]
    fn the_discard_prompt_says_undo_brings_it_back_only_while_undo_is_on() {
        let t = tree(vec![
            entry("u.rs", None, Some(FileStatus::Untracked)),
            entry("m.rs", None, Some(FileStatus::Modified)),
        ]);
        let both = vec![PathBuf::from("u.rs"), PathBuf::from("m.rs")];
        let on = crate::undo_note::with_test_enabled(true, || {
            [
                discard_confirmation_prompt(&t, &both),
                discard_confirmation_prompt(&t, &both[1..]),
            ]
        });
        assert_eq!(
            on,
            [
                "Discard 2 files (1 untracked)? You can undo this with Undo (Ctrl+Z).",
                "Discard 1 file? You can undo this with Undo (Ctrl+Z).",
            ]
        );
        let off =
            crate::undo_note::with_test_enabled(false, || discard_confirmation_prompt(&t, &both));
        assert_eq!(off, "Discard 2 files (1 untracked)? This cannot be undone.");
    }
}
