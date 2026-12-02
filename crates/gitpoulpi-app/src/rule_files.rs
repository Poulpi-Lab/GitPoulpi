//! The candidate files of the "which file?" picker of an ignore / treat-as rule, shared by the terminal UI
//! and the desktop UI: the repository's root file (the default), the file of each folder down to the
//! path's own, the per-clone `.git/info/*` file last. A missing file is marked "new" (confirming creates
//! it); the line each one would receive is shown after its name.

use std::path::Path;

use gitpoulpi_core::domain::{candidate_files, rule_pattern, RuleKind, RuleScope};
use gitpoulpi_i18n::msg::status_pane as m;

/// One row of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFileChoice {
    /// The row's text: the file, where it sits, and the line it would receive.
    pub label: String,
    /// The file, repository-relative (`.gitignore`, `src/.gitignore`, `.git/info/exclude`).
    pub value: String,
}

/// The one-line note after a candidate file's name: where it sits, and whether confirming creates it.
fn rule_file_note(file: &str, new: bool) -> Option<String> {
    let local = file.starts_with(".git/");
    let root = !local && !file.contains('/');
    let note = match (local, root, new) {
        (true, _, false) => m::RF_NOTE_LOCAL.get(),
        (true, _, true) => m::RF_NOTE_LOCAL_NEW.get(),
        (_, true, false) => m::RF_NOTE_ROOT.get(),
        (_, true, true) => m::RF_NOTE_ROOT_NEW.get(),
        (_, _, true) => m::RF_NOTE_NEW.get(),
        _ => return None,
    };
    Some(note.to_string())
}

/// The rows of a rule-file picker for `first` (the first path of the job): root first (the default).
pub fn rule_file_choices(
    kind: RuleKind,
    first: &str,
    scope: RuleScope,
    repo_root: &Path,
) -> Vec<RuleFileChoice> {
    candidate_files(kind, first)
        .into_iter()
        .filter_map(|file| {
            let pattern = rule_pattern(kind, &file, first, scope)?;
            let exists = if file.starts_with(".git/") {
                // Only a plain `.git` folder is looked into; a linked worktree's `.git` is a file and git
                // decides there.
                let git = repo_root.join(".git");
                git.is_dir()
                    .then(|| git.join(file.trim_start_matches(".git/")).is_file())
            } else {
                Some(repo_root.join(&file).is_file())
            };
            let label = match rule_file_note(&file, exists == Some(false)) {
                Some(note) => m::rf_row(&file, note, &pattern),
                None => m::rf_row_plain(&file, &pattern),
            };
            Some(RuleFileChoice { label, value: file })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_file_comes_first_and_a_missing_one_is_new() {
        let dir = tempfile::tempdir().unwrap();
        let rows = rule_file_choices(
            RuleKind::Ignore,
            "src/deep/a.log",
            RuleScope::File,
            dir.path(),
        );
        assert_eq!(rows[0].value, ".gitignore");
        assert!(rows.iter().any(|r| r.value == "src/deep/.gitignore"));
        assert!(rows[0].label.contains(".gitignore"));
        std::fs::write(dir.path().join(".gitignore"), "x\n").unwrap();
        let again = rule_file_choices(RuleKind::Ignore, "a.log", RuleScope::File, dir.path());
        assert_ne!(
            again[0].label, rows[0].label,
            "the note about a new file is gone"
        );
    }
}
