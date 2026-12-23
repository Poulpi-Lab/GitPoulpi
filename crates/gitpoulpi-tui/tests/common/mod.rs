//! Shared by the `pty_*` tests: one builder that launches the real
//! `gitpoulpi-tui` binary in a pty with an isolated config directory, and
//! the `git` helpers the fixtures use.
//!
//! ```ignore
//! let (mut term, _config) = common::launch(repo.root())
//!     .session("pty-example")
//!     .config("[ui]\ngraph_renderer = \"text\"\n")
//!     .size(200, 50)
//!     .ready("initial commit")
//!     .start();
//! ```

#![allow(dead_code)]

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use xtask::pty::{Screen, Terminal};

/// The release key pair of the update tests. The app under test is a debug
/// build, which accepts one extra public key through `GITPOULPI_TEST_RELEASE_KEY`
/// (compiled out of release builds), so a fake release server can sign what
/// it serves. The project's real key is never involved.
#[allow(dead_code)]
pub fn release_signer() -> &'static gitpoulpi_testkit::signing::TestSigner {
    static SIGNER: std::sync::OnceLock<gitpoulpi_testkit::signing::TestSigner> =
        std::sync::OnceLock::new();
    SIGNER.get_or_init(gitpoulpi_testkit::signing::TestSigner::new)
}

/// The environment variable that hands [`release_signer`]'s public key to the app.
#[allow(dead_code)]
pub const RELEASE_KEY_ENV: &str = "GITPOULPI_TEST_RELEASE_KEY";

/// How long the first byte of output may take.
const FIRST_OUTPUT: Duration = Duration::from_secs(20);
/// How long the ready condition may take.
const STARTUP: Duration = Duration::from_secs(60);

type Ready = Box<dyn FnMut(&Screen) -> bool>;

/// The config directory [`Launch::start`] made, shared with the terminal.
pub type ConfigDir = std::sync::Arc<tempfile::TempDir>;

/// Shares a config directory a test made itself (for [`Launch::spawn`]) with
/// the terminal, as [`Launch::start`] does: removed once both are dropped,
/// so never under the running app.
pub fn share(term: &Terminal, dir: tempfile::TempDir) -> ConfigDir {
    let dir = std::sync::Arc::new(dir);
    term.hold(dir.clone());
    dir
}

/// A pty launch of the TUI. Start with [`launch`].
pub struct Launch {
    repo: PathBuf,
    session: String,
    implicit_session: bool,
    config: Option<String>,
    config_dir: Option<PathBuf>,
    size: (u16, u16),
    envs: Vec<(OsString, OsString)>,
    extra_args: Vec<OsString>,
    kitty_answers: bool,
    background: Option<String>,
    /// Device attributes reply parameters (see [`Launch::answer_attributes`]).
    attributes: Option<String>,
    /// XTVERSION reply text (see [`Launch::answer_version`]).
    version: Option<String>,
    /// Never answer the device attributes query (see [`Launch::mute_attributes`]).
    mute_attributes: bool,
    terminal_image: bool,
    mouse_capture: bool,
    startup: Duration,
    ready: Option<(String, Ready)>,
    /// Do not wait for the child's first output (see [`Launch::detached`]).
    detached: bool,
    /// Another executable than the built `gitpoulpi-tui` (a copy in a temp
    /// install folder, for the self-update tests).
    binary: Option<PathBuf>,
    /// Seeds the session so the commit column is off (see
    /// [`Launch::no_commit_column`]).
    no_commit_column: bool,
    /// Seeds the session so the commit column starts on its `All` list.
    commit_list_all: bool,
}

/// Launches the TUI with `repo` as its working directory.
pub fn launch(repo: impl AsRef<Path>) -> Launch {
    Launch {
        repo: repo.as_ref().to_path_buf(),
        session: "pty-test".into(),
        implicit_session: false,
        config: None,
        config_dir: None,
        size: (200, 50),
        envs: Vec::new(),
        extra_args: Vec::new(),
        kitty_answers: false,
        background: None,
        attributes: None,
        version: None,
        mute_attributes: false,
        terminal_image: false,
        mouse_capture: false,
        startup: STARTUP,
        ready: None,
        detached: false,
        binary: None,
        no_commit_column: false,
        commit_list_all: false,
    }
}

impl Launch {
    /// Runs this executable instead of the built `gitpoulpi-tui`.
    pub fn binary(mut self, path: impl AsRef<Path>) -> Self {
        self.binary = Some(path.as_ref().to_path_buf());
        self
    }

    /// Starts with the commit column turned off (what a user's "off" choice
    /// saves in the session file): the tests about the view bars at a width
    /// where the column would take the bar's room (it shows from 140
    /// columns) are not about the column.
    pub fn no_commit_column(mut self) -> Self {
        self.no_commit_column = true;
        self
    }

    /// Seeds the session so the commit column starts on its `All` list (the
    /// default is `File`): the tests about the graph in the column are not
    /// about which list a fresh session opens.
    pub fn commit_list_all(mut self) -> Self {
        self.commit_list_all = true;
        self
    }

    /// The named session (`-s`); one per test, so daemons never collide.
    pub fn session(mut self, name: &str) -> Self {
        self.session = name.into();
        self
    }

    /// No `-s`: the session is derived from the launch folder, as a
    /// plain `gitpoulpi` would. Isolation still holds through the config dir.
    pub fn implicit_session(mut self) -> Self {
        self.implicit_session = true;
        self
    }

    /// Seeds the fresh config directory with this `config.toml` (none when empty).
    pub fn config(mut self, toml: impl AsRef<str>) -> Self {
        self.config = Some(toml.as_ref().into());
        self
    }

    /// Uses a config directory the test owns instead of a fresh one.
    pub fn config_dir(mut self, dir: &Path) -> Self {
        self.config_dir = Some(dir.to_path_buf());
        self
    }

    pub fn size(mut self, cols: u16, rows: u16) -> Self {
        self.size = (cols, rows);
        self
    }

    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self {
        self.envs
            .push((key.as_ref().to_owned(), value.as_ref().to_owned()));
        self
    }

    /// An extra command-line argument for the TUI binary (after `-s`).
    pub fn arg(mut self, value: impl AsRef<OsStr>) -> Self {
        self.extra_args.push(value.as_ref().to_owned());
        self
    }

    /// Skips the "press a key to close" pause when the TUI exits.
    pub fn no_exit_pause(self) -> Self {
        self.env("GITPOULPI_NO_EXIT_PAUSE", "1")
    }

    /// Answers the kitty-keyboard query the way a kitty-protocol terminal does.
    pub fn kitty_answers(mut self) -> Self {
        self.kitty_answers = true;
        self
    }

    /// Answers the OSC 11 background query with `rgb` (`rgb:rrrr/gggg/bbbb`),
    /// as most terminals do; silent by default.
    pub fn answer_background(mut self, rgb: &str) -> Self {
        self.background = Some(rgb.to_string());
        self
    }

    /// Answers the primary device attributes query with `CSI ? <params> c`
    /// (`62;4;22` draws sixel); a plain VT100 `1;2` by default.
    pub fn answer_attributes(mut self, params: &str) -> Self {
        self.attributes = Some(params.to_string());
        self
    }

    /// Never answers the device attributes query: a terminal deaf to the
    /// whole start-up probe.
    pub fn mute_attributes(mut self) -> Self {
        self.mute_attributes = true;
        self
    }

    /// Answers XTVERSION with `name`; silent by default.
    pub fn answer_version(mut self, name: &str) -> Self {
        self.version = Some(name.to_string());
        self
    }

    /// Points the user-level folders the app writes shortcuts, aliases and
    /// launchers into at `home`, through the variables each OS reads: unix
    /// `HOME` and `XDG_*`, Windows `USERPROFILE`, `APPDATA` and `LOCALAPPDATA`.
    pub fn scratch_home(self, home: &Path) -> Self {
        if cfg!(windows) {
            self.env("USERPROFILE", home)
                .env("APPDATA", home.join("appdata"))
                .env("LOCALAPPDATA", home.join("localappdata"))
        } else {
            self.env("HOME", home)
                .env("XDG_DATA_HOME", home.join("data"))
                .env("XDG_CONFIG_HOME", home.join("config"))
        }
    }

    /// Leaves `GITPOULPI_TERMINAL_IMAGE` unset, for tests of the image graph.
    pub fn terminal_image(mut self) -> Self {
        self.terminal_image = true;
        self
    }

    /// Also waits for the child to turn mouse capture on.
    pub fn mouse_capture(mut self) -> Self {
        self.mouse_capture = true;
        self
    }

    /// Overrides the ready-wait timeout.
    pub fn startup(mut self, timeout: Duration) -> Self {
        self.startup = timeout;
        self
    }

    /// Ready once the screen shows `text`.
    pub fn ready(self, text: &str) -> Self {
        let needle = text.to_string();
        self.ready_when(&format!("{text:?} drawn"), move |s| s.contains(&needle))
    }

    /// Ready once the screen shows every one of `texts`.
    pub fn ready_all(self, texts: &[&str]) -> Self {
        let needles: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
        self.ready_when(&format!("{texts:?} drawn"), move |s| {
            needles.iter().all(|n| s.contains(n))
        })
    }

    /// Ready once `predicate` holds; `what` names it in the timeout message.
    pub fn ready_when(
        mut self,
        what: &str,
        predicate: impl FnMut(&Screen) -> bool + 'static,
    ) -> Self {
        self.ready = Some((what.into(), Box::new(predicate)));
        self
    }

    /// Returns at once, with no wait for the child to draw. For a child that
    /// does its job and exits (`gp -a` handing a folder to a running window):
    /// a ConPTY can lose the output of a process that exits straight away,
    /// so "it drew something" is not a promise the driver can keep for it.
    pub fn detached(mut self) -> Self {
        self.detached = true;
        self
    }

    /// Spawns against a config directory the test owns ([`config_dir`](Self::config_dir)).
    pub fn spawn(self) -> Terminal {
        let dir = self
            .config_dir
            .clone()
            .expect("spawn() needs config_dir(); use start() for a fresh one");
        self.run(&dir)
    }

    /// Spawns against a fresh config directory. The terminal holds one share
    /// of it ([`Terminal::hold`]) and the test gets the other, so the
    /// directory is removed once both are gone: never while the program
    /// under test still runs (it would write `recent.toml` back into a
    /// recreated folder that nothing removes), and never leaked.
    pub fn start(self) -> (Terminal, ConfigDir) {
        let dir = tempfile::tempdir().expect("temp config dir");
        if let Some(toml) = self.config.as_ref().filter(|t| !t.is_empty()) {
            std::fs::write(dir.path().join("config.toml"), toml).expect("seed config.toml");
        }
        let dir = std::sync::Arc::new(dir);
        let term = self.run(dir.path());
        term.hold(dir.clone());
        (term, dir)
    }

    fn run(self, config: &Path) -> Terminal {
        if self.commit_list_all && !self.no_commit_column {
            let dir = config.join("sessions");
            std::fs::create_dir_all(&dir).expect("sessions dir");
            let file = dir.join(format!("{}.toml", self.session));
            if !file.exists() {
                std::fs::write(&file, "[layout]\ncommit_column_mode = 2\n")
                    .expect("seed the session");
            }
        }
        if self.no_commit_column {
            let dir = config.join("sessions");
            std::fs::create_dir_all(&dir).expect("sessions dir");
            let file = dir.join(format!("{}.toml", self.session));
            if !file.exists() {
                std::fs::write(&file, "[layout]\ncommit_column = 2\n").expect("seed the session");
            }
        }
        let program = self
            .binary
            .clone()
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_gitpoulpi-tui")));
        let mut builder = Terminal::builder(program)
            .args(if self.implicit_session {
                Vec::new()
            } else {
                vec!["-s", self.session.as_str()]
            })
            .args(
                self.extra_args
                    .iter()
                    .map(|a| a.to_string_lossy().into_owned()),
            )
            .cwd(&self.repo)
            .env("GITPOULPI_CONFIG_DIR", config)
            .size(self.size.0, self.size.1);
        // Not optional by default: a pty inherits this process' environment,
        // so under WezTerm the child would draw the Graph column as an
        // inline image into a cell grid that has no pixels.
        if !self.terminal_image {
            builder = builder.env("GITPOULPI_TERMINAL_IMAGE", "off");
        }
        // Background fetching is on by default (fetch on tab open, every
        // 5 minutes); tests that are not about it must not race it. A test
        // about it overrides these with `.env(..)`.
        builder = builder
            .env("GITPOULPI_GENERAL_FETCH_ON_TAB_OPEN", "false")
            .env("GITPOULPI_GENERAL_AUTO_FETCH_INTERVAL_MINUTES", "0")
            // The once-a-day update check asks a release server: only the
            // tests about it (`pty_update_check`) turn it back on.
            .env("GITPOULPI_UPDATES_MODE", "off")
            // A repository with no saved Log widths is fitted to its
            // content on first open; the tests about something else start
            // from the automatic widths (`pty_log_column_fit_new_repo`
            // turns it back on with `.env(..)`).
            .env("GITPOULPI_NO_LOG_AUTOFIT", "1")
            // The drawn caret is what most tests read off the screen; the
            // ones about the terminal's own cursor (`pty_text_cursor`)
            // override it with `.env(..)`.
            .env("GITPOULPI_UI_TEXT_CURSOR", "drawn")
            // `ui.theme = system` falls back to COLORFGBG when the terminal
            // is silent: pin it, so a developer's own light terminal does
            // not repaint every test's expectations.
            .env("COLORFGBG", "15;0")
            // Changing the logo color rewrites the icons of installed
            // shortcuts: never the developer's own launcher entry.
            .env("XDG_DATA_HOME", config.join("xdg-data"))
            // "Open in" asks the desktop which apps open a file type
            // (`open_with`): never the developer's own installed applications.
            .env("XDG_DATA_DIRS", config.join("xdg-data-dirs"))
            .env("XDG_CONFIG_DIRS", config.join("xdg-config-dirs"))
            // A terminal program is opened in `$TERMINAL`: never the
            // developer's own terminal emulator.
            .env("TERMINAL", "")
            .env("GITPOULPI_DESKTOP_NO_HOOKS", "1");
        // The app's own temp files (the "Edit in" image copies, the external
        // diff tool's sides) go in the config dir, removed with it: the pty
        // driver ends the app with a signal, so its exit cleanup never runs.
        // Unix only: Git for Windows' shell is touchy about its temp dir.
        if cfg!(unix) {
            let tmp = config.join("tmp");
            std::fs::create_dir_all(&tmp).expect("temp dir in the config dir");
            builder = builder.env("TMPDIR", tmp);
        }
        // The "What is sent" dialog stands between an AI action and its
        // request: every test about an AI answer would stop at it. Only
        // `pty_ai_sent_dialog` turns it back on, with `.env(..)` of these
        // keys (`gitpoulpi_config::AiSentPreview`).
        for action in [
            "COMMIT_MESSAGE",
            "EXPLAIN_CHANGES",
            "STASH_MESSAGE",
            "PULL_REQUEST_DESCRIPTION",
            "COMMIT_COMPOSER",
            "CONFLICT_RESOLVE",
            "CODE_REVIEW",
            "SPLIT_COMMIT",
            "REWRITE_SCRIPT",
            "REWRITE_RULES",
        ] {
            builder = builder.env(format!("GITPOULPI_AI_SENT_PREVIEW_{action}"), "false");
        }
        // (Alone in its ConPTY the Windows build would relaunch itself in
        // Windows Terminal and count as a launcher start: the PTY driver says
        // a shell shares the console, `GITPOULPI_TEST_SHARED_CONSOLE`.)
        for (key, value) in &self.envs {
            builder = builder.env(key, value);
        }
        if self.kitty_answers {
            builder = builder.answer_kitty_keyboard();
        }
        if let Some(rgb) = &self.background {
            builder = builder.answer_background(rgb);
        }
        if let Some(params) = &self.attributes {
            builder = builder.answer_attributes(params);
        }
        if let Some(name) = &self.version {
            builder = builder.answer_version(name);
        }
        if self.mute_attributes {
            builder = builder.mute_attributes();
        }
        let term = builder.spawn().expect("spawn the TUI in a pty");
        if self.detached {
            return term;
        }
        term.wait_for_first_output(FIRST_OUTPUT)
            .unwrap_or_else(|e| panic!("the TUI drew nothing: {e}"));
        if let Some((what, predicate)) = self.ready {
            term.wait_for(&what, self.startup, predicate)
                .unwrap_or_else(|e| panic!("{e}"));
        }
        if self.mouse_capture {
            term.wait_for_mouse_capture(self.startup)
                .unwrap_or_else(|e| panic!("{e}"));
        }
        term
    }
}

/// Where the command alias `name` lands under [`Launch::scratch_home`]: a
/// symlink in `~/.local/bin` on unix, `<name>.cmd` in
/// `%LOCALAPPDATA%\Programs\GitPoulpi\bin` on Windows.
pub fn alias_file(home: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        home.join(format!("localappdata/Programs/GitPoulpi/bin/{name}.cmd"))
    } else {
        home.join(".local/bin").join(name)
    }
}

/// A fake program `name` in `dir`: an executable `/bin/sh` script running
/// `unix_body` on unix, `name.cmd` running `windows_body` (a batch file) on
/// Windows. Returns the path to run (the `.cmd` one on Windows).
pub fn fake_program(dir: &Path, name: &str, unix_body: &str, windows_body: &str) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{unix_body}\n")).expect("write the fake");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("make the fake executable");
        let _ = windows_body;
        path
    }
    #[cfg(windows)]
    {
        let path = dir.join(format!("{name}.cmd"));
        std::fs::write(&path, format!("@echo off\r\n{windows_body}\r\n")).expect("write the fake");
        let _ = unix_body;
        path
    }
}

/// Writes `content` (a `#!/bin/sh` script) to `path`, executable on unix.
/// For programs only `git` runs (a `git-<name>` command, a hook): Git for
/// Windows starts a script through its own `sh`, so one file serves both OSes.
pub fn write_sh_script(path: &Path, content: &str) {
    std::fs::write(path, content).expect("write the script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .expect("make the script executable");
    }
}

/// `dir` in front of the current `PATH`, joined with the OS separator.
pub fn path_with_first(dir: &Path) -> OsString {
    let mut dirs = vec![dir.to_path_buf()];
    dirs.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    std::env::join_paths(dirs).expect("a PATH without a separator inside an entry")
}

/// `name` as the file an install of this platform holds (`.exe` on Windows).
pub fn exe(name: &str) -> String {
    gitpoulpi_config::release::exe_name(name, &gitpoulpi_config::release::host_target())
}

/// The release archive of this platform, built from `entries`: `.zip` on
/// Windows, `.tar.gz` elsewhere (what `release::archive_name` names).
pub fn release_archive(version: &str, target: &str, entries: &[xtask::dist::Entry]) -> Vec<u8> {
    let stem = gitpoulpi_config::release::package_stem(version, target);
    if gitpoulpi_config::release::is_windows(target) {
        xtask::dist::write_zip(&stem, entries).unwrap()
    } else {
        xtask::dist::write_tar_gz(&stem, entries).unwrap()
    }
}

/// A recording stand-in for `gitpoulpi-updater`: when started with
/// `run --job <file>` it copies the job to `<rec>/job.json`, writes its
/// arguments to `<rec>/args.txt` and waits. On unix a `/bin/sh` script (the
/// app `exec`s it in the pty, so it also prints `sentinel`); on Windows a
/// real `.exe` built with `rustc` (the app copies the stub to
/// `gitpoulpi-updater.exe`, which a `.cmd` cannot be, and starts it in a new
/// console, so [`wait_updater_ran`] reads the files instead).
pub fn updater_stub(dir: &Path, rec: &Path, sentinel: &str) -> PathBuf {
    #[cfg(unix)]
    {
        fake_program(
            dir,
            "gitpoulpi-updater-stub",
            &format!(
                "cp \"$3\" '{rec}/job.json'\necho \"$@\" > '{rec}/args.txt'\n\
                 echo {sentinel}\nsleep 120",
                rec = rec.display()
            ),
            "",
        )
    }
    #[cfg(windows)]
    {
        let _ = sentinel;
        let rec = rec.to_string_lossy().replace('\\', "/");
        let source = format!(
            "fn main() {{\n\
             let args: Vec<String> = std::env::args().skip(1).collect();\n\
             std::fs::write(\"{rec}/args.txt\", args.join(\" \")).unwrap();\n\
             std::fs::copy(&args[2], \"{rec}/job.json\").unwrap();\n\
             std::thread::sleep(std::time::Duration::from_secs(8));\n}}\n"
        );
        build_rust_exe(dir, "gitpoulpi-updater-stub", &source)
    }
}

/// Builds `source` (a Rust program) with `rustc` into `<dir>/<name>.exe`: the
/// fake a Windows test needs when the program under test starts a real
/// executable (a `.cmd` or a script cannot stand in for one).
pub fn build_rust_exe(dir: &Path, name: &str, source: &str) -> PathBuf {
    let src = dir.join(format!("{name}.rs"));
    std::fs::write(&src, source).unwrap();
    let exe = dir.join(format!("{name}.exe"));
    let out = Command::new("rustc")
        .args(["--edition", "2021", "-o"])
        .arg(&exe)
        .arg(&src)
        .output()
        .expect("rustc, to build a stand-in program");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    exe
}

const FAKE_LFS_SH: &str = r#"#!/bin/sh
echo "$@" >> "$FAKE_LFS_LOG"
case "$1" in
  version) echo "git-lfs/3.5.1 (GitHub; linux amd64; go 1.21.0)" ;;
  install)
    git config --local filter.lfs.clean "git-lfs clean -- %f"
    git config --local filter.lfs.smudge "git-lfs smudge -- %f"
    git config --local filter.lfs.process "git-lfs filter-process"
    git config --local filter.lfs.required true
    hooks="$(git rev-parse --git-path hooks)"
    mkdir -p "$hooks"
    printf '#!/bin/sh\n# stand-in for the git lfs pre-push hook\nexit 0\n' > "$hooks/pre-push"
    chmod +x "$hooks/pre-push"
    ;;
esac
exit 0
"#;

/// A stand-in `git-lfs` script in `dir` (put `dir` first on `PATH`): answers
/// `version`, does what `install --local` does and appends every call to
/// `$FAKE_LFS_LOG`. On Windows it never wins: Git for Windows puts its own
/// `mingw64\bin` (and the real `git-lfs.exe`) ahead of `PATH`, so the LFS
/// tests are ignored there.
pub fn fake_git_lfs(dir: &Path) -> PathBuf {
    let path = dir.join("git-lfs");
    write_sh_script(&path, FAKE_LFS_SH);
    path
}

/// Waits until [`updater_stub`] in `rec` has run (see there).
pub fn wait_updater_ran(term: &Terminal, rec: &Path, sentinel: &str) {
    #[cfg(unix)]
    {
        let _ = rec;
        term.wait_for("the updater runs", Duration::from_secs(40), |s| {
            s.contains(sentinel)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    }
    #[cfg(windows)]
    {
        let _ = sentinel;
        let deadline = std::time::Instant::now() + Duration::from_secs(40);
        while !rec.join("job.json").is_file() {
            assert!(
                std::time::Instant::now() < deadline,
                "the updater never ran\n{}",
                term.text()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        // The stub copies the job last of its two writes' pair; let it finish.
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// A fake program that appends its arguments, one line per run, to `log`
/// (read it back with [`read_log`]).
pub fn fake_recorder(dir: &Path, name: &str, log: &Path) -> PathBuf {
    fake_program(
        dir,
        name,
        &format!("echo \"$@\" >> '{}'", log.display()),
        &format!(">> \"{}\" echo %*", log.display()),
    )
}

/// A fake program that prints `message` to stderr and exits with `code`.
pub fn fake_failing(dir: &Path, name: &str, message: &str, code: i32) -> PathBuf {
    fake_program(
        dir,
        name,
        &format!("echo {message} >&2\nexit {code}"),
        &format!("echo {message} 1>&2\r\nexit /b {code}"),
    )
}

/// `text` as the inside of a TOML basic string (`"..."`): backslashes (Windows
/// paths) and quotes escaped.
pub fn toml_escape(text: impl AsRef<str>) -> String {
    text.as_ref().replace('\\', "\\\\").replace('"', "\\\"")
}

/// A path as the inside of a TOML basic string.
pub fn toml_path(path: &Path) -> String {
    toml_escape(path.to_string_lossy())
}

/// The text of a log a fake wrote, with Windows line endings normalised and
/// empty when it does not exist yet.
pub fn read_log(path: &Path) -> String {
    let text = std::fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    // A fake still writing its line has not ended it: that line is not there yet.
    match text.rfind('\n') {
        Some(end) => text[..=end].to_string(),
        None => String::new(),
    }
}

/// Runs `git` in `repo` and returns its stdout.
pub fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .expect("run git");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Runs `git` in `repo`, panics unless it succeeds, returns trimmed stdout.
pub fn git_trimmed(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Runs `git` in `repo` and panics, with its stderr, unless it succeeds.
pub fn git_ok(repo: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        // An `init` makes a repository GitPoulpi can read, whatever git's default is.
        .env("GIT_DEFAULT_HASH", "sha1")
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Repeats an idempotent `act` until `predicate` holds, for effects the TUI
/// can lose to a race the test cannot see (a status message wiped by a late
/// daemon refresh, a key landing mid-action). Only a timeout retries; a dead
/// child fails at once. Not a blind sleep: it returns the moment the result
/// shows.
pub fn retry_until(
    term: &mut Terminal,
    what: &str,
    tries: usize,
    per_try: Duration,
    mut act: impl FnMut(&mut Terminal),
    mut predicate: impl FnMut(&Screen) -> bool,
) -> Screen {
    let mut last = None;
    for _ in 0..tries {
        act(term);
        match term.wait_for(what, per_try, &mut predicate) {
            Ok(screen) => return screen,
            Err(e @ xtask::pty::Error::Timeout { .. }) => last = Some(e),
            Err(e) => panic!("{e}"),
        }
    }
    panic!("{}", last.expect("tries must be at least 1"));
}

/// Presses Escape, one at a time, until `predicate` holds: for a state
/// that takes several Escapes (empty a field, then close the dialog, then
/// Settings), where the count depends on what had focus.
///
/// Each Escape waits for the screen change it causes before the next key
/// goes out. Two Escapes, or an Escape and a click, read in one go reach
/// crossterm as `ESC ESC ...`: it takes both ESC bytes as one Escape (and a
/// click's press as typed text), so a key sent too soon is lost. No Escape
/// is sent once `predicate` holds.
pub fn escape_until(
    term: &mut Terminal,
    what: &str,
    mut predicate: impl FnMut(&Screen) -> bool,
) -> Screen {
    for _ in 0..6 {
        let before = term
            .wait_for_stable(Duration::from_millis(150), Duration::from_secs(2))
            .unwrap_or_else(|_| term.screen());
        if predicate(&before) {
            return before;
        }
        let before = before.text();
        term.send_keys("Escape").expect("press Escape");
        // An Escape with nothing to show (a field losing focus) times out
        // here; by then it has long been read.
        let _ = term.wait_for(
            "the screen to change after Escape",
            Duration::from_secs(3),
            |s| s.text() != before,
        );
    }
    term.wait_for(what, Duration::from_secs(20), predicate)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

/// Right-clicks the text `needle` (one cell in) until `predicate` holds.
///
/// A right-click sent as soon as the row is drawn can be dropped: the row is
/// drawn before its hit target is registered. The row is re-located on every
/// attempt.
pub fn right_click_text_until(
    term: &mut Terminal,
    needle: &str,
    what: &str,
    predicate: impl FnMut(&Screen) -> bool,
) -> Screen {
    retry_until(
        term,
        what,
        8,
        Duration::from_secs(4),
        |t| {
            if let Some((col, row)) = t.screen().find(needle) {
                t.right_click(col + 1, row).unwrap();
            }
        },
        predicate,
    )
}

/// Left-clicks the text `needle` (one cell in) until `predicate` holds.
///
/// A click sent as soon as a button is drawn can be dropped on a loaded
/// machine: the cell is painted before its hit target is registered. The text
/// is re-located on every attempt, and nothing is clicked once the predicate
/// already holds, so a button that toggles (Details) is never toggled back by
/// a retry that raced a slow first click.
pub fn click_text_until(
    term: &mut Terminal,
    needle: &str,
    what: &str,
    mut predicate: impl FnMut(&Screen) -> bool,
) -> Screen {
    let mut last = None;
    for _ in 0..6 {
        let screen = term.screen();
        if predicate(&screen) {
            return screen;
        }
        if let Some((col, row)) = screen.find(needle) {
            term.click(col + 1, row).unwrap();
        }
        match term.wait_for(what, Duration::from_secs(10), &mut predicate) {
            Ok(screen) => return screen,
            Err(e @ xtask::pty::Error::Timeout { .. }) => last = Some(e),
            Err(e) => panic!("{e}"),
        }
    }
    panic!("{}\n{}", last.expect("at least one try"), term.text());
}

/// Waits for the status line's error `error: {title}` (a failed operation has
/// no card), asserts no card is drawn, and clicks it: the Activity Log opens
/// on the entry. Returns the screen the error was found on.
pub fn open_status_error(term: &mut Terminal, title: &str) -> Screen {
    let needle = format!("error: {title}");
    let screen = term
        .wait_for(
            "the failure in the status line",
            Duration::from_secs(30),
            |s| s.contains(&needle),
        )
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        !screen.contains(" Details ") && !screen.contains(&format!("{title} \u{2500}")),
        "a failure has no card:\n{}",
        screen.text()
    );
    let (row, line) = screen
        .text()
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains(&needle))
        .map(|(i, l)| (i, l.to_string()))
        .expect("the error line");
    let col = line[..line.find("error:").unwrap()].chars().count();
    term.click(col as u16 + 2, row as u16).expect("click it");
    screen
}

/// Runs `git` in `repo`; `Some(trimmed stdout)` only if it succeeded.
///
/// For polling a repository the TUI is writing to: git can fail for an
/// instant mid-operation (`git stash list` during a pop), which a poll must
/// treat as "not yet" rather than panic.
pub fn git_try(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// One daemon request on a fresh connection to `session`'s daemon, as the
/// CLI and MCP tools send it. `config` is the TUI's `GITPOULPI_CONFIG_DIR`.
pub fn daemon_call(
    config: &Path,
    session: &str,
    command: gitpoulpi_core::domain::OperationKind,
    args: impl serde::Serialize,
) -> serde_json::Value {
    let port_file = config.join("sessions").join(format!("{session}.port"));
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut client = gitpoulpi_ipc::Client::connect(
            &gitpoulpi_ipc::discovery::endpoint(&port_file)
                .expect("the session published its discovery files"),
        )
        .await
        .expect("connect to the session's daemon");
        let response = client
            .call(&gitpoulpi_ipc::Request {
                id: 1,
                session: session.into(),
                repo: None,
                command,
                args: serde_json::to_value(args).unwrap(),
            })
            .await;
        // A shutdown may close the connection before its reply is written.
        let response = match response {
            Err(_) if command == gitpoulpi_core::domain::OperationKind::Shutdown => {
                return serde_json::json!({ "closed": true });
            }
            r => r.expect("call"),
        };
        match response.result {
            Ok(v) => v,
            Err(e) => serde_json::json!({ "error": e.message }),
        }
    })
}

/// What `gitpoulpi ui show ...` does: sends `intent` to `session`'s daemon
/// (which routes it to the attached TUI window) in the agent's `control`
/// mode and returns the window's answer.
pub fn ui_show_as(
    config: &Path,
    session: &str,
    intent: gitpoulpi_ipc::ui::UiIntent,
    control: gitpoulpi_core::domain::UiControl,
) -> gitpoulpi_ipc::ui::UiOutcome {
    let v = daemon_call(
        config,
        session,
        gitpoulpi_core::domain::OperationKind::UiShow,
        gitpoulpi_ipc::ui::UiShowArgs {
            viewer: None,
            intent,
            origin: gitpoulpi_ipc::ui::UiOrigin {
                client: "claude-code".into(),
                label: None,
                control,
            },
            timeout_ms: Some(10_000),
        },
    );
    serde_json::from_value(v.clone()).unwrap_or_else(|_| panic!("an outcome, got {v}"))
}

/// [`ui_show_as`] in `auto` mode: the agent lets the window move at once.
pub fn ui_show(
    config: &Path,
    session: &str,
    intent: gitpoulpi_ipc::ui::UiIntent,
) -> gitpoulpi_ipc::ui::UiOutcome {
    ui_show_as(
        config,
        session,
        intent,
        gitpoulpi_core::domain::UiControl::Auto,
    )
}

/// `ui state`: what the window reports about itself.
pub fn ui_state(config: &Path, session: &str) -> gitpoulpi_ipc::ui::UiState {
    let v = daemon_call(
        config,
        session,
        gitpoulpi_core::domain::OperationKind::UiQuery,
        gitpoulpi_ipc::ui::UiQueryArgs::State {
            viewer: None,
            include_text: false,
        },
    );
    serde_json::from_value(v.clone()).unwrap_or_else(|_| panic!("a state, got {v}"))
}

/// `ui state --text`: the state with the visible text of the central pane.
pub fn ui_state_text(config: &Path, session: &str) -> gitpoulpi_ipc::ui::UiState {
    let v = daemon_call(
        config,
        session,
        gitpoulpi_core::domain::OperationKind::UiQuery,
        gitpoulpi_ipc::ui::UiQueryArgs::State {
            viewer: None,
            include_text: true,
        },
    );
    serde_json::from_value(v.clone()).unwrap_or_else(|_| panic!("a state, got {v}"))
}

/// Waits until a TUI window is attached to `session`'s daemon.
pub fn wait_for_viewer(config: &Path, session: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let v = daemon_call(
            config,
            session,
            gitpoulpi_core::domain::OperationKind::UiQuery,
            gitpoulpi_ipc::ui::UiQueryArgs::Viewers,
        );
        if v.as_array().is_some_and(|a| !a.is_empty()) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no window attached to {session}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// With Settings open, clicks the sidebar entry titled `title` and waits for
/// the body to show it (`<title> - global` / ` - repo-specific`). Navigating
/// by title, not by a count of `Down` presses, keeps a test valid when the
/// page list changes. `nth` picks among several entries with the same title
/// (the AI page is listed twice: global, then repo-specific).
pub fn settings_page_nth(term: &mut Terminal, title: &str, nth: usize) {
    let step = Duration::from_secs(20);
    let screen = term
        .wait_for(&format!("the {title} entry in the sidebar"), step, |s| {
            s.find_all(title)
                .iter()
                .filter(|(c, r)| *c < 28 && *r >= 3)
                .count()
                > nth
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (col, row) = screen
        .find_all(title)
        .into_iter()
        .filter(|(c, r)| *c < 28 && *r >= 3)
        .nth(nth)
        .unwrap();
    term.click(col + 1, row).expect("click the sidebar entry");
    term.wait_for(&format!("the {title} page"), step, |s| {
        s.contains(&format!("{title} - global")) || s.contains(&format!("{title} - repo-specific"))
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

/// [`settings_page_nth`] for a title that is listed once.
pub fn settings_page(term: &mut Terminal, title: &str) {
    settings_page_nth(term, title, 0);
}

/// Clicks the sub-tab `label` (`General`, or the list tab's name) of the
/// master-detail Settings page in front. The strip is the row under the page
/// title, right of the sidebar.
pub fn settings_tab(term: &mut Terminal, label: &str) {
    let step = Duration::from_secs(20);
    let screen = term
        .wait_for(&format!("the {label} sub-tab"), step, |s| {
            tab_cell(s, label).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = tab_cell(&screen, label).expect("the predicate matched");
    term.click(col + 1, row).expect("click the sub-tab");
    // Let the page repaint (and a double-click window pass) before going on.
    std::thread::sleep(Duration::from_millis(300));
}

/// Where the strip's tab `label` starts: on the row of the `General` tab,
/// right of the 28-column sidebar.
fn tab_cell(s: &Screen, label: &str) -> Option<(u16, u16)> {
    let (_, strip) = s
        .find_all(" General ")
        .into_iter()
        .find(|(c, r)| *c >= 28 && *r >= 2)?;
    s.find_all(&format!(" {label} "))
        .into_iter()
        .find(|(c, r)| *c >= 28 && *r == strip)
}

/// Where a Settings choice showing `value` is drawn: the value, padded
/// inside its band, then the `▾` arrow (`direct      ▾`). Returns the cell of
/// the value's first letter, or `None` when no such choice is on screen.
/// The band pads the value, so `"direct ▾"` as one string never appears.
pub fn choice_at(screen: &Screen, value: &str) -> Option<(u16, u16)> {
    screen.find_all(value).into_iter().find(|&(_, row)| {
        let line = screen.line(row);
        line.find(value).is_some_and(|i| {
            let rest = &line[i + value.len()..];
            rest.starts_with(' ') && rest.trim_start_matches(' ').starts_with('\u{25BE}')
        })
    })
}

/// [`choice_at`] as a wait predicate target: waits until the choice shows.
pub fn wait_for_choice(term: &Terminal, value: &str, timeout: Duration) -> (u16, u16) {
    let screen = term
        .wait_for(&format!("a choice showing {value:?}"), timeout, |s| {
            choice_at(s, value).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    choice_at(&screen, value).expect("predicate just matched")
}

/// Scrolls the Settings body with the wheel until `text` is on screen, and
/// returns where it is. Every row now carries its wrapped help, so pages are
/// taller than the terminal and a row can sit below the fold: a test that
/// needs one asks for it by name instead of assuming it is drawn.
pub fn scroll_settings_to(term: &mut Terminal, text: &str, timeout: Duration) -> (u16, u16) {
    let screen = scroll_settings_until(term, &format!("{text:?}"), timeout, |s| s.contains(text));
    screen.find(text).expect("predicate just matched")
}

/// [`scroll_settings_to`] for a choice showing `value` (see [`choice_at`]).
pub fn scroll_settings_to_choice(
    term: &mut Terminal,
    value: &str,
    timeout: Duration,
) -> (u16, u16) {
    let screen =
        scroll_settings_until(term, &format!("a choice showing {value:?}"), timeout, |s| {
            choice_at(s, value).is_some()
        });
    choice_at(&screen, value).expect("predicate just matched")
}

fn scroll_settings_until(
    term: &mut Terminal,
    what: &str,
    timeout: Duration,
    found: impl Fn(&Screen) -> bool,
) -> Screen {
    let row = term.screen().rows() / 2;
    wheel_until(term, what, (100, row), true, timeout, found)
}

/// Turns the wheel at `at`, one notch at a time, until `found` holds, and
/// returns that screen with no notch left on its way.
///
/// A notch is sent only once the last one was painted. Sent on a timer (or
/// all at once), the notches a loaded app has not read yet move the page
/// after the target was seen, and the click that follows lands on another
/// row.
pub fn wheel_until(
    term: &mut Terminal,
    what: &str,
    at: (u16, u16),
    down: bool,
    timeout: Duration,
    found: impl Fn(&Screen) -> bool,
) -> Screen {
    let deadline = std::time::Instant::now() + xtask::pty::scaled(timeout);
    let mut screen = term.screen();
    while !found(&screen) {
        assert!(
            std::time::Instant::now() < deadline,
            "{what} never scrolled into view\n{}",
            screen.text()
        );
        term.scroll(down, at.0, at.1).expect("turn the wheel");
        // A page that cannot scroll (its end, or not loaded yet) does not
        // move: look again after a while.
        screen = term
            .wait_for("the notch painted", Duration::from_secs(5), |s| {
                rows_moved(&screen, s)
            })
            .unwrap_or_else(|_| term.screen());
    }
    screen
}

/// Whether the text of `now` is that of `before` some rows up or down: more
/// lines match shifted than in place. "The screen changed" is not enough to
/// say a notch was painted, a value the last click set may show up just then.
fn rows_moved(before: &Screen, now: &Screen) -> bool {
    let lines = |s: &Screen| -> Vec<String> {
        // Without the last cells: a scrollbar moves the other way.
        (0..s.rows())
            .map(|r| {
                let line: Vec<char> = s.line(r).chars().skip(28).collect();
                line[..line.len().saturating_sub(4)].iter().collect()
            })
            .collect()
    };
    let (old, new) = (lines(before), lines(now));
    let matching = |shift: usize, from: &[String], to: &[String]| {
        from.iter()
            .skip(shift)
            .zip(to)
            .filter(|(a, b)| a == b && a.chars().any(char::is_alphanumeric))
            .count()
    };
    let still = matching(0, &old, &new);
    (1..=10).any(|k| matching(k, &old, &new) > still || matching(k, &new, &old) > still)
}

/// Confirms a removal dialog ("... This cannot be undone.", buttons
/// `Cancel` and the confirm button to its right) by clicking the confirm
/// button, whatever its label.
pub fn confirm_removal(term: &mut Terminal, timeout: Duration) {
    let screen = term
        .wait_for("the removal confirmation", timeout, |s| {
            // "This cannot": a long label wraps the sentence before "be".
            s.contains("This cannot") && s.contains("Cancel")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (cancel_col, row) = screen.find("Cancel").expect("the Cancel button");
    let mut col = cancel_col + "Cancel".len() as u16;
    while screen
        .cell(col, row)
        .is_some_and(|c| c.text.trim().is_empty())
    {
        col += 1;
    }
    term.click(col + 1, row).expect("click the confirm button");
}

/// The chrome rows that sit outside every pane and box: the status line, and
/// (in whatever order the layout puts them) the tab bar and the toolbar.
///
/// The status line is first or last under the window frame, above or below
/// the toolbar and the tab bar, so no fixed row is right in every layout. What
/// the three bands share is that each is one plain line of text between the
/// frame's side borders: no pane border, popup or box is drawn on that row. A
/// row with a box-drawing character between its first and last cell is
/// therefore never one of them. Typed text can only land here through the
/// status line (the tab bar and the toolbar never echo input), so an assertion
/// that a sentinel is absent from this text is not vacuous in any layout.
/// Empty when no such row is on screen (a full-window page such as Settings
/// has no status line); `pty_status_line_never_types` proves on real screens
/// that every layout's status line is found, so an empty result is not a
/// silent miss.
pub fn status_line_text(screen: &Screen) -> String {
    const BOX: &str = "\u{2502}\u{256d}\u{256e}\u{2570}\u{256f}\u{2500}\u{250c}\u{2510}\u{2514}\u{2518}\u{251c}\u{2524}\u{252c}\u{2534}\u{253c}";
    let mut rows = Vec::new();
    for row in 1..screen.rows().saturating_sub(1) {
        let line = screen.line(row);
        let cells: Vec<char> = line.trim_end().chars().collect();
        let framed = cells.first() == Some(&'\u{2502}') && cells.last() == Some(&'\u{2502}');
        if framed && cells.len() > 2 && !cells[1..cells.len() - 1].iter().any(|c| BOX.contains(*c))
        {
            rows.push(line);
        }
    }
    rows.join("\n")
}
