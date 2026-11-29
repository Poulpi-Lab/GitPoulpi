//! "Create a file": validating the typed name and creating the empty file. The rules are the terminal UI's
//! (`new_file.rs` there): intermediate folders are created, a name that exists or holds a character no
//! platform allows is refused. Restated here until the terminal UI's copy moves into a shared crate.

use std::path::{Path, PathBuf};

use gitpoulpi_i18n::msg::new_file as msg;

/// Characters no file name may contain (the Windows set, which is the strictest).
const INVALID: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

/// The repository-relative path `folder/name` for a typed `name`, or why the name is refused. Only checks
/// the disk to see that the target does not exist yet.
pub fn validate(root: &Path, folder: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(msg::EMPTY_NAME.get().into());
    }
    if let Some(c) = name.chars().find(|c| INVALID.contains(c) || c.is_control()) {
        return Err(msg::bad_char(c));
    }
    // A backslash is a separator too, whatever the platform.
    let name = name.replace('\\', "/");
    if name.starts_with('/') {
        return Err(msg::ABSOLUTE.get().into());
    }
    if name.ends_with('/') {
        return Err(msg::ENDS_FOLDER.get().into());
    }
    let mut parts: Vec<String> = Vec::new();
    let folder_text = folder.to_string_lossy().replace('\\', "/");
    if !folder_text.is_empty() {
        parts.push(folder_text);
    }
    for (i, part) in name.split('/').enumerate() {
        if part.is_empty() {
            return Err(msg::EMPTY_FOLDER.get().into());
        }
        if part == "." || part == ".." {
            return Err(msg::bad_char(part));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Err(msg::dot_space(part));
        }
        if i == 0 && folder.as_os_str().is_empty() && part.eq_ignore_ascii_case(".git") {
            return Err(msg::GIT_RESERVED.get().into());
        }
        parts.push(part.to_string());
    }
    let text = parts.join("/");
    let relative = PathBuf::from(&text);
    if root.join(&relative).exists() {
        return Err(msg::exists(&text));
    }
    Ok(relative)
}

/// Validates, then creates the empty file (and its folders). The repository-relative path.
pub fn create(root: &Path, folder: &Path, name: &str) -> Result<PathBuf, String> {
    let relative = validate(root, folder, name)?;
    let absolute = root.join(&relative);
    if let Some(parent) = absolute.parent() {
        std::fs::create_dir_all(parent).map_err(|e| msg::mkdir_failed(parent.display(), e))?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&absolute)
        .map_err(|e| msg::create_failed(relative.display(), e))?;
    Ok(relative)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_odd_and_existing_names_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        for bad in [
            "",
            "   ",
            "a*b.txt",
            "a?.txt",
            "x:y",
            "a|b",
            "../x.txt",
            "/abs.txt",
            "d/",
            "a//b",
            "x.",
            ".git/config",
        ] {
            assert!(
                validate(dir.path(), Path::new(""), bad).is_err(),
                "{bad:?} should be refused"
            );
        }
        std::fs::write(dir.path().join("there.txt"), "").unwrap();
        assert!(validate(dir.path(), Path::new(""), "there.txt").is_err());
    }

    #[test]
    fn folders_are_made_and_the_folder_prefixes_the_name() {
        let dir = tempfile::tempdir().unwrap();
        let made = create(dir.path(), Path::new("notes"), "deep\\new.md").unwrap();
        assert_eq!(made, Path::new("notes/deep/new.md"));
        assert!(dir.path().join("notes/deep/new.md").is_file());
        assert!(create(dir.path(), Path::new("notes"), "deep/new.md").is_err());
    }
}
