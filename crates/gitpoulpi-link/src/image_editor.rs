//! Running an image editor on a picture and handing it a read-only temp copy.
//!
//! The list of editors and the choice of the default belong to the
//! frontend; what is shared is the launch itself: [`prepare`] expands an
//! entry's command for a file, [`run_with`] spawns it through whatever
//! starter the caller gives, and [`materialise`] writes bytes that are not the
//! working-tree file to a read-only copy an editor cannot use to change the
//! repository ([`clean_temp`] removes them at exit).

use crate::open_in::{self, RepoInfo};
use gitpoulpi_config::image_editors::{self, ImageVars};
use gitpoulpi_config::os_apps;
use gitpoulpi_config::OpenInEntry;
use gitpoulpi_i18n::msg;
use std::path::{Path, PathBuf};

/// How `gitpoulpi_config::image_editors::expand` words an unknown variable.
const UNKNOWN_VARIABLE_PREFIX: &str = "unknown variable "; // i18n-english

/// What a launch needs, ready to spawn.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub label: String,
    pub argv: Vec<String>,
    /// The verbatim tail for a program that parses its own command line.
    pub raw_args: Option<String>,
    pub dir: PathBuf,
    pub info: RepoInfo,
}

/// Expands entry `index` of `entries` for `file`. `info_of` reads the facts of
/// the file's folder (empty ones for a temp copy: it is in no repository).
pub fn prepare(
    entries: &[OpenInEntry],
    index: usize,
    file: &Path,
    info_of: &dyn Fn(&Path) -> RepoInfo,
) -> Result<Prepared, String> {
    let entry = entries
        .get(index)
        .ok_or_else(|| msg::open_in_run::no_entry(index + 1))?;
    let label = entry.label.clone();
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let info = info_of(&dir);
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let (file_text, dir_text) = (
        file.to_string_lossy().to_string(),
        dir.to_string_lossy().to_string(),
    );
    let argv = image_editors::expand(
        &entry.command,
        &ImageVars {
            file: &file_text,
            dir: &dir_text,
            name: &name,
            repo: &info.repo,
        },
        &|k| std::env::var(k).ok(),
    )
    .map_err(|e| match e.strip_prefix(UNKNOWN_VARIABLE_PREFIX) {
        Some(var) => msg::open_in_run::unknown_variable(&label, var),
        None => msg::open_in_run::bad_command(&label, e),
    })?;
    let raw_args = os_apps::verbatim_tail(&entry.command, &file_text);
    Ok(Prepared {
        label,
        argv,
        raw_args,
        dir,
        info,
    })
}

/// Runs entry `index` of `entries` on `file` (absolute) through `start`. The
/// answer is the status line ("Opening in <label>..."); errors known before
/// spawning come back as `Err`. `report` receives an editor that fails within
/// the watch time (see [`open_in::start`]). Never waits.
pub fn run(
    entries: &[OpenInEntry],
    index: usize,
    file: &Path,
    info_of: &dyn Fn(&Path) -> RepoInfo,
    report: fn(String),
) -> Result<String, String> {
    run_with(entries, index, file, info_of, &|run| {
        open_in::start(
            &open_in::Launch {
                label: &run.label,
                program: &run.argv[0],
                args: &run.argv[1..],
                raw_args: run.raw_args.as_deref(),
                cwd: &run.dir,
                info: &run.info,
            },
            report,
        )
    })
}

/// [`run`] with the spawner given (the tests record).
pub fn run_with(
    entries: &[OpenInEntry],
    index: usize,
    file: &Path,
    info_of: &dyn Fn(&Path) -> RepoInfo,
    start: &dyn Fn(&Prepared) -> Result<(), String>,
) -> Result<String, String> {
    let run = prepare(entries, index, file, info_of)?;
    start(&run)?;
    Ok(msg::open_in_run::opening(&run.label))
}

// ------------------------------------------------------------------ temp copies

fn temp_root() -> PathBuf {
    std::env::temp_dir().join(format!("gitpoulpi-image-{}", std::process::id()))
}

/// A path component that cannot climb out of its folder.
fn safe_component(text: &str, fallback: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// Writes `bytes` (already in memory: no extra daemon read) to
/// `temp/gitpoulpi-image-<pid>/<rev>/<name>` and sets the file read-only, so an
/// editor can not change what the repository holds. `rev` is a short sha or
/// `index`; `name` is the file's base name. A second call for the same
/// revision and name replaces the copy.
pub fn materialise(bytes: &[u8], rev: &str, name: &str) -> std::io::Result<PathBuf> {
    let base = Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir = temp_root().join(safe_component(rev, "rev"));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(safe_component(&base, "image"));
    if let Ok(meta) = std::fs::metadata(&path) {
        // A read-only file can not be overwritten on Windows.
        let mut perms = meta.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(&path, perms);
        std::fs::remove_file(&path)?;
    }
    std::fs::write(&path, bytes)?;
    let mut perms = std::fs::metadata(&path)?.permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms)?;
    Ok(path)
}

/// Removes this process's temp copies, best effort (read-only files first made
/// writable, which Windows needs).
pub fn clean_temp() {
    fn unlock(dir: &Path) {
        let Ok(items) = std::fs::read_dir(dir) else {
            return;
        };
        for item in items.flatten() {
            let path = item.path();
            if path.is_dir() {
                unlock(&path);
            } else if let Ok(meta) = std::fs::metadata(&path) {
                let mut perms = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(&path, perms);
            }
        }
    }
    let root = temp_root();
    unlock(&root);
    let _ = std::fs::remove_dir_all(root);
}

/// The Images page's Test picture: a 4x4 RGBA PNG a frontend hands to
/// [`materialise`] (as `gitpoulpi-sample.png`) and opens in the chosen editor.
pub const SAMPLE_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x08, 0x06, 0x00, 0x00, 0x00, 0xa9, 0xf1, 0x9e,
    0x7e, 0x00, 0x00, 0x00, 0x29, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x15, 0xc8, 0xa1, 0x01, 0x00,
    0x30, 0x0c, 0xc3, 0xb0, 0x3c, 0x99, 0xff, 0x86, 0xfd, 0x64, 0xe6, 0x02, 0x11, 0x25, 0x79, 0xab,
    0xd0, 0x94, 0xd4, 0x10, 0x5a, 0x2f, 0x30, 0x84, 0xc6, 0xc5, 0x0c, 0xa1, 0xe9, 0x03, 0xf7, 0xd4,
    0x29, 0xe1, 0x93, 0x9e, 0x4c, 0xd9, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42,
    0x60, 0x82,
];

/// The file name the sample is written as.
pub const SAMPLE_NAME: &str = "gitpoulpi-sample.png";

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// The temp folder is process-wide: tests that write it take turns.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn turn() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn no_info(_: &Path) -> RepoInfo {
        RepoInfo::default()
    }

    /// Runs `index` on `file` with a recording spawner: (program, args, cwd).
    type Seen = (String, Vec<String>, PathBuf);

    fn recorded(
        entries: &[OpenInEntry],
        index: usize,
        file: &Path,
    ) -> (Result<String, String>, Vec<Seen>) {
        let seen = Arc::new(Mutex::new(Vec::<Seen>::new()));
        let sink = Arc::clone(&seen);
        let result = run_with(entries, index, file, &no_info, &move |run| {
            sink.lock().unwrap().push((
                run.argv[0].clone(),
                run.argv[1..].to_vec(),
                run.dir.clone(),
            ));
            Ok(())
        });
        let launches = seen.lock().unwrap().clone();
        (result, launches)
    }

    fn gimp() -> Vec<OpenInEntry> {
        vec![
            OpenInEntry::new("GIMP", "gimp ${file}"),
            OpenInEntry::new("Tool", "tool --dir ${dir} --name ${name} ${file}"),
        ]
    }

    #[test]
    fn running_an_entry_launches_the_expanded_command_with_the_file_as_one_argument() {
        let file = Path::new("/tmp/my pics").join("a b.png");
        let (result, launches) = recorded(&gimp(), 0, &file);
        assert!(result.unwrap().contains("GIMP"));
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].0, "gimp");
        assert_eq!(launches[0].1, vec![file.to_string_lossy().to_string()]);
        assert_eq!(Some(launches[0].2.as_path()), file.parent());

        let (_, launches) = recorded(&gimp(), 1, &file);
        assert_eq!(
            launches[0].1,
            vec![
                "--dir".to_string(),
                "/tmp/my pics".into(),
                "--name".into(),
                "a b.png".into(),
                file.to_string_lossy().to_string()
            ]
        );
    }

    #[test]
    fn a_bad_index_an_unknown_variable_and_a_bad_quote_fail_before_spawning() {
        let file = Path::new("/tmp/a.png");
        let (result, launches) = recorded(&gimp(), 9, file);
        assert!(result.is_err() && launches.is_empty());
        let bad = vec![OpenInEntry::new("Bad", "x ${cwd}")];
        let (result, launches) = recorded(&bad, 0, file);
        let why = result.unwrap_err();
        assert!(why.contains("Bad") && why.contains("cwd"), "{why}");
        assert!(launches.is_empty());
        let quote = vec![OpenInEntry::new("Q", "x 'oops ${file}")];
        assert!(prepare(&quote, 0, file, &no_info).is_err());
    }

    #[test]
    fn a_spawn_error_comes_back_to_the_caller() {
        let result = run_with(&gimp(), 0, Path::new("/tmp/a.png"), &no_info, &|_| {
            Err("no such program".into())
        });
        assert_eq!(result.unwrap_err(), "no such program");
    }

    #[test]
    fn a_temp_copy_holds_the_bytes_and_is_read_only() {
        let _turn = turn();
        let bytes = [137u8, 80, 78, 71, 1, 2, 3];
        let path = materialise(&bytes, "ab12cd3", "logo one.png").unwrap();
        assert!(path.starts_with(temp_root()));
        assert!(path.ends_with(Path::new("ab12cd3").join("logo one.png")));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
        assert!(
            std::fs::OpenOptions::new().write(true).open(&path).is_err() || cfg!(unix) && is_root(),
            "an editor can not write the copy"
        );
        // Again for the same revision and name: replaced, still read-only.
        let again = materialise(&[9, 9], "ab12cd3", "logo one.png").unwrap();
        assert_eq!(again, path);
        assert_eq!(std::fs::read(&again).unwrap(), [9, 9]);
        assert!(std::fs::metadata(&again).unwrap().permissions().readonly());
        // Another revision keeps its own copy.
        let other = materialise(&bytes, "index", "logo one.png").unwrap();
        assert_ne!(other, path);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
        std::fs::remove_dir_all(other.parent().unwrap()).ok();
    }

    #[cfg(unix)]
    fn is_root() -> bool {
        std::env::var("USER").is_ok_and(|u| u == "root")
    }
    #[cfg(not(unix))]
    fn is_root() -> bool {
        false
    }

    #[test]
    fn a_name_or_revision_can_not_climb_out_of_the_temp_folder() {
        let _turn = turn();
        let path = materialise(&[1], "../../etc", "../../evil.png").unwrap();
        assert!(path.starts_with(temp_root()), "{}", path.display());
        assert_eq!(path.file_name().unwrap(), "evil.png");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
        let weird = materialise(&[1], "", "").unwrap();
        assert!(weird.starts_with(temp_root()));
        std::fs::remove_dir_all(weird.parent().unwrap()).ok();
    }

    #[test]
    fn clean_temp_removes_read_only_copies() {
        let _turn = turn();
        let path = materialise(&[1, 2], "clean01", "x.png").unwrap();
        clean_temp();
        assert!(!path.exists());
    }

    #[test]
    fn the_sample_is_a_png() {
        assert_eq!(&SAMPLE_PNG[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    }
}
