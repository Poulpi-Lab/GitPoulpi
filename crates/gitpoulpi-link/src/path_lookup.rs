//! Which programs are on `PATH`, answered from one listing of each directory
//! (shared by every frontend that offers "open in" tools or checks for helpers).

/// `on_path` for many names at once: each `PATH` directory is listed once,
/// then every question is a set lookup. Probing name by name costs
/// programs x directories x `PATHEXT` file checks - tens of thousands on a
/// Windows `PATH`, which took seconds on the input thread before the first
/// frame. A snapshot: a program installed after the call is not seen.
pub fn path_lookup() -> impl Fn(&str) -> bool {
    // NTFS and APFS compare names without case, like the `is_file` probes do.
    let fold_case = !cfg!(unix) || cfg!(target_os = "macos");
    path_lookup_in(std::env::var_os("PATH"), path_exts(), fold_case)
}

fn path_lookup_in(
    path_var: Option<std::ffi::OsString>,
    exts: Vec<String>,
    fold_case: bool,
) -> impl Fn(&str) -> bool {
    let fold = move |name: &str| {
        if fold_case {
            name.to_lowercase()
        } else {
            name.to_string()
        }
    };
    let mut files = std::collections::HashSet::new();
    for dir in path_var.iter().flat_map(std::env::split_paths) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            // `is_file` follows a link; the listing does not.
            if kind.is_file() || (kind.is_symlink() && entry.path().is_file()) {
                if let Some(name) = entry.file_name().to_str() {
                    files.insert(fold(name));
                }
            }
        }
    }
    move |program: &str| {
        exts.iter()
            .any(|ext| files.contains(&fold(&format!("{program}{ext}"))))
    }
}

pub fn path_exts() -> Vec<String> {
    if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .map(str::to_string)
            .collect()
    } else {
        vec![String::new()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_lookup_lists_each_directory_once_and_answers_like_on_path() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        std::fs::write(a.path().join("code.CMD"), "").unwrap();
        std::fs::write(b.path().join("nvim"), "").unwrap();
        std::fs::create_dir(b.path().join("zed")).unwrap();
        let path = std::env::join_paths([a.path(), b.path()]).unwrap();
        let exts = vec![String::new(), ".cmd".to_string()];

        let folded = path_lookup_in(Some(path.clone()), exts.clone(), true);
        assert!(folded("code"), "an extension from PATHEXT, any case");
        assert!(folded("nvim"), "a second directory");
        assert!(!folded("zed"), "a directory is not a program");
        assert!(!folded("vim"));

        let exact = path_lookup_in(Some(path), exts, false);
        assert!(!exact("code"), "case kept where the filesystem keeps it");
        assert!(exact("nvim"));
        assert!(!path_lookup_in(None, vec![String::new()], true)("nvim"));
    }
}
