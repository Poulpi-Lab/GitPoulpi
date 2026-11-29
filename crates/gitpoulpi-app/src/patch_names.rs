//! Default file names for a created patch: the slug of a commit summary and
//! the first name free in the destination folder.

use std::path::{Path, PathBuf};

/// A patch filename's base: lowercase, non-alphanumeric runs collapsed to
/// one `-`, trimmed of leading/trailing `-`, capped so the whole name
/// stays reasonable on every filesystem.
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut last_was_dash = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash && !out.is_empty() {
            out.push('-');
            last_was_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out.chars().take(40).collect()
}

/// `<dir>/<base>.patch`, or `<base>-2.patch`, `-3`, ... when it exists.
pub fn first_free_patch_name(dir: &Path, base: &str) -> PathBuf {
    let candidate = dir.join(format!("{base}.patch"));
    if !candidate.exists() {
        return candidate;
    }
    (2..)
        .map(|n| dir.join(format!("{base}-{n}.patch")))
        .find(|candidate| !candidate.exists())
        .expect("an unbounded counter always finds a free name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_collapses_runs_and_trims() {
        assert_eq!(slugify("  Fix: the Bug!! (#12) "), "fix-the-bug-12");
        assert_eq!(slugify("---"), "");
        assert_eq!(slugify(&"a".repeat(80)).len(), 40);
    }

    #[test]
    fn free_name_counts_up_from_two() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            first_free_patch_name(dir.path(), "x"),
            dir.path().join("x.patch")
        );
        std::fs::write(dir.path().join("x.patch"), "").unwrap();
        assert_eq!(
            first_free_patch_name(dir.path(), "x"),
            dir.path().join("x-2.patch")
        );
        std::fs::write(dir.path().join("x-2.patch"), "").unwrap();
        assert_eq!(
            first_free_patch_name(dir.path(), "x"),
            dir.path().join("x-3.patch")
        );
    }
}
