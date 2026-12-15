//! Command templates for the programs a file's context menu hands work to
//! (an external editor, an external diff or merge tool, the OS file explorer),
//! expanded into a [`Launch`] a frontend spawns.
//!
//! The first word of a template is the program. The rest are arguments split
//! on spaces, with `"double quotes"` grouping a word that contains spaces.
//! `{placeholder}` values are substituted *after* splitting, so a path with
//! spaces stays one argument. On Windows the argument text after the program
//! is kept verbatim in [`Launch::raw_args`], which is what makes
//! `explorer.exe /select,"{path}"` work. [`spawn`] starts a launch without
//! waiting for it and without a console window.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A command ready to run: program, split-and-substituted arguments, and
/// the same arguments as one verbatim string for Windows' `raw_arg`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub raw_args: String,
    pub cwd: Option<PathBuf>,
}

/// Splits `template` into words: spaces separate, a `"..."` span groups,
/// quotes are dropped. `raw` additionally keeps the original text of
/// everything after the first word, verbatim.
pub fn split_template(template: &str) -> (Vec<String>, String) {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_word = false;
    let mut in_quotes = false;
    let mut raw_start: Option<usize> = None;
    for (i, c) in template.char_indices() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                in_word = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if in_word {
                    words.push(std::mem::take(&mut current));
                    in_word = false;
                    if words.len() == 1 {
                        raw_start = Some(i);
                    }
                }
            }
            c => {
                current.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(current);
    }
    let raw = raw_start
        .map(|i| template[i..].trim().to_string())
        .unwrap_or_default();
    (words, raw)
}

fn substitute(text: &str, vars: &[(&str, &str)]) -> String {
    let mut out = text.to_string();
    for (name, value) in vars {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// Expands `template` with `vars` (`("file", "C:\\x\\a.txt")` fills
/// `{file}`). An empty template is an error the caller words for its own
/// setting.
pub fn expand(template: &str, vars: &[(&str, &str)]) -> Result<Launch, String> {
    let (words, raw) = split_template(template);
    let Some((program, rest)) = words.split_first() else {
        return Err(gitpoulpi_i18n::msg::tool_error::TEMPLATE_EMPTY.get().into());
    };
    Ok(Launch {
        program: substitute(program, vars),
        args: rest.iter().map(|w| substitute(w, vars)).collect(),
        raw_args: substitute(&raw, vars),
        cwd: None,
    })
}

/// A path as the tools want it: with the platform's separator.
pub fn native_path(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        text.replace('/', "\\")
    } else {
        text
    }
}

/// `{file}` is appended when the editor template never mentions it, so
/// `code` and `code -r` both work.
pub fn editor_launch(template: &str, file: &Path) -> Result<Launch, String> {
    let template = if template.contains("{file}") {
        template.to_string()
    } else {
        format!("{} \"{{file}}\"", template.trim())
    };
    expand(&template, &[("file", &native_path(file))])
}

pub fn explorer_launch(template: &str, file: &Path) -> Result<Launch, String> {
    let dir = file.parent().map(native_path).unwrap_or_default();
    expand(template, &[("path", &native_path(file)), ("dir", &dir)])
}

pub fn diff_launch(template: &str, local: &Path, remote: &Path) -> Result<Launch, String> {
    expand(
        template,
        &[
            ("local", &native_path(local)),
            ("remote", &native_path(remote)),
        ],
    )
}

/// The first `name` (or `name.exe`/`.cmd`/... on Windows) found on `PATH`.
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        Vec::new()
    };
    for dir in std::env::split_paths(&path) {
        let plain = dir.join(name);
        if cfg!(not(windows)) && plain.is_file() {
            return Some(plain);
        }
        for ext in &exts {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// What "Open in <editor>" is called, from the configured template: the
/// program's file name without its extension (`code` becomes "VS Code").
pub fn editor_name(template: &str) -> String {
    let template = template.trim();
    if template.is_empty() {
        return if find_on_path("code").is_some() {
            "VS Code".into()
        } else {
            gitpoulpi_i18n::msg::tool_error::SYSTEM_EDITOR.get().into()
        };
    }
    let (words, _) = split_template(template);
    let program = words.first().cloned().unwrap_or_default();
    // A config shared across machines may hold a Windows path on Unix (or the
    // reverse), and `Path` only splits on the host's separator: take the last
    // segment on both `/` and `\\`.
    let file = program.rsplit(['/', '\\']).next().unwrap_or(&program);
    let stem = match file.rfind('.') {
        Some(dot) if dot > 0 => &file[..dot],
        _ => file,
    }
    .to_string();
    if stem.eq_ignore_ascii_case("code") {
        "VS Code".into()
    } else if stem.is_empty() {
        gitpoulpi_i18n::msg::tool_error::SYSTEM_EDITOR.get().into()
    } else {
        stem
    }
}

/// Where `program` is: the `PATH` search (with `PATHEXT` on Windows, so
/// `code` finds `code.cmd`) the open-in launcher does too, relative names
/// against `cwd`; the bare name when nothing is found (the spawn then says
/// so).
pub fn resolve(program: &str, cwd: Option<&Path>) -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    crate::open_in::resolve_program(
        program,
        std::env::var_os("PATH").as_deref(),
        std::env::var("PATHEXT").ok().as_deref(),
        cfg!(windows),
        cwd.unwrap_or(&here),
    )
    .unwrap_or_else(|| PathBuf::from(program))
}

/// Whether `program` is a Windows batch file, which runs through `cmd.exe`.
pub fn is_batch(program: &Path) -> bool {
    program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

/// The process for `launch`: the program found on `PATH` ([`resolve`]),
/// arguments (verbatim on Windows, except for a `.cmd` / `.bat`, whose
/// arguments the standard library escapes for `cmd.exe`), working
/// directory, no console window.
pub fn build_command(launch: &Launch) -> Command {
    let program = resolve(&launch.program, launch.cwd.as_deref());
    let mut command = Command::new(&program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if launch.raw_args.is_empty() || is_batch(&program) {
            command.args(&launch.args);
        } else {
            command.raw_arg(&launch.raw_args);
        }
        // CREATE_NO_WINDOW: no console flashes up for a GUI launch.
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    command.args(&launch.args);
    if let Some(cwd) = &launch.cwd {
        command.current_dir(cwd);
    }
    command
}

/// [`spawn`] for a ready argv (program first) and an optional folder.
pub fn spawn_argv(argv: &[String], cwd: Option<&Path>) -> Result<(), String> {
    let (program, args) = argv.split_first().ok_or_else(|| {
        gitpoulpi_i18n::msg::repo_auth::INVALID_COMMAND
            .get()
            .to_string()
    })?;
    spawn(&Launch {
        program: program.clone(),
        args: args.to_vec(),
        raw_args: String::new(),
        cwd: cwd.map(Path::to_path_buf),
    })
}

/// The merge tool's command: `{base}`, `{local}` (A), `{remote}` (B) and
/// `{merged}` (where the result goes).
pub fn merge_launch(
    template: &str,
    base: &Path,
    local: &Path,
    remote: &Path,
    merged: &Path,
) -> Result<Launch, String> {
    expand(
        template,
        &[
            ("base", &native_path(base)),
            ("local", &native_path(local)),
            ("remote", &native_path(remote)),
            ("merged", &native_path(merged)),
        ],
    )
}

/// Starts the command without waiting for it: null stdio, no console window,
/// the child reaped on a throwaway thread.
pub fn spawn(launch: &Launch) -> Result<(), String> {
    let mut command = build_command(launch);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match command.spawn() {
        Ok(mut child) => {
            // Reap it so it does not linger as a zombie; nobody waits for
            // the answer.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        }
        Err(e) => Err(gitpoulpi_i18n::msg::tool_error::start_failed(
            &launch.program,
            e,
        )),
    }
}

pub fn run_git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    command.current_dir(root).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let out = command
        .stdin(Stdio::null())
        .output()
        .map_err(gitpoulpi_i18n::msg::tool_error::git_failed)?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Where [`open_external_diff_blocking`] writes the sides it compares: the
/// tool is detached and outlives the call, so the folder goes at exit
/// (`image_editor::clean_temp`) or, after a crash, at the next start's sweep.
pub(crate) fn diff_temp_root() -> PathBuf {
    std::env::temp_dir().join(format!("gitpoulpi-diff-{}", std::process::id()))
}

/// Opens the file's change in the external diff tool and waits for what it
/// needs to start (it reads blobs with git first): with no template,
/// `git difftool`; with one, the blobs go to temp files and the template runs
/// on them. `staged` compares HEAD with the index, otherwise the index with
/// the working-tree file. Blocking: run it on a worker thread.
pub fn open_external_diff_blocking(
    root: &Path,
    path: &Path,
    staged: bool,
    template: &str,
) -> Result<(), String> {
    let rel = path.to_string_lossy().replace('\\', "/");
    if template.trim().is_empty() {
        let mut args = vec!["difftool", "--no-prompt"];
        if staged {
            args.push("--cached");
        }
        args.push("--");
        args.push(&rel);
        // `difftool` outlives this call, so it is a detached child.
        return spawn(&Launch {
            program: "git".into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            raw_args: String::new(),
            cwd: Some(root.to_path_buf()),
        });
    }
    crate::image_editor::sweep_stale_once();
    let dir = diff_temp_root();
    std::fs::create_dir_all(&dir).map_err(gitpoulpi_i18n::msg::tool_error::temp_dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let local = dir.join(format!("LOCAL_{name}"));
    let blob = if staged {
        format!("HEAD:{rel}")
    } else {
        format!(":{rel}")
    };
    // A file new to the index/HEAD has nothing to compare against.
    let local_bytes = run_git(root, &["show", &blob]).unwrap_or_default();
    std::fs::write(&local, local_bytes).map_err(gitpoulpi_i18n::msg::tool_error::temp_file)?;
    let remote = if staged {
        let remote = dir.join(format!("INDEX_{name}"));
        let bytes = run_git(root, &["show", &format!(":{rel}")])?;
        std::fs::write(&remote, bytes).map_err(gitpoulpi_i18n::msg::tool_error::temp_file)?;
        remote
    } else {
        root.join(path)
    };
    let mut launch = diff_launch(template, &local, &remote)?;
    launch.cwd = Some(root.to_path_buf());
    spawn(&launch)
}

/// Hands a conflicted file to the merge tool and waits for it. With no
/// template that is `git mergetool`; with one, the stages are written to temp
/// files, the tool runs on them and, when it exits successfully, `{merged}`
/// replaces the working-tree file and is staged. Blocking: run it on a worker
/// thread.
pub fn open_external_merge_blocking(
    root: &Path,
    path: &Path,
    template: &str,
) -> Result<(), String> {
    let rel = path.to_string_lossy().replace('\\', "/");
    if template.trim().is_empty() {
        return spawn(&Launch {
            program: "git".into(),
            args: ["mergetool", "--no-prompt", "--", &rel]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            raw_args: String::new(),
            cwd: Some(root.to_path_buf()),
        });
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    crate::image_editor::sweep_stale_once();
    let dir = std::env::temp_dir().join(format!("gitpoulpi-merge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(gitpoulpi_i18n::msg::merge::ext_prepare_failed)?;
    // The stages are only needed while the tool runs: gone on every way out,
    // a failed or cancelled merge included.
    struct RemoveOnDrop<'a>(&'a Path);
    impl Drop for RemoveOnDrop<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0);
        }
    }
    let _cleanup = RemoveOnDrop(&dir);
    // A stage that does not exist (added on one side only) is an empty
    // file, as `git mergetool` does.
    let stage = |n: u8, prefix: &str| -> Result<PathBuf, String> {
        let file = dir.join(format!("{prefix}_{name}"));
        let bytes = run_git(root, &["show", &format!(":{n}:{rel}")]).unwrap_or_default();
        std::fs::write(&file, bytes).map_err(gitpoulpi_i18n::msg::merge::ext_prepare_failed)?;
        Ok(file)
    };
    let (base, local, remote) = (stage(1, "BASE")?, stage(2, "LOCAL")?, stage(3, "REMOTE")?);
    let merged = dir.join(format!("MERGED_{name}"));
    let worktree = root.join(path);
    std::fs::copy(&worktree, &merged)
        .or_else(|_| std::fs::write(&merged, b"").map(|()| 0))
        .map_err(gitpoulpi_i18n::msg::merge::ext_prepare_failed)?;
    let mut launch = merge_launch(template, &base, &local, &remote, &merged)?;
    launch.cwd = Some(root.to_path_buf());
    let status = build_command(&launch)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| gitpoulpi_i18n::msg::merge::ext_start_failed(&launch.program, e))?;
    if !status.success() {
        return Err(gitpoulpi_i18n::msg::merge::ext_failed(
            &launch.program,
            status,
            &rel,
        ));
    }
    std::fs::copy(&merged, &worktree).map_err(gitpoulpi_i18n::msg::merge::ext_prepare_failed)?;
    run_git(root, &["add", "--", &rel])?;
    Ok(())
}

#[cfg(test)]
mod tests {

    use super::*;

    /// A `.cmd` shim named without its extension (VS Code's `code`) is found through `PATHEXT` and run by
    /// `cmd.exe` with each argument intact, spaces and `&` included.
    #[cfg(windows)]
    #[test]
    fn a_cmd_shim_runs_with_its_arguments_intact() {
        use std::time::{Duration, Instant};
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");
        std::fs::write(
            dir.path().join("shim.cmd"),
            format!("@echo off\r\n>\"{}\" echo [%1] [%2]\r\n", out.display()),
        )
        .unwrap();
        assert!(is_batch(&resolve(".\\shim", Some(dir.path()))));
        spawn_argv(
            &[".\\shim".into(), "a b".into(), "x&y".into()],
            Some(dir.path()),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !out.is_file() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(200));
        let text = std::fs::read_to_string(&out).unwrap();
        assert_eq!(text.trim(), "[\"a b\"] [\"x&y\"]");
    }

    #[test]
    fn expands_placeholders_after_splitting_so_spaces_stay_one_argument() {
        let l = expand(
            "meld {local} \"{remote}\"",
            &[("local", "/tmp/a b/L.txt"), ("remote", "/r/c d.txt")],
        )
        .unwrap();
        assert_eq!(l.program, "meld");
        assert_eq!(l.args, ["/tmp/a b/L.txt", "/r/c d.txt"]);
    }

    #[test]
    fn explorer_select_template_keeps_its_quotes_in_the_raw_form() {
        let l = expand(
            "explorer.exe /select,\"{path}\"",
            &[("path", "C:\\my repo\\a.txt")],
        )
        .unwrap();
        assert_eq!(l.program, "explorer.exe");
        assert_eq!(l.raw_args, "/select,\"C:\\my repo\\a.txt\"");
        assert_eq!(l.args, ["/select,C:\\my repo\\a.txt"]);
    }

    #[test]
    fn an_empty_template_is_an_error_and_a_quoted_program_is_one_word() {
        assert!(expand("   ", &[]).is_err());
        let l = expand(
            "\"C:\\Program Files\\x\\code.cmd\" -r {file}",
            &[("file", "f")],
        )
        .unwrap();
        assert_eq!(l.program, "C:\\Program Files\\x\\code.cmd");
        assert_eq!(l.args, ["-r", "f"]);
    }

    #[test]
    fn the_editor_template_gets_the_file_appended_when_it_has_no_placeholder() {
        let l = editor_launch("code -r", Path::new("a/b.txt")).unwrap();
        assert_eq!(l.program, "code");
        assert_eq!(l.args.len(), 2);
        assert_eq!(l.args[0], "-r");
        assert!(l.args[1].ends_with("b.txt"));
        let l = editor_launch("subl {file}:1", Path::new("x.txt")).unwrap();
        assert_eq!(l.args, ["x.txt:1"]);
    }

    #[test]
    fn the_editor_is_named_from_its_program() {
        assert_eq!(editor_name("code -r {file}"), "VS Code");
        assert_eq!(
            editor_name("\"C:\\tools\\notepad++.exe\" {file}"),
            "notepad++"
        );
        assert_eq!(editor_name("nvim-qt"), "nvim-qt");
    }

    #[test]
    fn the_merge_tool_template_gets_the_four_files() {
        let l = merge_launch(
            "meld {local} {base} {remote} --output \"{merged}\"",
            Path::new("/t/BASE x"),
            Path::new("/t/LOCAL"),
            Path::new("/t/REMOTE"),
            Path::new("/t/MERGED"),
        )
        .unwrap();
        assert_eq!(l.program, "meld");
        // Windows renders the paths with backslashes.
        let args: Vec<String> = l.args.iter().map(|a| a.replace('\\', "/")).collect();
        assert_eq!(
            args,
            [
                "/t/LOCAL",
                "/t/BASE x",
                "/t/REMOTE",
                "--output",
                "/t/MERGED"
            ]
        );
    }

    /// A configured tool resolves a real conflicted file: it writes `{merged}`
    /// from `{remote}` and exits 0, so the file is B's and staged; a tool that
    /// fails leaves it conflicted.
    #[cfg(unix)]
    #[test]
    fn the_merge_tool_resolves_the_file_and_a_failing_one_leaves_it_conflicted() {
        let fixture = gitpoulpi_testkit::ConflictFixture::text();
        let path = Path::new(fixture.path());
        let theirs = fixture.stage_bytes(3, fixture.path()).unwrap();
        let root = fixture.root();
        let err = open_external_merge_blocking(root, path, "sh -c \"exit 3\"").unwrap_err();
        assert!(err.contains("sh"), "{err}");
        assert!(!fixture
            .git(&["diff", "--name-only", "--diff-filter=U"])
            .is_empty());
        open_external_merge_blocking(root, path, "sh -c \"cat '{remote}' > '{merged}'\"").unwrap();
        assert_eq!(std::fs::read(root.join(path)).unwrap(), theirs);
        assert_eq!(fixture.git(&["diff", "--name-only", "--diff-filter=U"]), "");
    }
}
