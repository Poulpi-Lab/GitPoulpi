//! The file context menu's commands (ignore, treat as binary or text, stash this file, open in the editor
//! or the default program, show in the folder, copy the path, history and blame) and the external
//! programs they start. The ids map to a [`FileOp`] here; the work is `Workspace::run_file_op`
//! (`app/workspace/file_menu.rs`).
//!
//! External programs are the user's configuration: `general.external_editor` and `general.file_explorer`
//! are command templates (`{file}`, `{path}`, `{dir}`), the worktree's "Open in" entries are
//! `ui.open_in` (`${cwd}`), all through `gitpoulpi-config`. Nothing waits on a child and nothing opens a
//! console window; tests replace the spawner with a recorder ([`set_spawner`]).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use gitpoulpi_app::palette::vocab::status_pane::FileContextAction;
use gitpoulpi_config::open_in::{self, OpenInEntry, Os};

/// What a file command does, on the file a menu names or the selected one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOp {
    Stage,
    Unstage,
    Discard,
    IgnoreFile,
    IgnoreExtension,
    IgnoreFolder,
    TreatFileBinary,
    TreatFileText,
    TreatExtensionBinary,
    TreatExtensionText,
    StashFile,
    /// Rewrite the file's encoding, line endings or indentation on disk (the `Convert` submenu).
    Convert(gitpoulpi_core::textconv::ConvertOp),
    /// Create patch from this file's working changes.
    CreatePatch,
    /// The file's change in the configured diff tool (`git difftool` without one).
    ExternalDiff,
    /// Delete the file from disk (asks first).
    DeleteFile,
    OpenInEditor,
    OpenInDefault,
    ShowInFolder,
    CopyPath,
    /// The file's History split view, and its Blame (`panels::file_views`).
    History,
    Blame,
    /// The built-in editor (`panels::editor`): "Edit file", and "Open in editor" when the configured editor
    /// is the built-in one.
    EditFile,
    OpenInBuiltinEditor,
    /// The applications for the file's type: the OS's list ("Open with"), or the image editors.
    OpenWith,
    EditImage,
    /// A conflicted file: the merge view, or one side taken whole.
    OpenMergeEditor,
    ResolveUsing(gitpoulpi_core::domain::ConflictSide),
}

/// The value of `general.external_editor` that stands for the built-in editor.
pub const BUILTIN_EDITOR: &str = "builtin";

/// Whether the configured editor is the built-in one.
pub fn editor_is_builtin(ext: &External) -> bool {
    let e = ext.editor.trim();
    e.eq_ignore_ascii_case(BUILTIN_EDITOR) || e.eq_ignore_ascii_case("built-in")
}

/// The file op of a file menu action the desktop runs. Stage, Unstage and Discard stay the working-changes
/// pane's own ops (`ops.rs`); the rest of the menu is here.
pub fn for_file_action(action: FileContextAction) -> Option<FileOp> {
    use FileContextAction as A;
    Some(match action {
        A::IgnoreFile => FileOp::IgnoreFile,
        A::IgnoreExtension => FileOp::IgnoreExtension,
        A::TreatFileBinary => FileOp::TreatFileBinary,
        A::TreatFileText => FileOp::TreatFileText,
        A::TreatExtensionBinary => FileOp::TreatExtensionBinary,
        A::TreatExtensionText => FileOp::TreatExtensionText,
        A::StashFile => FileOp::StashFile,
        A::CreatePatch => FileOp::CreatePatch,
        A::ExternalDiff => FileOp::ExternalDiff,
        A::DeleteFile => FileOp::DeleteFile,
        A::FileHistory => FileOp::History,
        A::FileBlame => FileOp::Blame,
        A::OpenInEditor => FileOp::OpenInEditor,
        A::OpenInDefault => FileOp::OpenInDefault,
        A::ShowInFolder => FileOp::ShowInFolder,
        A::CopyPath => FileOp::CopyPath,
        A::OpenWith => FileOp::OpenWith,
        A::EditImageIn => FileOp::EditImage,
        _ => return None,
    })
}

// -- spawning --------------------------------------------------------------------------------------------

type Spawner = Box<dyn Fn(&[String], Option<&Path>) -> Result<(), String> + Send + Sync>;

static SPAWNER: OnceLock<Mutex<Option<Spawner>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Spawner>> {
    SPAWNER.get_or_init(|| Mutex::new(None))
}

/// Replaces what starts programs (tests record the command lines instead of running anything).
pub fn set_spawner(
    f: impl Fn(&[String], Option<&Path>) -> Result<(), String> + Send + Sync + 'static,
) {
    // The hook is process-wide: the test that installs it runs with no other window alive.
    crate::process_lock::exclusive();
    *slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
}

/// Starts `argv` detached: null stdio, no console window, reaped on a thread. The program is looked up as
/// the terminal UI does (`gitpoulpi_link::external_tools`: `PATH`, with `PATHEXT` on Windows so `code` finds
/// `code.cmd`).
pub fn spawn(argv: &[String], cwd: Option<&Path>) -> Result<(), String> {
    if let Some(f) = slot().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return f(argv, cwd);
    }
    gitpoulpi_link::external_tools::spawn_argv(argv, cwd)
}

/// `template` split into words, then every `{name}` of `vars` replaced inside each word (so a path with
/// spaces stays one argument): the shared expansion, as one argv.
pub fn expand_template(template: &str, vars: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let launch = gitpoulpi_link::external_tools::expand(template, vars)?;
    let mut argv = vec![launch.program];
    argv.extend(launch.args);
    Ok(argv)
}

/// The user's choice of external programs, read from the common config (`general.external_editor`,
/// `general.file_explorer`, `ui.open_in`).
#[derive(Clone, Debug, Default)]
pub struct External {
    pub editor: String,
    pub explorer: String,
    /// `general.external_diff_tool`: a template with `{local}` and `{remote}`; empty is `git difftool`.
    pub diff_tool: String,
    /// `general.external_merge_tool`: a template with `{base}`, `{local}`, `{remote}` and `{merged}`; empty is `git mergetool`.
    pub merge_tool: String,
    pub open_in: Option<Vec<OpenInEntry>>,
}

impl External {
    pub fn of(config: &gitpoulpi_config::Config) -> Self {
        Self {
            editor: config.general.external_editor.clone(),
            explorer: config.general.file_explorer.clone(),
            diff_tool: config.general.external_diff_tool.clone(),
            merge_tool: config.general.external_merge_tool.clone(),
            open_in: config.ui.open_in.clone(),
        }
    }

    /// The settings of the running application.
    pub fn current(cx: &gpui_kit::App) -> Self {
        Self::of(crate::prefs::PrefsStore::get(cx).common())
    }
}

/// The name the menu's "Open in" row shows: the configured editor's program, `None` when there is none.
pub fn editor_name(ext: &External) -> Option<String> {
    if editor_is_builtin(ext) {
        return None;
    }
    let word = gitpoulpi_config::launch::split_argv(&ext.editor)
        .ok()?
        .into_iter()
        .next()?;
    let name = Path::new(&word).file_stem()?.to_string_lossy().into_owned();
    (!name.is_empty()).then_some(name)
}

/// The program the operating system opens `path` with.
pub fn default_program_argv(path: &Path) -> Vec<String> {
    let p = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        vec!["cmd".into(), "/C".into(), "start".into(), "".into(), p]
    } else if cfg!(target_os = "macos") {
        vec!["open".into(), p]
    } else {
        vec!["xdg-open".into(), p]
    }
}

/// Opens `file` in the configured external editor, else in the default program.
pub fn open_in_editor(ext: &External, file: &Path) -> Result<String, String> {
    let editor = &ext.editor;
    let file_text = file.to_string_lossy().into_owned();
    if editor.trim().is_empty() {
        spawn(&default_program_argv(file), None)?;
        return Ok(file_text);
    }
    let argv = expand_template(editor, &[("file", &file_text), ("path", &file_text)])?;
    spawn(&argv, None)?;
    Ok(argv[0].clone())
}

/// Opens `file` with the default program.
pub fn open_in_default(file: &Path) -> Result<String, String> {
    spawn(&default_program_argv(file), None)?;
    Ok(file.to_string_lossy().into_owned())
}

/// Shows `file` in the operating system's file manager (`general.file_explorer`).
pub fn show_in_folder(ext: &External, file: &Path) -> Result<String, String> {
    let explorer = &ext.explorer;
    let path = file.to_string_lossy().into_owned();
    let dir = file
        .parent()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    if explorer.trim().is_empty() {
        let target = file.parent().unwrap_or(file);
        spawn(&default_program_argv(target), None)?;
        return Ok(dir);
    }
    let argv = expand_template(explorer, &[("path", &path), ("dir", &dir), ("file", &path)])?;
    spawn(&argv, None)?;
    Ok(dir)
}

/// Opens `dir` itself in the file explorer: `general.file_explorer` with the folder as `{path}`, `{dir}` and
/// `{file}`, else the system's default program.
pub fn open_folder(ext: &External, dir: &Path) -> Result<String, String> {
    let text = dir.to_string_lossy().into_owned();
    if ext.explorer.trim().is_empty() {
        spawn(&default_program_argv(dir), None)?;
    } else {
        let argv = expand_template(
            &ext.explorer,
            &[("path", &text), ("dir", &text), ("file", &text)],
        )?;
        spawn(&argv, None)?;
    }
    Ok(text)
}

// -- the worktree's "Open in" entries -------------------------------------------------------------------

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let f = dir.join(program);
            f.is_file() || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
        })
    })
}

/// The "Open in" entries the worktree menu offers: the configured list (`ui.open_in`), else the detected
/// one, keeping those marked "Can open a worktree".
pub fn open_in_entries(ext: &External) -> Vec<OpenInEntry> {
    let all = ext.open_in.clone().unwrap_or_else(|| {
        let d = open_in::detect(&|k| std::env::var(k).ok(), Os::current(), &on_path);
        open_in::effective_list(None, &d, Os::current())
    });
    all.into_iter().filter(|e| e.can_open_worktree()).collect()
}

/// What the machine runs (environment and `PATH`), looked up once per process.
fn detected() -> &'static open_in::Detected {
    static DETECTED: OnceLock<open_in::Detected> = OnceLock::new();
    DETECTED.get_or_init(|| open_in::detect(&|k| std::env::var(k).ok(), Os::current(), &on_path))
}

/// The tab's "Open in" list, as the terminal UI builds it (`tab_dir::effective_entries`): `ui.open_in`
/// when set, else the legacy `ui.terminal_launch*` keys' entry plus what the machine has (multiplexers,
/// terminals, editors on `PATH`). Every entry, not only those that can open a worktree.
pub fn tab_open_in_entries(ui: &gitpoulpi_config::UiConfig) -> Vec<OpenInEntry> {
    if let Some(list) = &ui.open_in {
        return list.clone();
    }
    let os = Os::current();
    let auto = gitpoulpi_config::launch::TERMINAL_AUTO;
    let legacy = if ui.terminal_launch.trim().is_empty() || ui.terminal_launch == auto {
        None
    } else {
        open_in::migrate_terminal(
            &ui.terminal_launch,
            &ui.terminal_launch_command,
            &ui.launch,
            &ui.launch_command,
            os,
        )
        .ok()
        .flatten()
    };
    open_in::effective_list(legacy, detected(), os)
}

/// The index of the default entry (`ui.open_in_default`, else the first).
pub fn tab_default_index(ui: &gitpoulpi_config::UiConfig, entries: &[OpenInEntry]) -> usize {
    open_in::default_index(entries, &ui.open_in_default)
}

/// Runs `entry` with `folder` as `${cwd}` through the launcher the terminal UI uses
/// (`gitpoulpi_link::open_in::run_entry`: `PATH` + `PATHEXT`, the repository's facts including its web page,
/// failures after the start reported to the Activity Log); the entry's label on success.
pub fn run_open_in(
    config: &gitpoulpi_config::Config,
    entry: &OpenInEntry,
    folder: &Path,
) -> Result<String, String> {
    let info = crate::launch::repo_info_for(config, folder);
    let hooked = slot().lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if hooked {
        let run = gitpoulpi_link::open_in::prepare(entry, folder, info)?;
        spawn(&run.argv, Some(folder))?;
        return Ok(entry.label.clone());
    }
    gitpoulpi_link::open_in::run_entry(entry, folder, info, crate::launch::report_late)?;
    Ok(entry.label.clone())
}

/// The path of a repository-relative file under `root`.
pub fn absolute(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

/// Opens the change of `rel` (repository-relative) in the diff tool: `staged` compares HEAD with the index,
/// otherwise the index with the working-tree file. With no template that is `git difftool` (started through
/// [`spawn`], so tests record it); with one the shared helper writes the two sides to temporary files first
/// (it reads git, so the caller runs this off the render thread).
pub fn open_external_diff(
    root: &Path,
    rel: &str,
    staged: bool,
    template: &str,
) -> Result<(), String> {
    let rel = rel.replace('\\', "/");
    if template.trim().is_empty() {
        let mut argv: Vec<String> = ["git", "difftool", "--no-prompt"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        if staged {
            argv.push("--cached".into());
        }
        argv.extend(["--".to_string(), rel]);
        return spawn(&argv, Some(root));
    }
    gitpoulpi_link::external_tools::open_external_diff_blocking(
        root,
        Path::new(&rel),
        staged,
        template,
    )
}

/// Hands a conflicted file to the merge tool: `git mergetool` with no template (started through [`spawn`]),
/// else the shared helper runs the template on the stages and stages the result (blocking: off the render
/// thread).
pub fn open_external_merge(root: &Path, rel: &Path, template: &str) -> Result<(), String> {
    if template.trim().is_empty() {
        let argv: Vec<String> = ["git", "mergetool", "--no-prompt", "--"]
            .into_iter()
            .map(String::from)
            .chain([rel.to_string_lossy().into_owned()])
            .collect();
        return spawn(&argv, Some(root));
    }
    gitpoulpi_link::external_tools::open_external_merge_blocking(root, rel, template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_keeps_a_path_with_spaces_as_one_word() {
        let argv = expand_template("code -r {file}", &[("file", "/a b/c.txt")]).unwrap();
        assert_eq!(argv, ["code", "-r", "/a b/c.txt"]);
        assert!(expand_template("  ", &[]).is_err());
    }

    /// "Repository page on the web" runs with the origin's page as `${web_url}` (the terminal UI's facts),
    /// and without a page it is refused before anything starts: never the URL opener with no address, which
    /// shows a file manager window.
    #[test]
    fn the_web_entry_opens_the_origin_page_or_nothing() {
        static SPAWNED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());
        set_spawner(|argv, _| {
            SPAWNED.lock().unwrap().push(argv.to_vec());
            Ok(())
        });
        let repo = tempfile::tempdir().unwrap();
        let git = repo.path().join(".git");
        std::fs::create_dir(&git).unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let web = OpenInEntry::new(
            "Repository page on the web",
            "rundll32 url.dll,FileProtocolHandler ${web_url}",
        );
        let config = gitpoulpi_config::Config::default();
        assert!(
            run_open_in(&config, &web, repo.path()).is_err(),
            "no origin"
        );
        assert!(SPAWNED.lock().unwrap().is_empty(), "nothing started");
        std::fs::write(
            git.join("config"),
            "[remote \"origin\"]\n\turl = git@github.com:o/r.git\n",
        )
        .unwrap();
        run_open_in(&config, &web, repo.path()).unwrap();
        assert_eq!(
            SPAWNED.lock().unwrap().last().unwrap(),
            &[
                "rundll32".to_string(),
                "url.dll,FileProtocolHandler".into(),
                "https://github.com/o/r".into()
            ]
        );
    }

    #[test]
    fn the_menu_actions_map_to_file_ops() {
        use FileContextAction as A;
        assert_eq!(for_file_action(A::IgnoreFile), Some(FileOp::IgnoreFile));
        assert_eq!(for_file_action(A::FileHistory), Some(FileOp::History));
        assert_eq!(for_file_action(A::FileBlame), Some(FileOp::Blame));
        assert_eq!(for_file_action(A::Stage), None);
        assert_eq!(for_file_action(A::DeleteFile), Some(FileOp::DeleteFile));
    }
}
