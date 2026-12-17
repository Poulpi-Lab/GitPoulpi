//! A fake external program for tests that works the same on every platform: an AI agent that keeps the
//! prompts it is given, a terminal, editor or tool launcher that records its arguments, a program that
//! hangs until it is killed.
//!
//! It is one small std-only Rust program (`fake_program_main.rs`), compiled with the `rustc` that built
//! the tests once per source version into the system temp directory, then copied under the name a test
//! asks for (`name`, `name.exe` on Windows). No shell script: a `.cmd` cannot keep its stdin portably and
//! `cmd` mangles `& | < > % ^`, a `sh` script needs an exec bit. The copy reads what to do from two files
//! next to it (`name.fake`, `name.answer`), written by [`FakeProgram::write`].

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const SOURCE: &str = include_str!("fake_program_main.rs");

fn hash_of(text: &str) -> String {
    // FNV-1a: only to name the compiled file after its source.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

fn build() -> PathBuf {
    let dir = std::env::temp_dir();
    let out = dir.join(format!("gitpoulpi-fake-program-{}{EXE}", hash_of(SOURCE)));
    if out.exists() {
        return out;
    }
    let pid = std::process::id();
    let src = dir.join(format!("gitpoulpi-fake-program-{pid}.rs"));
    let tmp = dir.join(format!("gitpoulpi-fake-program-{pid}.tmp{EXE}"));
    std::fs::write(&src, SOURCE).expect("write the fake program source");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let status = Command::new(rustc)
        .args(["--edition", "2021", "-O", "-o"])
        .arg(&tmp)
        .arg(&src)
        .status()
        .expect("run rustc for the fake program");
    assert!(status.success(), "the fake program did not compile");
    let _ = std::fs::remove_file(&src);
    // Another test process may have won the race: either file is fine.
    if std::fs::rename(&tmp, &out).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    assert!(out.exists(), "the fake program is missing");
    out
}

fn compiled() -> &'static PathBuf {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(build)
}

/// What a fake program does, written into a folder by [`FakeProgram::write`].
#[derive(Debug, Clone, Default)]
pub struct FakeProgram {
    name: String,
    answer: String,
    log: Option<(PathBuf, String)>,
    prompts: bool,
    sleep_secs: u64,
    exit_code: i32,
}

impl FakeProgram {
    /// A program called `name` (plus `.exe` on Windows) that prints nothing and exits 0.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ..Self::default()
        }
    }

    /// Prints `answer`, each of its lines ended by `\n`.
    pub fn answer(mut self, answer: &str) -> Self {
        self.answer = answer.lines().map(|l| format!("{l}\n")).collect();
        self
    }

    /// Appends one line per run to `log`: `prefix` and the arguments, joined by spaces (the arguments
    /// alone when `prefix` is empty), as `echo "prefix $@" >> log` would.
    pub fn log_args(mut self, log: &Path, prefix: &str) -> Self {
        self.log = Some((log.to_path_buf(), prefix.to_string()));
        self
    }

    /// Keeps all of its stdin in the first free `prompt.N` (N from 1) of its folder, read back with
    /// [`kept_prompts`]. An AI agent's prompt arrives on stdin.
    pub fn keep_prompts(mut self) -> Self {
        self.prompts = true;
        self
    }

    /// Waits `seconds` (after keeping the prompt) before it answers.
    pub fn sleep_secs(mut self, seconds: u64) -> Self {
        self.sleep_secs = seconds;
        self
    }

    /// Exits with `code`.
    pub fn exit_code(mut self, code: i32) -> Self {
        self.exit_code = code;
        self
    }

    /// Writes the program and its settings into `dir`; returns the program's path.
    pub fn write(&self, dir: &Path) -> PathBuf {
        let path = dir.join(format!("{}{EXE}", self.name));
        std::fs::copy(compiled(), &path).expect("copy the fake program");
        let mut settings = String::new();
        if let Some((log, prefix)) = &self.log {
            settings.push_str(&format!("log={}\nprefix={prefix}\n", log.display()));
        }
        if self.prompts {
            settings.push_str("prompts=1\n");
        }
        settings.push_str(&format!(
            "sleep={}\nexit={}\n",
            self.sleep_secs, self.exit_code
        ));
        std::fs::write(dir.join(format!("{}.fake", self.name)), settings)
            .expect("write the fake program's settings");
        std::fs::write(dir.join(format!("{}.answer", self.name)), &self.answer)
            .expect("write the fake program's answer");
        path
    }
}

/// The prompts the [`FakeProgram::keep_prompts`] programs of `dir` were given, oldest first.
pub fn kept_prompts(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(text) = std::fs::read_to_string(dir.join(format!("prompt.{}", out.len() + 1))) {
        out.push(text);
    }
    out
}
