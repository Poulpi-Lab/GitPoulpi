//! The Initialize form's rules: where the repository would be created and
//! why a typed folder or branch name is refused. A frontend keeps its three
//! fields and calls [`plan`] on every change (to grey the button and say why)
//! and on submit (the answer is what the init request is sent with).

use std::path::PathBuf;

use gitpoulpi_core::domain::InitOptions;
use gitpoulpi_i18n::msg;

use crate::ref_rules::branch_name_error;

/// Where the repository would be created and with which options, or why it
/// cannot be. `parent` is the folder the repository goes in (or *is*, with an
/// empty `name`), `name` the new folder's name, `branch` the initial branch
/// (empty means the user's own `init.defaultBranch`).
pub fn plan(parent: &str, name: &str, branch: &str) -> Result<(PathBuf, InitOptions), String> {
    let parent = parent.trim();
    if parent.is_empty() {
        return Err(msg::init::CHOOSE_FOLDER.get().into());
    }
    let parent = PathBuf::from(parent);
    if !parent.is_absolute() {
        return Err(msg::init::NOT_ABSOLUTE.get().into());
    }
    let name = name.trim();
    if let Some(reason) = folder_name_error(name) {
        return Err(reason);
    }
    let branch = branch.trim();
    if !branch.is_empty() {
        if let Some(reason) = branch_name_error(branch) {
            return Err(reason);
        }
    }
    let path = if name.is_empty() {
        parent
    } else {
        parent.join(name)
    };
    Ok((
        path,
        InitOptions {
            bare: false,
            initial_branch: (!branch.is_empty()).then(|| branch.to_string()),
        },
    ))
}

/// Why `name` cannot be a single new folder's name, if it cannot.
pub fn folder_name_error(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    if name == "." || name == ".." {
        return Some(msg::init::not_a_folder_name(format!("{name:?}")));
    }
    if name.contains(['/', '\\']) {
        return Some(msg::init::NAME_IS_ONE_FOLDER.get().into());
    }
    if name
        .chars()
        .any(|c| "<>:\"|?*".contains(c) || c.is_control())
    {
        return Some(msg::init::bad_character(format!("{name:?}")));
    }
    // Windows: a trailing dot or space is silently stripped by the OS
    // (so the folder you asked for is not the one you get), and the MS-DOS
    // device names are reserved whatever the extension -- `NUL`, `NUL.txt`,
    // both name the null device, never a folder.
    if name.ends_with('.') || name.ends_with(' ') {
        return Some(msg::init::trailing(format!("{name:?}")));
    }
    let stem = name.split('.').next().unwrap_or(name);
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.iter().any(|r| stem.eq_ignore_ascii_case(r)) {
        return Some(msg::init::reserved(format!("{name:?}")));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abs(p: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(format!("C:\\{p}"))
        } else {
            PathBuf::from(format!("/{p}"))
        }
    }

    #[test]
    fn it_plans_parent_plus_name_and_carries_the_branch() {
        let work = abs("work").display().to_string();
        let (path, opts) = plan(&work, "proj", "main").unwrap();
        assert_eq!(path, abs("work").join("proj"));
        assert_eq!(opts.initial_branch.as_deref(), Some("main"));
    }

    #[test]
    fn an_empty_name_initializes_the_folder_itself_and_an_empty_branch_means_the_default() {
        let work = abs("work").display().to_string();
        let (path, opts) = plan(&work, "", "  ").unwrap();
        assert_eq!(path, abs("work"));
        assert_eq!(opts.initial_branch, None);
    }

    #[test]
    fn invalid_input_is_refused_with_the_reason() {
        let work = abs("work").display().to_string();
        let cases: [(&str, &str, &str, &str); 5] = [
            ("", "x", "main", "choose the folder"),
            ("relative", "x", "main", "full path"),
            (&work, "a/b", "main", "single folder"),
            (&work, "x", "bad name", "not a valid branch name"),
            (&work, "x", "feature..x", "not a valid branch name"),
        ];
        for (parent, name, branch, reason) in cases {
            let err = plan(parent, name, branch).unwrap_err();
            assert!(err.contains(reason), "{parent}/{name}/{branch}: {err}");
        }
    }

    #[test]
    fn windows_reserved_names_and_trailing_dot_or_space_are_refused() {
        for bad in ["CON", "con", "NUL.txt", "COM1", "LPT9", "name.", "name "] {
            assert!(folder_name_error(bad).is_some(), "{bad}");
        }
        for good in ["Console", "NULs", "my.folder", "COM10"] {
            assert!(folder_name_error(good).is_none(), "{good}");
        }
    }
}
