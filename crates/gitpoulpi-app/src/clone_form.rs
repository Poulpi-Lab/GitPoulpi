//! The Clone form's rules: the folder name a URL implies, which names and
//! sparse directories are refused, and what a clone is sent with. A frontend
//! keeps its fields, derives the name with [`repo_name_from_url`] until the
//! user edits it, and calls [`plan`] on every change (to grey the button and
//! say why) and on submit.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{normalize_sparse_dirs, CloneOptions};
use gitpoulpi_i18n::msg;

/// The directories typed in a field (separated by spaces or commas), or
/// why they cannot be a sparse checkout. Shared by the Sparse checkout form
/// and the Clone form's field.
pub fn parse_dirs(text: &str) -> Result<Vec<String>, String> {
    let tokens: Vec<String> = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    if tokens.is_empty() {
        return Err(msg::sparse::NEED_DIR.get().into());
    }
    for token in &tokens {
        if normalize_sparse_dirs(std::slice::from_ref(token)).is_err() {
            return Err(msg::sparse::bad_dir(format!("{token:?}")));
        }
    }
    normalize_sparse_dirs(&tokens).map_err(|e| e.to_string())
}

/// Why `name` cannot be a single folder name, if it cannot.
pub fn validate_folder_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(msg::clone::NAME_EMPTY.get().into());
    }
    if name.contains(['/', '\\']) {
        return Err(msg::clone::NAME_SEPARATOR.get().into());
    }
    if let Some(c) = name
        .chars()
        .find(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(msg::clone::name_char(format!("{c:?}")));
    }
    if name == "." || name == ".." {
        return Err(msg::clone::NAME_DOTS.get().into());
    }
    if name.ends_with(['.', ' ']) {
        return Err(msg::clone::NAME_TRAILING.get().into());
    }
    Ok(())
}

/// The folder name `git clone <url>` would choose: the last path segment
/// of the URL (or of a local path, either separator), minus `.git`.
pub fn repo_name_from_url(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches(['/', '\\']);
    let last = trimmed
        .rsplit(['/', '\\', ':'])
        .find(|s| !s.is_empty())
        .unwrap_or("repo");
    let name = last.strip_suffix(".git").unwrap_or(last);
    if name.is_empty() {
        "repo".to_string()
    } else {
        name.to_string()
    }
}

/// The folder the clone lands in: `where_to` joined with `name`. `None`
/// until the URL, the folder and the name are all there.
pub fn dest(url: &str, where_to: &str, name: &str) -> Option<PathBuf> {
    let (name, where_to) = (name.trim(), where_to.trim());
    if url.is_empty() || where_to.is_empty() || name.is_empty() {
        return None;
    }
    Some(PathBuf::from(where_to).join(name))
}

/// What the form holds. `url` is the one a clone would use (the typed one, or
/// the chosen hosted repository's, empty until there is one); `hosted_mode`
/// says it comes from a hosted source's list rather than a typed field.
pub struct CloneForm<'a> {
    pub url: &'a str,
    pub hosted_mode: bool,
    pub where_to: &'a str,
    pub name: &'a str,
    pub shallow: bool,
    /// The sparse directories text, `None` when the box is not checked.
    pub sparse_dirs: Option<&'a str>,
}

/// What Clone would send (url, destination, options), or why the button is
/// disabled.
pub fn plan(form: &CloneForm<'_>) -> Result<(String, PathBuf, CloneOptions), String> {
    let url = form.url;
    if url.is_empty() {
        return Err(if form.hosted_mode {
            msg::clone::CHOOSE_REPO.get().into()
        } else {
            msg::clone::ENTER_URL.get().into()
        });
    }
    if url.chars().any(char::is_whitespace) {
        return Err(msg::clone::URL_NO_SPACES.get().into());
    }
    let where_to = form.where_to.trim();
    if where_to.is_empty() {
        return Err(msg::clone::CHOOSE_WHERE.get().into());
    }
    if !Path::new(where_to).is_absolute() {
        return Err(msg::clone::WHERE_NOT_ABSOLUTE.get().into());
    }
    validate_folder_name(form.name.trim())?;
    let sparse = match form.sparse_dirs {
        Some(text) => Some(parse_dirs(text)?),
        None => None,
    };
    let dest = dest(url, form.where_to, form.name).expect("all checked above");
    Ok((
        url.to_string(),
        dest,
        CloneOptions {
            shallow_depth: form.shallow.then_some(1),
            sparse,
            ..CloneOptions::default()
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abs(p: &str) -> String {
        if cfg!(windows) {
            format!("C:\\{p}")
        } else {
            format!("/{p}")
        }
    }

    #[test]
    fn the_folder_name_comes_from_the_url_whatever_its_shape() {
        for (url, name) in [
            ("https://github.com/owner/project.git", "project"),
            ("https://github.com/owner/project/", "project"),
            ("git@github.com:owner/project.git", "project"),
            ("ssh://git@host:22/group/sub/tool", "tool"),
            ("C:\\src\\fixture", "fixture"),
            ("/srv/git/thing.git", "thing"),
            ("", "repo"),
        ] {
            assert_eq!(repo_name_from_url(url), name, "{url}");
        }
    }

    #[test]
    fn the_folder_name_is_validated() {
        for bad in ["", "a/b", r"a\b", "a:b", "x*", "..", ".", "name.", "a|b"] {
            assert!(validate_folder_name(bad).is_err(), "{bad:?}");
        }
        for good in ["repo", "my repo", "a.b", ".hidden", "app-2_x"] {
            assert!(validate_folder_name(good).is_ok(), "{good:?}");
        }
    }

    #[test]
    fn parse_dirs_splits_on_spaces_and_commas_and_refuses_junk() {
        assert_eq!(
            parse_dirs("src, docs/guide  lib/").unwrap(),
            ["src", "docs/guide", "lib"]
        );
        assert!(parse_dirs("  ,  ").is_err());
        assert!(parse_dirs("src ../etc").unwrap_err().contains("../etc"));
    }

    #[test]
    fn the_plan_joins_where_and_name_and_shallow_is_depth_one() {
        let where_to = abs("clones");
        let form = CloneForm {
            url: "https://example.com/team/app.git",
            hosted_mode: false,
            where_to: &where_to,
            name: "app",
            shallow: true,
            sparse_dirs: Some("src docs"),
        };
        let (url, dest, opts) = plan(&form).unwrap();
        assert_eq!(url, "https://example.com/team/app.git");
        assert_eq!(dest, PathBuf::from(&where_to).join("app"));
        assert_eq!(opts.shallow_depth, Some(1));
        assert_eq!(opts.sparse.unwrap(), ["src", "docs"]);
    }

    #[test]
    fn the_plan_says_what_is_missing() {
        let where_to = abs("clones");
        let mut form = CloneForm {
            url: "",
            hosted_mode: false,
            where_to: &where_to,
            name: "app",
            shallow: false,
            sparse_dirs: None,
        };
        let typed = plan(&form).unwrap_err();
        form.hosted_mode = true;
        assert_ne!(
            plan(&form).unwrap_err(),
            typed,
            "a hosted source asks for a repository"
        );
        form.url = "a b";
        assert!(plan(&form).is_err(), "no spaces in a URL");
        form.url = "u";
        form.where_to = "relative";
        assert!(plan(&form).is_err());
        assert_eq!(dest("u", "", "n"), None);
    }
}
