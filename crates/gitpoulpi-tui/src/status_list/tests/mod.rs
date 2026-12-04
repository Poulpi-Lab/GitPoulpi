use super::*;

mod actions;
mod header;
mod i18n;
mod rows;
mod selection;

fn tree(entries: &[(&str, bool, bool)]) -> WorkingTree {
    use gitpoulpi_core::domain::{FileStatus, StatusEntry};
    WorkingTree {
        files: entries
            .iter()
            .map(|(p, staged, unstaged)| StatusEntry {
                renamed_from: None,
                path: PathBuf::from(p),
                index: staged.then_some(FileStatus::Staged),
                worktree: unstaged.then_some(FileStatus::Modified),
            })
            .collect(),
        ..WorkingTree::default()
    }
}

fn entry(
    path: &str,
    worktree: Option<gitpoulpi_core::domain::FileStatus>,
) -> gitpoulpi_core::domain::StatusEntry {
    gitpoulpi_core::domain::StatusEntry {
        renamed_from: None,
        path: PathBuf::from(path),
        index: None,
        worktree,
    }
}

#[test]
fn the_two_sub_panes_split_the_band_in_halves_whatever_they_hold() {
    assert_eq!(section_heights(20, [true, true]), [10, 10]);
    assert_eq!(section_heights(21, [true, true]), [10, 11]);
}

#[test]
fn a_folded_sub_pane_keeps_its_header_and_the_other_takes_the_rest() {
    assert_eq!(section_heights(20, [false, true]), [2, 18]);
    assert_eq!(section_heights(20, [true, false]), [18, 2]);
    assert_eq!(section_heights(20, [false, false]), [2, 2]);
}

#[test]
fn a_short_band_keeps_both_headers_as_long_as_it_can() {
    for expanded in [[true, true], [true, false], [false, true], [false, false]] {
        assert_eq!(section_heights(4, expanded), [2, 2], "{expanded:?}");
        assert_eq!(section_heights(3, expanded), [2, 1], "{expanded:?}");
        assert_eq!(section_heights(0, expanded), [0, 0], "{expanded:?}");
    }
    assert_eq!(section_heights(5, [true, true]), [2, 3]);
}
