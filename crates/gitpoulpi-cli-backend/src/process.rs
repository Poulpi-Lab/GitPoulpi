use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

use gitpoulpi_core::domain::NetworkAuth;
use gitpoulpi_core::Result;

use crate::exec::{GitCommand, Pipe, RemoteCommand};
use crate::runner::{self, GitRequest, GitRunner};

/// `-c key=value` overrides prepended to *every* git invocation.
///
/// The user's own git config must never change what this backend parses:
/// a global `diff.mnemonicPrefix = true` makes git emit `i/f.txt w/f.txt`
/// instead of `a/f.txt b/f.txt`, which breaks every diff and staging
/// operation.
///
/// Only output *shape* is pinned. Anything expressing what the user wants
/// git to do (signing, hooks, push/fetch defaults, autocrlf, credentials,
/// `insteadOf`) is left alone, which is why the global config is
/// overridden key by key rather than suppressed with `GIT_CONFIG_GLOBAL`.
///
/// `diff.external` is *not* in this list: `-c diff.external=` sets it to
/// the empty string and git then fails with "cannot run : No such file or
/// directory". Diff commands pass `--no-ext-diff` instead.
const CONFIG_OVERRIDES: &[&str] = &[
    // `color.ui = always` would inject ANSI escapes into output that is
    // parsed, not displayed.
    "color.ui=false",
    // Non-ASCII paths verbatim instead of `"\303\251.txt"` octal escapes.
    "core.quotepath=false",
    // The knobs that move diff path prefixes off `a/` and `b/`.
    "diff.mnemonicprefix=false",
    "diff.noprefix=false",
    "diff.srcprefix=a/",
    "diff.dstprefix=b/",
    // `log.showSignature = true` interleaves gpg output into `git log`.
    "log.showsignature=false",
    // Paths relative to the repo root, whatever the process' cwd is.
    "status.relativepaths=false",
    // Output is read back as UTF-8, so ask for UTF-8.
    "i18n.logoutputencoding=UTF-8",
];

/// Environment variables that must not leak in from the parent process.
///
/// `GIT_DIR` and friends are set by git itself when it runs a hook, so a
/// GitPoulpi launched from inside one would otherwise operate on whatever
/// repository that hook belonged to rather than on `repo_root`.
const CLEARED_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
    "GIT_EXTERNAL_DIFF",
    "GIT_PAGER",
    // Inherited `-c` overrides; ours are passed as arguments, and git
    // rebuilds this variable from them for its own subprocesses.
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    // git-lfs knobs: a stray value in GitPoulpi's own environment must not
    // silently skip smudging or redirect progress in every child. The
    // operations that want them set them explicitly.
    "GIT_LFS_SKIP_SMUDGE",
    "GIT_LFS_PROGRESS",
];

/// Transports a network operation may use: the web, ssh, the git daemon and
/// local paths (`file` only when the user started the operation, which is
/// what `user` means). Everything else, remote helpers such as `ext::`
/// included, is off.
const TRANSPORT_ALLOWLIST: &[&str] = &[
    "protocol.allow=never",
    "protocol.https.allow=always",
    "protocol.http.allow=always",
    "protocol.ssh.allow=always",
    "protocol.git.allow=always",
    "protocol.file.allow=user",
];

/// Prepends the global flags and config overrides to a command's own
/// arguments. `--no-pager` is belt-and-braces - git already skips the
/// pager when stdout is a pipe - but costs nothing and covers
/// `GIT_PAGER`-style surprises.
fn full_args(args: &[&str]) -> Vec<String> {
    full_args_with(&[], args)
}

/// [`full_args`] with `extra` (already `-c key=value` pairs, see
/// [`apply_network_auth`]) among the global options, after the transport
/// allowlist and the shape overrides and before the command's own arguments.
fn full_args_with(extra: &[String], args: &[&str]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len() + CONFIG_OVERRIDES.len() * 2 + extra.len() + 1);
    out.push("--no-pager".to_string());
    // Submodule clones run with `GIT_PROTOCOL_FROM_USER=0`, which `user`
    // would refuse for a local-path submodule: allow `file` for those.
    let submodules = args
        .iter()
        .any(|a| *a == "submodule" || *a == "--recurse-submodules");
    for kv in TRANSPORT_ALLOWLIST {
        out.push("-c".to_string());
        let kv = if submodules && *kv == "protocol.file.allow=user" {
            "protocol.file.allow=always"
        } else {
            kv
        };
        out.push(kv.to_string());
    }
    for kv in CONFIG_OVERRIDES {
        out.push("-c".to_string());
        out.push((*kv).to_string());
    }
    out.extend(extra.iter().cloned());
    out.extend(args.iter().map(|a| (*a).to_string()));
    out
}

thread_local! {
    static SPAWNS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Every `git` command built by any thread of this process (an always-on
/// atomic: one relaxed add per spawn, which is nothing next to a spawn).
static TOTAL_SPAWNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Counts a `git` command about to be built and, inside a recording, logs
/// it with the kind of git that runs it (`runner`'s kind, else
/// [`SPAWN_KIND`]).
fn count_spawn(args: &[&str], runner: Option<&dyn GitRunner>) {
    SPAWNS.with(|c| c.set(c.get() + 1));
    TOTAL_SPAWNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let kind = runner.map_or(SPAWN_KIND, |r| r.kind());
    let recorded = SPAWN_LOG.with(|log| match log.borrow_mut().as_mut() {
        Some(lines) => {
            lines.push(Logged::spawn(spawn_line(args), kind));
            true
        }
        None => false,
    });
    if !recorded {
        let _ = TASK_SPAWN_LOG.try_with(|log| {
            log.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Logged::spawn(spawn_line(args), kind));
        });
    }
}

/// What a recording started on this thread or task: each command line with
/// the kind of git that ran it and when it was built.
type SpawnLog = Vec<Logged>;

/// One line of a recording: a process started, or a request answered by a
/// kept process (`kept.rs`), which knows its own duration.
#[derive(Debug, Clone)]
struct Logged {
    args: String,
    at: std::time::Instant,
    kind: &'static str,
    took: Option<std::time::Duration>,
}

impl Logged {
    fn spawn(args: String, kind: &'static str) -> Self {
        Self {
            args,
            at: std::time::Instant::now(),
            kind,
            took: None,
        }
    }
}

/// Records a request a kept process answered (`kept.rs`) in the recording
/// running on this thread or task, if any. Not a spawn: no count moves.
pub(crate) fn record_kept(args: String, took: std::time::Duration, kind: &'static str) {
    let now = std::time::Instant::now();
    let entry = Logged {
        args,
        at: now.checked_sub(took).unwrap_or(now),
        kind,
        took: Some(took),
    };
    let recorded = SPAWN_LOG.with(|log| match log.borrow_mut().as_mut() {
        Some(lines) => {
            lines.push(entry.clone());
            true
        }
        None => false,
    });
    if !recorded {
        let _ = TASK_SPAWN_LOG.try_with(|log| {
            log.lock().unwrap_or_else(|e| e.into_inner()).push(entry);
        });
    }
}

tokio::task_local! {
    /// [`recording_spawns_async`]'s log: the network operations run on
    /// tokio's threads, so a thread-local cannot follow them.
    static TASK_SPAWN_LOG: std::sync::Arc<std::sync::Mutex<SpawnLog>>;
}

/// The kind of git [`recording_spawns`] reports for a process of this
/// backend run by the git program (a runner reports its own kind, `wsl`).
pub const SPAWN_KIND: &str = "system git";

/// One process a recording saw: its command line, the kind of git that ran
/// it and the time from its start to the next one's (or to the end of the
/// recording).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedSpawn {
    pub args: String,
    pub took: std::time::Duration,
    /// [`SPAWN_KIND`] for a process started, a runner's kind (`wsl`) for one
    /// it started, `KEPT_KIND` for a request a kept process answered.
    pub kind: &'static str,
}

fn durations(log: SpawnLog, end: std::time::Instant) -> Vec<RecordedSpawn> {
    let starts: Vec<std::time::Instant> = log.iter().map(|l| l.at).collect();
    log.into_iter()
        .enumerate()
        .map(|(i, l)| RecordedSpawn {
            args: l.args,
            kind: l.kind,
            took: l.took.unwrap_or_else(|| {
                starts
                    .get(i + 1)
                    .copied()
                    .unwrap_or(end)
                    .saturating_duration_since(l.at)
            }),
        })
        .collect()
}

/// [`recording_spawns`] for async work (a transfer): the processes `work`
/// starts on any thread of its task.
pub async fn recording_spawns_async<F: std::future::Future>(
    work: F,
) -> (F::Output, Vec<RecordedSpawn>) {
    let log: std::sync::Arc<std::sync::Mutex<SpawnLog>> = Default::default();
    let result = TASK_SPAWN_LOG
        .scope(std::sync::Arc::clone(&log), work)
        .await;
    let end = std::time::Instant::now();
    let log = std::mem::take(&mut *log.lock().unwrap_or_else(|e| e.into_inner()));
    (result, durations(log, end))
}

/// One recorded command line: the arguments joined by spaces, cut at 160
/// characters (a log line, not a transcript).
fn spawn_line(args: &[&str]) -> String {
    const MAX_CHARS: usize = 160;
    let line = args.join(" ");
    if line.chars().count() <= MAX_CHARS {
        return line;
    }
    let mut cut: String = line.chars().take(MAX_CHARS).collect();
    cut.push('\u{2026}');
    cut
}

thread_local! {
    /// The command lines [`recording_spawns`] is collecting on this thread.
    static SPAWN_LOG: std::cell::RefCell<Option<SpawnLog>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
mod spawn_log_tests {
    use super::*;

    #[test]
    fn a_recording_lists_the_commands_built_inside_it_only() {
        let _ = git(Path::new("."), &["version"]);
        let ((), outer) = recording_spawns(|| {
            let _ = git(Path::new("."), &["status", "-z"]);
            let ((), inner) = recording_spawns(|| {
                let _ = git(Path::new("."), &["rev-parse", "HEAD"]);
            });
            assert_eq!(inner.len(), 1);
            assert_eq!(inner[0].args, "rev-parse HEAD");
        });
        let lines: Vec<&str> = outer.iter().map(|s| s.args.as_str()).collect();
        assert_eq!(lines, ["status -z", "rev-parse HEAD"]);
        let long = "x".repeat(400);
        assert_eq!(spawn_line(&["log", &long]).chars().count(), 161);
    }

    struct Wsl;
    impl GitRunner for Wsl {
        fn kind(&self) -> &'static str {
            "wsl"
        }
        fn ready(&self) -> Result<()> {
            Ok(())
        }
        fn spawn(&self, _: GitRequest) -> std::io::Result<runner::RemoteChild> {
            Err(std::io::Error::other("not spawned"))
        }
        fn to_git_path(&self, host: &Path) -> Result<String> {
            Ok(host.display().to_string())
        }
        fn to_host_path(&self, git: &str) -> PathBuf {
            PathBuf::from(git)
        }
        fn map_message(&self, text: &str) -> String {
            text.into()
        }
        fn git_version(&self) -> Option<(u32, u32)> {
            None
        }
    }

    #[test]
    fn a_recording_names_the_kind_of_git_of_each_command() {
        let ((), calls) = recording_spawns(|| {
            let _ = git(Path::new("."), &["status", "-z"]);
            let _scope = runner::enter(Some(std::sync::Arc::new(Wsl)));
            let _ = git(Path::new("."), &["rev-parse", "HEAD"]);
        });
        let kinds: Vec<(&str, &str)> = calls.iter().map(|s| (s.args.as_str(), s.kind)).collect();
        assert_eq!(
            kinds,
            [("status -z", SPAWN_KIND), ("rev-parse HEAD", "wsl")]
        );
    }
}

/// Runs `f` and returns what it returned with the `git` processes it
/// started on this thread, in order (the daemon's request trace,
/// `gitpoulpi_ipc::trace`). Off a recording, a spawn costs a thread-local
/// and a task-local check. Nested calls each see their own spawns.
pub fn recording_spawns<R>(f: impl FnOnce() -> R) -> (R, Vec<RecordedSpawn>) {
    let outer = SPAWN_LOG.with(|log| log.borrow_mut().replace(Vec::new()));
    let result = f();
    let end = std::time::Instant::now();
    let mine = SPAWN_LOG.with(|log| {
        let mut log = log.borrow_mut();
        let mine = log.take().unwrap_or_default();
        if let Some(mut outer) = outer {
            outer.extend(mine.iter().cloned());
            *log = Some(outer);
        }
        mine
    });
    (result, durations(mine, end))
}

/// How many `git` commands the whole process has built so far, on any
/// thread. Unlike the per-thread count it sees the daemon's worker threads, so
/// the daemon tests and `xtask perf` use it; callers that share a process
/// with other git users must serialise themselves to diff it.
pub fn total_spawn_count() -> u64 {
    TOTAL_SPAWNS.load(std::sync::atomic::Ordering::Relaxed)
}

/// How many `git` commands the calling thread has built so far (every spawn
/// goes through [`git`] or [`git_async`]). Per thread, so parallel tests do
/// not see each other; a test diffs it to assert a call spawns nothing.
#[cfg(all(test, feature = "lfs"))]
pub fn spawn_count() -> u64 {
    SPAWNS.with(std::cell::Cell::get)
}

/// The `git` executable every spawn uses, resolved once per process.
///
/// Order: the `GITPOULPI_GIT` environment variable; on Windows the real
/// `mingw64\bin\git.exe` when `git` on `PATH` is Git for Windows' `cmd\git.exe`
/// shim (the shim starts a second process, roughly doubling every spawn);
/// otherwise plain `git`, left to the OS `PATH` lookup.
pub fn git_program() -> &'static OsStr {
    static PROGRAM: OnceLock<OsString> = OnceLock::new();
    PROGRAM.get_or_init(resolve_git_program)
}

fn resolve_git_program() -> OsString {
    if let Some(p) = std::env::var_os("GITPOULPI_GIT").filter(|p| !p.is_empty()) {
        return p;
    }
    #[cfg(windows)]
    if let Some(real) = windows_unshimmed_git(std::env::var_os("PATH").as_deref()) {
        return real.into_os_string();
    }
    OsString::from("git")
}

/// Finds `git.exe` on `path`; when it sits in a `cmd` directory next to a
/// `mingw64\bin\git.exe`, returns that real binary instead.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_unshimmed_git(path: Option<&OsStr>) -> Option<PathBuf> {
    let path = path?;
    let shim = std::env::split_paths(path)
        .map(|d| d.join("git.exe"))
        .find(|c| c.is_file())?;
    let dir = shim.parent()?;
    if !dir.file_name()?.eq_ignore_ascii_case("cmd") {
        return None;
    }
    let real = dir.parent()?.join("mingw64").join("bin").join("git.exe");
    real.is_file().then_some(real)
}

/// `PATH` for children when the resolved git is a Git for Windows
/// `mingw64\bin\git.exe`: the shim put `mingw64\bin` and `usr\bin` on `PATH`
/// (hooks need `sh`, credential helpers and ssh live there), so the direct
/// binary must do it itself. `None` when nothing needs adding.
fn child_path() -> Option<&'static OsString> {
    static PATH_VAR: OnceLock<Option<OsString>> = OnceLock::new();
    PATH_VAR
        .get_or_init(|| {
            let prog = Path::new(git_program());
            let bin = prog.parent()?;
            if !bin.ends_with(Path::new("mingw64").join("bin")) {
                return None;
            }
            let root = bin.parent()?.parent()?;
            let mut paths = vec![bin.to_path_buf(), root.join("usr").join("bin")];
            paths.extend(std::env::split_paths(&std::env::var_os("PATH")?));
            std::env::join_paths(paths).ok()
        })
        .as_ref()
}

fn apply_git_env(cmd: &mut Command) {
    if let Some(p) = child_path() {
        cmd.env("PATH", p);
    }
}

/// How network commands get HTTPS credentials (`credentials.https_mode`).
/// Process-wide because the daemon owns the process and re-reads the
/// setting before each network operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CredentialMode {
    /// git's own handling: the configured helper, then its prompt.
    #[default]
    Helper,
    /// No helper; git may prompt on a terminal.
    Prompt,
    /// No helper and no prompt: anonymous access only.
    None,
}

static CREDENTIAL_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Sets the mode every later network command uses.
pub fn set_credential_mode(mode: CredentialMode) {
    CREDENTIAL_MODE.store(mode as u8, std::sync::atomic::Ordering::Relaxed);
}

pub fn credential_mode() -> CredentialMode {
    match CREDENTIAL_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => CredentialMode::Prompt,
        2 => CredentialMode::None,
        _ => CredentialMode::Helper,
    }
}

/// The global `-c` arguments and environment a mode adds.
fn credential_settings(mode: CredentialMode) -> (&'static [&'static str], Option<&'static str>) {
    match mode {
        CredentialMode::Helper => (&[], None),
        // An empty value resets the helper list.
        CredentialMode::Prompt => (&["-c", "credential.helper="], None),
        CredentialMode::None => (&["-c", "credential.helper="], Some("0")),
    }
}

/// The private (else public) key file `ssh.private_key_path` /
/// `ssh.public_key_path` name, process-wide like the credential mode: the
/// daemon re-reads the setting before each network operation.
static SSH_KEY: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Sets the key file every later network command offers to ssh (`None`: leave
/// ssh to the agent and its own configuration). See [`ssh_key_command`].
pub fn set_ssh_key(path: Option<String>) {
    if let Ok(mut slot) = SSH_KEY.write() {
        *slot = path.filter(|p| !p.trim().is_empty());
    }
}

/// The `GIT_SSH_COMMAND` a network command needs to use the configured key,
/// or `None` when it must be left alone. Precedence, highest first - the
/// configured key only fills a gap, it never overrides:
///
/// 1. `GIT_SSH_COMMAND` / `GIT_SSH` already in the environment,
/// 2. `core.sshCommand` in the effective git config (the repository's own
///    pin from "SSH key for this repository", or a global one),
/// 3. the configured key (`ssh -i "<key>" -o IdentitiesOnly=yes`),
/// 4. nothing: ssh's own configuration and the ssh-agent.
pub fn ssh_key_command(repo_root: &Path) -> Option<String> {
    let key = SSH_KEY.read().ok()?.clone()?;
    let user_env = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if user_env("GIT_SSH_COMMAND") || user_env("GIT_SSH") {
        return None;
    }
    // Only asked when a key is configured, so nobody else pays the spawn.
    let pinned = git(repo_root, &["config", "--get", "core.sshCommand"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty());
    if pinned {
        return None;
    }
    Some(gitpoulpi_core::repo_config::ssh_command_for_key(
        &expand_home(&key),
    ))
}

/// How each repository's network git processes authenticate, keyed by the
/// canonical repository root (ADR-0010). Process-wide like the credential mode
/// and key it overrides, because the network operations are free functions
/// that only receive a repository root; keyed by repository, because one
/// daemon serves many of them at once and a per-repository setting kept in
/// a single slot would race between two concurrent fetches.
static NETWORK_AUTH: std::sync::RwLock<Option<HashMap<PathBuf, NetworkAuth>>> =
    std::sync::RwLock::new(None);

/// The registry key of a repository root: canonical when it can be, so a
/// symlinked or relative spelling finds the same entry.
fn auth_key(repo_root: &Path) -> PathBuf {
    std::fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf())
}

/// Sets (`Some`) or removes (`None`) the entry of the repository at
/// `repo_root`. Memory only.
pub(crate) fn set_network_auth(repo_root: &Path, auth: Option<NetworkAuth>) {
    let key = auth_key(repo_root);
    if let Ok(mut slot) = NETWORK_AUTH.write() {
        let map = slot.get_or_insert_with(HashMap::new);
        match auth {
            Some(auth) => {
                map.insert(key, auth);
            }
            None => {
                map.remove(&key);
            }
        }
    }
}

fn network_auth_for(repo_root: &Path) -> Option<NetworkAuth> {
    let slot = NETWORK_AUTH.read().ok()?;
    let map = slot.as_ref().filter(|m| !m.is_empty())?;
    map.get(&auth_key(repo_root)).cloned()
}

/// Where [`apply_network_auth`] sets variables: a local command, or the
/// request of a remote one.
trait EnvTarget {
    fn set_env(&mut self, key: &str, value: &str);
    fn remove_env(&mut self, key: &str);
}

impl EnvTarget for Command {
    fn set_env(&mut self, key: &str, value: &str) {
        self.env(key, value);
    }
    fn remove_env(&mut self, key: &str) {
        self.env_remove(key);
    }
}

impl EnvTarget for RemoteCommand {
    fn set_env(&mut self, key: &str, value: &str) {
        RemoteCommand::env(self, OsStr::new(key), OsStr::new(value));
    }
    fn remove_env(&mut self, key: &str) {
        RemoteCommand::env_remove(self, OsStr::new(key));
    }
}

/// The one place a network command gets its credentials and ssh command, for
/// the async commands (`git_async`) and the synchronous one (`run_network`)
/// alike, so submodules and LFS cannot drift from fetch and push.
///
/// With an entry for the repository, [`NetworkAuth`] applies **instead of**
/// the process-wide credential mode and ssh key. Without one, the mode and
/// key apply as they always did.
///
/// The environment is set on `cmd` now. The `-c` arguments cannot be added to
/// a command that already holds its arguments (they must come before the
/// subcommand), so they are returned for the caller to put among the global
/// options, see [`full_args_with`].
///
/// **Git in WSL** (a remote command): the same values apply; the runner
/// rewrites the Windows paths in them (a helper program, a key file) to the
/// distribution's (`wsl::paths::PathMap::map_command`), so a helper that is
/// a Windows program runs through WSL's interop.
fn apply_network_auth(cmd: &mut impl EnvTarget, repo_root: &Path) -> Vec<String> {
    let mut args = Vec::new();
    let set = |args: &mut Vec<String>, kv: String| {
        args.push("-c".to_string());
        args.push(kv);
    };
    let Some(auth) = network_auth_for(repo_root) else {
        let (credential_args, prompt) = credential_settings(credential_mode());
        args.extend(credential_args.iter().map(|a| (*a).to_string()));
        if let Some(prompt) = prompt {
            cmd.set_env("GIT_TERMINAL_PROMPT", prompt);
        }
        if let Some(ssh) = ssh_key_command(repo_root) {
            cmd.set_env("GIT_SSH_COMMAND", &ssh);
        }
        return args;
    };
    if let Some(helpers) = &auth.credential_helpers {
        // The empty value resets the list built so far: every config file's
        // (the repository's and what it includes), URL-scoped entries too.
        set(&mut args, "credential.helper=".to_string());
        for helper in helpers {
            set(&mut args, format!("credential.helper={helper}"));
        }
        for (url, helper) in &auth.credential_url_helpers {
            set(&mut args, format!("credential.{url}.helper={helper}"));
        }
    }
    if let Some(user) = &auth.credential_username {
        set(&mut args, format!("credential.username={user}"));
    }
    if auth.no_prompt {
        set(&mut args, "core.askPass=".to_string());
        cmd.set_env("GIT_TERMINAL_PROMPT", "0");
        cmd.remove_env("GIT_ASKPASS");
        cmd.remove_env("SSH_ASKPASS");
    }
    if auth.reset_extra_header {
        set(&mut args, "http.extraHeader=".to_string());
    }
    if let Some(ssh) = &auth.ssh_command {
        // Ranks above `core.sshCommand`, and replaces one the user exported.
        cmd.set_env("GIT_SSH_COMMAND", ssh);
    }
    for (name, value) in &auth.env {
        cmd.set_env(name, value);
    }
    args
}

/// `~/x` as the user's home plus `x` (ssh would, but the shell git runs the
/// command in does not expand a quoted tilde).
pub fn expand_home(path: &str) -> String {
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
    match (
        rest,
        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")),
    ) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest).display().to_string(),
        _ => path.to_string(),
    }
}

/// The request of a command for the current runner: the arguments, the
/// working directory, the cleared variables and the forced English of a
/// working-tree command, exactly as a local command gets them.
fn remote_request(repo_root: &Path, full: Vec<String>, args: &[&str]) -> GitRequest {
    let mut request = GitRequest {
        args: full,
        cwd: repo_root.to_path_buf(),
        env_remove: CLEARED_ENV.iter().map(|k| (*k).to_string()).collect(),
        ..Default::default()
    };
    if updates_working_tree(args) {
        request.env.push(("LC_ALL".into(), "C".into()));
        request.env.push(("LANGUAGE".into(), "C".into()));
    }
    request
}

/// Builds a `git` command that is immune to the ambient git environment.
/// It runs through the current runner (`crate::runner`) when there is one.
pub(crate) fn git(repo_root: &Path, args: &[&str]) -> GitCommand {
    let runner = runner::current();
    count_spawn(args, runner.as_deref());
    if let Some(runner) = runner {
        if needs_fresh_index(args) {
            refresh_index(&runner, repo_root);
        }
        let request = remote_request(repo_root, full_args(args), args);
        return GitCommand::Remote(RemoteCommand::new(runner, request));
    }
    let mut cmd = Command::new(git_program());
    apply_git_env(&mut cmd);
    cmd.args(full_args(args).iter().map(OsStr::new));
    cmd.current_dir(repo_root);
    for key in CLEARED_ENV {
        cmd.env_remove(key);
    }
    if updates_working_tree(args) {
        cmd.env("LC_ALL", "C").env("LANGUAGE", "C");
    }
    GitCommand::Local(cmd)
}

/// An async git command: a tokio process on this machine, or a remote one
/// (run by `crate::exec::remote_output`).
pub(crate) enum AsyncGit {
    Local(tokio::process::Command),
    Remote(RemoteCommand),
}

impl AsyncGit {
    pub fn env(&mut self, key: &str, value: impl AsRef<OsStr>) -> &mut Self {
        match self {
            AsyncGit::Local(c) => {
                c.env(key, value);
            }
            AsyncGit::Remote(r) => r.set_env(key, &value.as_ref().to_string_lossy()),
        }
        self
    }
}

/// Commands that trust the index's file details without refreshing them
/// first (`reset --keep`/`--merge` and `read-tree -m -u` refuse an entry
/// whose details changed: "not uptodate"; `sparse-checkout` keeps such a
/// file as if it were modified). Under a runner the index may
/// hold the details another git recorded (Git for Windows and git in WSL
/// see different ones for the same file), so it is refreshed before them.
fn needs_fresh_index(args: &[&str]) -> bool {
    matches!(
        args.first().copied(),
        Some("reset" | "read-tree" | "sparse-checkout")
    )
}

/// `git update-index -q --refresh` through `runner`: records the file
/// details this git sees for the files whose contents did not change. Its
/// outcome is not needed (the command after it reports what is wrong).
fn refresh_index(runner: &std::sync::Arc<dyn GitRunner>, repo_root: &Path) {
    let args = ["update-index", "-q", "--refresh"];
    count_spawn(&args, Some(runner.as_ref()));
    let request = remote_request(repo_root, full_args(&args), &args);
    let _ = GitCommand::Remote(RemoteCommand::new(std::sync::Arc::clone(runner), request)).output();
}

/// `-c url.<git path>.insteadOf=<Windows path>` for each remote URL of the
/// repository that is a Windows path: git under a runner would read `C:\x`
/// as the ssh host `C`. Arguments are mapped by the runner, the
/// configuration is not.
fn windows_remote_urls(runner: &std::sync::Arc<dyn GitRunner>, repo_root: &Path) -> Vec<String> {
    let args = [
        "config",
        "--null",
        "--get-regexp",
        r"^remote\..*\.(push)?url$",
    ];
    count_spawn(&args, Some(runner.as_ref()));
    let request = remote_request(repo_root, full_args(&args), &args);
    let Ok(output) =
        GitCommand::Remote(RemoteCommand::new(std::sync::Arc::clone(runner), request)).output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut out: Vec<String> = Vec::new();
    for entry in text.split('\0') {
        let Some((_, url)) = entry.split_once('\n') else {
            continue;
        };
        if !crate::wsl::paths::is_windows_absolute(url) {
            continue;
        }
        let Ok(mapped) = runner.to_git_path(Path::new(url)) else {
            continue;
        };
        // Git LFS turns a local path into a `file:///C:/...` URL first.
        let file_url = format!("file:///{}", url.replace('\\', "/"));
        for pair in [
            format!("url.{mapped}.insteadOf={url}"),
            format!("url.file://{mapped}.insteadOf={file_url}"),
        ] {
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
    }
    out.into_iter()
        .flat_map(|pair| ["-c".to_string(), pair])
        .collect()
}

/// The network form of [`git`] for a runner: credentials as
/// [`apply_network_auth`] says, and remotes that are Windows paths
/// translated ([`windows_remote_urls`]).
fn remote_network(
    runner: std::sync::Arc<dyn runner::GitRunner>,
    repo_root: &Path,
    args: &[&str],
) -> RemoteCommand {
    let urls = windows_remote_urls(&runner, repo_root);
    let mut remote = RemoteCommand::new(runner, remote_request(repo_root, Vec::new(), args));
    let mut network_args = apply_network_auth(&mut remote, repo_root);
    network_args.extend(urls);
    remote.request.args = full_args_with(&network_args, args);
    remote
}

/// Async twin of [`git`], for the network operations that run on tokio.
pub(crate) fn git_async(repo_root: &Path, args: &[&str]) -> AsyncGit {
    let runner = runner::current();
    count_spawn(args, runner.as_deref());
    if let Some(runner) = runner {
        return AsyncGit::Remote(remote_network(runner, repo_root, args));
    }
    let mut cmd = tokio::process::Command::new(git_program());
    if let Some(p) = child_path() {
        cmd.env("PATH", p);
    }
    let network_args = apply_network_auth(cmd.as_std_mut(), repo_root);
    // A network command never waits on the terminal (see
    // `tree_kill::spawn_guarded`, which also drops the controlling one).
    cmd.stdin(Stdio::null());
    cmd.args(full_args_with(&network_args, args).iter().map(OsStr::new));
    cmd.current_dir(repo_root);
    for key in CLEARED_ENV {
        cmd.env_remove(key);
    }
    if updates_working_tree(args) {
        cmd.env("LC_ALL", "C").env("LANGUAGE", "C");
    }
    AsyncGit::Local(cmd)
}

/// Turns a failed git invocation's stderr into an error: the typed
/// [`gitpoulpi_core::Error::LfsUnavailable`] when git says an LFS filter or
/// hook could not run because `git-lfs` is missing, otherwise the plain
/// `Backend` error naming the command.
pub(crate) fn failed(args: &[&str], stderr: &str) -> gitpoulpi_core::Error {
    failed_with(args, None, stderr)
}

/// [`failed`] knowing the exit code. The error carries an
/// [`gitpoulpi_core::ErrorDetail`] (redacted command line, exit code and the
/// tail of stderr); its message is the same text as ever, with credentials
/// masked.
pub(crate) fn failed_with(
    args: &[&str],
    exit_code: Option<i32>,
    stderr: &str,
) -> gitpoulpi_core::Error {
    classify_lfs_failure(stderr).unwrap_or_else(|| {
        let message = gitpoulpi_core::redact(&format!("git {} failed: {}", args.join(" "), stderr));
        gitpoulpi_core::Error::git(
            message,
            gitpoulpi_core::ErrorDetail::from_git(args, exit_code, stderr),
        )
    })
}

/// Recognises the messages git prints when a repository is configured for
/// Git LFS (filters in config, or the hook in `.git/hooks`) but the
/// `git-lfs` program is not installed. Matched on fragments that git and
/// the shell have printed verbatim on every platform tried; each is
/// pinned against a recorded real message in the tests below.
pub fn classify_lfs_failure(stderr: &str) -> Option<gitpoulpi_core::Error> {
    const MISSING: &[&str] = &[
        // Linux / macOS: the filter or hook shell could not find it.
        "git-lfs: command not found",
        "git-lfs: not found",
        // `git lfs ...` when the subcommand is absent.
        "'lfs' is not a git command",
        // The pre-push / post-checkout hook shim git-lfs installs.
        "'git-lfs' was not found on your path",
        // Windows: CreateProcess failing on the filter command.
        "cannot run git-lfs",
    ];
    let lower = stderr.to_lowercase();
    MISSING
        .iter()
        .any(|needle| lower.contains(needle))
        .then_some(gitpoulpi_core::Error::LfsUnavailable {
            reason: gitpoulpi_core::domain::LfsUnavailableReason::Missing,
        })
}

pub(crate) fn spawn_failed(e: std::io::Error) -> gitpoulpi_core::Error {
    // A runner that cannot run anything says why (git in WSL missing...).
    if let Some(reason) = e
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<runner::RunnerUnavailable>())
    {
        return gitpoulpi_core::Error::WslUnavailable {
            reason: reason.0.clone(),
        };
    }
    gitpoulpi_core::Error::Backend(format!("failed to spawn git: {e}"))
}

fn utf8_stdout(stdout: Vec<u8>) -> Result<String> {
    String::from_utf8(stdout)
        .map_err(|e| gitpoulpi_core::Error::Backend(format!("git output was not utf-8: {e}")))
}

/// Records the folders a working-tree update could not remove (git warns
/// `unable to rmdir '<folder>'` and carries on, leaving the folder empty) so
/// the daemon can report them with the operation's result.
fn note_warnings(repo_root: &Path, output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("unable to rmdir") {
        for warning in gitpoulpi_core::warnings::parse_rmdir_warnings(&stderr) {
            gitpoulpi_core::warnings::record(repo_root, warning);
        }
    }
}

/// Whether `git <subcommand>` updates the working tree, so can meet a folder
/// it cannot remove. Its messages are forced to English: the warning is
/// recognised by its words.
fn updates_working_tree(args: &[&str]) -> bool {
    matches!(
        args.first().copied(),
        Some(
            "checkout"
                | "switch"
                | "reset"
                | "merge"
                | "pull"
                | "stash"
                | "cherry-pick"
                | "revert"
                | "rebase"
                | "restore"
                | "read-tree"
                | "am"
        )
    )
}

/// `output` itself when git succeeded, else the [`failed`] error.
fn checked(repo_root: &Path, args: &[&str], output: Output) -> Result<Output> {
    note_warnings(repo_root, &output);
    if output.status.success() {
        Ok(output)
    } else {
        Err(failed_with(
            args,
            output.status.code(),
            &String::from_utf8_lossy(&output.stderr),
        ))
    }
}

/// The [`StatusOutput`] of a run whose failure is an expected outcome;
/// only a missing `git-lfs` is still an `Err`.
fn status_of(repo_root: &Path, output: &Output) -> Result<StatusOutput> {
    note_warnings(repo_root, output);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        if let Some(e) = classify_lfs_failure(&stderr) {
            return Err(e);
        }
    }
    Ok(StatusOutput {
        success: output.status.success(),
        stderr,
        exit_code: output.status.code(),
    })
}

/// Runs an abort (`merge --abort`, `rebase --abort`, ...), whose reset step
/// fails with "Entry 'x' not uptodate. Cannot merge." when the index's cached
/// stat data of a file is stale (an antivirus, an indexer or a line-ending
/// filter touched it; common on Windows). That is not a real change: refresh
/// the index (`update-index -q --refresh` compares contents) and run the abort
/// once more. Git's messages are forced to English for the match. The result
/// is the last run; it still names the files when they really differ.
pub(crate) fn run_abort(repo_root: &Path, args: &[&str]) -> Result<StatusOutput> {
    let english = [("LC_ALL", "C"), ("LANGUAGE", "C")];
    let first = run_status_with_env(repo_root, args, &english)?;
    if first.success || not_uptodate_paths(&first.stderr).is_empty() {
        return Ok(first);
    }
    // A refresh that fails (it exits 1 when files need an update) still
    // refreshed what it could: the retry decides.
    let _ = run_status_with_env(repo_root, &["update-index", "-q", "--refresh"], &english);
    run_status_with_env(repo_root, args, &english)
}

/// The files of git's "Entry 'x' not uptodate. Cannot merge." lines.
pub(crate) fn not_uptodate_paths(stderr: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in stderr.lines() {
        let Some(at) = line.find("Entry '") else {
            continue;
        };
        let rest = &line[at + "Entry '".len()..];
        if let Some(end) = rest.find("' not uptodate") {
            let path = rest[..end].to_string();
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// The error for an abort that failed: the files with local changes it would
/// overwrite as a typed refusal, else git's failure as usual.
pub(crate) fn abort_failed(args: &[&str], out: &StatusOutput) -> gitpoulpi_core::Error {
    let paths = not_uptodate_paths(&out.stderr);
    if paths.is_empty() {
        failed_with(args, out.exit_code, &out.stderr)
    } else {
        gitpoulpi_core::Error::ConflictRefused(
            gitpoulpi_core::domain::ConflictRefusal::LocalChanges { paths },
        )
    }
}

fn with_env(mut cmd: GitCommand, env: &[(&str, &str)]) -> GitCommand {
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd
}

fn join_writer(writer: std::thread::JoinHandle<std::io::Result<()>>) -> Result<()> {
    writer
        .join()
        .map_err(|_| gitpoulpi_core::Error::Backend("git stdin writer panicked".into()))?
        .map_err(|e| gitpoulpi_core::Error::Backend(format!("failed to write git stdin: {e}")))
}

/// Spawns `cmd` with `input` on its stdin and waits for it.
///
/// stdin is written from a thread of its own: `git cat-file --batch`
/// answers while it is still reading, and once both pipes are full a
/// writer that waits for its whole input to be taken before reading
/// anything would wait forever. The writer's result is returned for the
/// caller to check once the exit status has been.
fn run_piped_stdin(
    mut cmd: GitCommand,
    input: Vec<u8>,
) -> Result<(Output, std::thread::JoinHandle<std::io::Result<()>>)> {
    let mut child = cmd
        .stdin(Pipe::Piped)
        .stdout(Pipe::Piped)
        .stderr(Pipe::Piped)
        .spawn()
        .map_err(spawn_failed)?;
    let mut pipe = child.stdin.take().expect("stdin was piped");
    let writer = std::thread::spawn(move || pipe.write_all(&input));
    let output = child
        .wait_with_output()
        .map_err(|e| gitpoulpi_core::Error::Backend(format!("failed to wait for git: {e}")))?;
    Ok((output, writer))
}

/// Runs `git <args>` in `repo_root` and returns stdout as UTF-8. Every
/// SystemGitBackend method goes through this so error formatting and
/// working-directory handling stay consistent.
pub fn run(repo_root: &Path, args: &[&str]) -> Result<String> {
    let output = git(repo_root, args).output().map_err(spawn_failed)?;
    utf8_stdout(checked(repo_root, args, output)?.stdout)
}

/// [`run`] with git's messages forced to English, for the one caller that
/// recognises a message of git's (`stash push`'s "No local changes to save").
pub fn run_in_english(repo_root: &Path, args: &[&str]) -> Result<String> {
    let output = git(repo_root, args)
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C")
        .output()
        .map_err(spawn_failed)?;
    utf8_stdout(checked(repo_root, args, output)?.stdout)
}

/// [`run`] for commands that may reach a remote (`submodule update` clones
/// and fetches): `credentials.https_mode` applies, as it does to the async
/// network commands.
#[cfg(feature = "submodule")]
pub fn run_network(repo_root: &Path, args: &[&str]) -> Result<String> {
    let runner = runner::current();
    count_spawn(args, runner.as_deref());
    if let Some(runner) = runner {
        let mut remote = remote_network(runner, repo_root, args);
        remote.request.stdin = false;
        let output = GitCommand::Remote(remote).output().map_err(spawn_failed)?;
        return utf8_stdout(checked(repo_root, args, output)?.stdout);
    }
    let mut cmd = Command::new(git_program());
    apply_git_env(&mut cmd);
    let network_args = apply_network_auth(&mut cmd, repo_root);
    cmd.args(full_args_with(&network_args, args).iter().map(OsStr::new));
    cmd.current_dir(repo_root);
    for key in CLEARED_ENV {
        cmd.env_remove(key);
    }
    cmd.stdin(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid` is async-signal-safe. No controlling terminal, so
        // ssh cannot stop on a prompt in a background process group.
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    let output = cmd.output().map_err(spawn_failed)?;
    utf8_stdout(checked(repo_root, args, output)?.stdout)
}

/// Like [`run`], but hands back stdout as raw bytes.
///
/// `run` validates UTF-8, which is right for every machine-readable
/// *format* git produces but wrong for file content: `git cat-file blob`
/// on a PNG is not an error, it is a PNG. Callers decide what those bytes
/// are (see `gitpoulpi_core::domain::BlobContent::from_bytes`).
///
/// Still goes through [`git`], so the config pinning and the cleared
/// `GIT_DIR` family apply here exactly as everywhere else.
pub fn run_bytes(repo_root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = git(repo_root, args).output().map_err(spawn_failed)?;
    Ok(checked(repo_root, args, output)?.stdout)
}

/// [`run_bytes`] for a query whose "nothing found" is exit status 1 (`git
/// grep`): that gives an empty answer, any other failure is an error.
pub fn run_lenient_bytes(repo_root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = git(repo_root, args).output().map_err(spawn_failed)?;
    if output.status.code() == Some(1) {
        return Ok(output.stdout);
    }
    Ok(checked(repo_root, args, output)?.stdout)
}

/// Runs `git <args>` in `repo_root`, writing `stdin` to the child process --
/// used for `git apply --cached [--reverse] -` when staging/unstaging a
/// single hunk or a subset of lines.
pub fn run_with_stdin(repo_root: &Path, args: &[&str], stdin: &str) -> Result<String> {
    run_with_env_and_stdin(repo_root, args, &[], stdin)
}

/// [`run_with_stdin`] for input that is not text (a raw tag object).
pub fn run_with_stdin_bytes(repo_root: &Path, args: &[&str], stdin: &[u8]) -> Result<String> {
    let (output, writer) = run_piped_stdin(git(repo_root, args), stdin.to_vec())?;
    let output = checked(repo_root, args, output)?;
    join_writer(writer)?;
    utf8_stdout(output.stdout)
}

/// [`run_with_stdin`] with extra environment variables - for
/// `git commit-tree`, whose author identity and date can only be given
/// through `GIT_AUTHOR_*`.
///
/// stdin is written from its own thread, see [`run_piped_stdin`].
pub fn run_with_env_and_stdin(
    repo_root: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    stdin: &str,
) -> Result<String> {
    let cmd = with_env(git(repo_root, args), env);
    let (output, writer) = run_piped_stdin(cmd, stdin.as_bytes().to_vec())?;
    let output = checked(repo_root, args, output)?;
    join_writer(writer)?;
    utf8_stdout(output.stdout)
}

/// Result of a git invocation that may legitimately fail (e.g. a merge
/// stopping on conflicts) - callers inspect `success`/`stderr` themselves
/// instead of getting an `Err`.
pub struct StatusOutput {
    pub success: bool,
    pub stderr: String,
    pub exit_code: Option<i32>,
}

/// Like `run`, but never turns a non-zero exit into `Err` - used for
/// commands (merge, rebase, cherry-pick, revert) whose failure is an
/// expected outcome (conflicts) that callers turn into a typed `*Outcome`.
pub fn run_status(repo_root: &Path, args: &[&str]) -> Result<StatusOutput> {
    status_of(
        repo_root,
        &git(repo_root, args).output().map_err(spawn_failed)?,
    )
}

/// [`run_status`] with extra environment variables - interactive rebase
/// needs `GIT_SEQUENCE_EDITOR`/`GITPOULPI_TODO`/`GIT_EDITOR` set for the
/// duration of a single `git rebase` invocation.
pub fn run_status_with_env(
    repo_root: &Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> Result<StatusOutput> {
    let output = with_env(git(repo_root, args), env)
        .output()
        .map_err(spawn_failed)?;
    status_of(repo_root, &output)
}

/// Runs `git <args>` to its end and captures it, like `.output()`, but
/// under a process-tree guard: dropping the future (a canceled job) kills git
/// and every helper it started, and removes the lock files a hard kill leaves
/// (`cancel_cleanup`). Disarmed once git has ended.
async fn output_guarded(repo_root: &Path, args: &[&str]) -> Result<Output> {
    let cleanup = crate::cancel_cleanup::for_command(repo_root, args);
    let mut cmd = match git_async(repo_root, args) {
        AsyncGit::Local(cmd) => cmd,
        AsyncGit::Remote(remote) => {
            let output = crate::exec::remote_output(remote, None)
                .await
                .map_err(spawn_failed)?;
            if let Some(mut cleanup) = cleanup {
                cleanup.disarm();
            }
            return Ok(output);
        }
    };
    crate::tree_kill::captured(&mut cmd);
    let (child, mut guard) = crate::tree_kill::spawn_guarded(&mut cmd).map_err(spawn_failed)?;
    let output = child.wait_with_output().await.map_err(spawn_failed)?;
    guard.disarm();
    if let Some(mut cleanup) = cleanup {
        cleanup.disarm();
    }
    Ok(output)
}

/// Async variant of `run`, for network operations (fetch/pull/push/clone)
/// that must not block the daemon's executor while they hit the network.
pub async fn run_async(repo_root: &Path, args: &[&str]) -> Result<String> {
    let output = output_guarded(repo_root, args).await?;
    utf8_stdout(checked(repo_root, args, output)?.stdout)
}

/// Everything an invocation that may legitimately fail produced: exit
/// status, stdout *and* stderr.
pub struct FullOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
}

/// Async, never turns a non-zero exit into `Err`, and keeps stdout --
/// for `git push --porcelain`, whose rejection report is on stdout and
/// arrives *with* a failing exit status.
pub async fn run_full_async(repo_root: &Path, args: &[&str]) -> Result<FullOutput> {
    let output = output_guarded(repo_root, args).await?;
    let status = status_of(repo_root, &output)?;
    Ok(FullOutput {
        success: status.success,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: status.stderr,
        exit_code: status.exit_code,
    })
}

/// [`run_full_async`] with git's messages forced to English, for callers that
/// recognise a refusal by its words (`push --atomic` on a server that lacks
/// it). Same credential and cancel behaviour.
pub(crate) async fn run_full_async_english(repo_root: &Path, args: &[&str]) -> Result<FullOutput> {
    run_full_async_with(repo_root, args, false).await
}

/// The ssh command a network command of `repo_root` would run, with `-v`
/// appended, so ssh reports which key the server accepted. `cmd` is the
/// command built by [`git_async`]: what [`apply_network_auth`] chose for it
/// (an entry's command, or the global key's) is read back from its
/// environment; otherwise git's own order applies: an exported
/// `GIT_SSH_COMMAND`, `core.sshCommand`, an exported `GIT_SSH`, plain `ssh`.
/// Only a connection test asks for this; no ordinary operation is verbose.
fn verbose_ssh_command(cmd: &AsyncGit, repo_root: &Path) -> String {
    let (chosen, remote) = match cmd {
        AsyncGit::Local(cmd) => (
            cmd.as_std()
                .get_envs()
                .find(|(k, _)| *k == "GIT_SSH_COMMAND")
                .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned())),
            false,
        ),
        AsyncGit::Remote(r) => (r.get_env("GIT_SSH_COMMAND").map(str::to_string), true),
    };
    // This process's environment is not the one git in WSL runs with.
    let exported = |name: &str| {
        (!remote)
            .then(|| std::env::var(name).ok())
            .flatten()
            .filter(|v| !v.is_empty())
    };
    let base = chosen
        .or_else(|| exported("GIT_SSH_COMMAND"))
        .or_else(|| {
            git(repo_root, &["config", "--get", "core.sshCommand"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|v| !v.is_empty())
        })
        .or_else(|| exported("GIT_SSH").map(|v| gitpoulpi_core::repo_config::sh_quote_path(&v)))
        .unwrap_or_else(|| "ssh".to_string());
    format!("{base} -v")
}

/// [`run_full_async_english`], optionally with ssh run verbose (see
/// [`verbose_ssh_command`]).
pub(crate) async fn run_full_async_with(
    repo_root: &Path,
    args: &[&str],
    ssh_verbose: bool,
) -> Result<FullOutput> {
    let mut cmd = git_async(repo_root, args);
    cmd.env("LC_ALL", "C").env("LANGUAGE", "C");
    if ssh_verbose {
        let ssh = verbose_ssh_command(&cmd, repo_root);
        cmd.env("GIT_SSH_COMMAND", ssh);
    }
    let output = match cmd {
        AsyncGit::Remote(remote) => crate::exec::remote_output(remote, None)
            .await
            .map_err(spawn_failed)?,
        AsyncGit::Local(mut cmd) => {
            crate::tree_kill::captured(&mut cmd);
            let (child, mut guard) =
                crate::tree_kill::spawn_guarded(&mut cmd).map_err(spawn_failed)?;
            let output = child.wait_with_output().await.map_err(spawn_failed)?;
            guard.disarm();
            output
        }
    };
    let status = status_of(repo_root, &output)?;
    Ok(FullOutput {
        success: status.success,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: status.stderr,
        exit_code: status.exit_code,
    })
}

/// Runs `git <args>` in `repo_root`, handing every *chunk* of stderr to
/// `on_stderr` as it arrives. Only `clone` uses this, for its progress
/// output.
///
/// - **Chunks, not lines.** git separates progress updates with `\r`, so a
///   line-oriented reader sees nothing until the phase ends.
/// - **stdout is piped and drained**: a child whose stdout pipe fills
///   blocks forever, and `git clone` on a large repository fills one.
pub async fn run_streaming_stderr<F>(
    repo_root: &Path,
    args: &[&str],
    mut on_stderr: F,
) -> Result<()>
where
    F: FnMut(&str) + Send,
{
    use tokio::io::AsyncReadExt;

    let mut cmd = match git_async(repo_root, args) {
        AsyncGit::Local(cmd) => cmd,
        AsyncGit::Remote(remote) => {
            let output = crate::exec::remote_output(remote, Some(&mut on_stderr))
                .await
                .map_err(spawn_failed)?;
            if !output.status.success() {
                let text = String::from_utf8_lossy(&output.stderr);
                let tail = text.len().saturating_sub(4096);
                let tail = text
                    .char_indices()
                    .find(|(i, _)| *i >= tail)
                    .map_or("", |(i, _)| &text[i..]);
                return Err(failed_with(args, output.status.code(), tail.trim()));
            }
            return Ok(());
        }
    };
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    // Dropping this future (a canceled clone) kills git and its helpers.
    let (mut child, mut tree) = crate::tree_kill::spawn_guarded(&mut cmd).map_err(spawn_failed)?;

    let mut stdout = child.stdout.take().expect("stdout was piped");
    let drain_stdout = tokio::spawn(async move {
        let mut sink = Vec::new();
        let _ = stdout.read_to_end(&mut sink).await;
    });

    let mut stderr = child.stderr.take().expect("stderr was piped");
    let mut buf = [0u8; 4096];
    let mut tail = String::new();
    loop {
        match stderr.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let chunk = String::from_utf8_lossy(&buf[..n]);
                tail.push_str(&chunk);
                // Keep only the last few KiB: the whole point is the
                // *latest* state, and a clone of a big repository emits
                // megabytes of progress.
                if tail.len() > 8192 {
                    let cut = tail.len() - 4096;
                    tail = tail[tail
                        .char_indices()
                        .find(|(i, _)| *i >= cut)
                        .map_or(0, |(i, _)| i)..]
                        .to_string();
                }
                on_stderr(&chunk);
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| gitpoulpi_core::Error::Backend(format!("failed to wait for git: {e}")))?;
    let _ = drain_stdout.await;
    tree.disarm();

    if !status.success() {
        return Err(failed_with(args, status.code(), tail.trim()));
    }
    Ok(())
}

/// Async variant of `run_status`, for network operations whose failure
/// (e.g. a `pull` stopping on conflicts) is an expected outcome.
pub async fn run_status_async(repo_root: &Path, args: &[&str]) -> Result<StatusOutput> {
    let output = output_guarded(repo_root, args).await?;
    status_of(repo_root, &output)
}

/// Runs `git <args>` and reports `(success, stdout)`, never turning a
/// non-zero exit into `Err`. For queries whose "no" is an exit status --
/// `git config --get` exits 1 for an unset key.
pub fn run_lenient(repo_root: &Path, args: &[&str]) -> Result<(bool, String)> {
    let output = git(repo_root, args).output().map_err(spawn_failed)?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    ))
}

/// [`run_bytes`] with bytes written to the child's stdin, for
/// `git cat-file --batch`, whose answers are file content and so cannot
/// go through the UTF-8-checked [`run_with_stdin`].
///
/// stdin is written from its own thread, see [`run_piped_stdin`].
pub fn run_bytes_with_stdin(repo_root: &Path, args: &[&str], stdin: &[u8]) -> Result<Vec<u8>> {
    let (output, writer) = run_piped_stdin(git(repo_root, args), stdin.to_vec())?;
    let output = checked(repo_root, args, output)?;
    join_writer(writer)?;
    Ok(output.stdout)
}

/// Like `run`, but for commands invoked with `-z` (NUL-delimited output).
pub fn run_z_fields(repo_root: &Path, args: &[&str]) -> Result<Vec<String>> {
    let raw = run(repo_root, args)?;
    Ok(raw
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

/// The installed git's `(major, minor)`, asked once per process
/// (`git --version`: `git version 2.45.2.windows.1`).
pub(crate) fn git_version() -> Option<(u32, u32)> {
    if let Some(runner) = runner::current() {
        return runner.git_version();
    }
    static VERSION: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *VERSION.get_or_init(|| {
        run(Path::new("."), &["--version"])
            .ok()
            .and_then(|v| parse_git_version(&v))
    })
}

/// `(major, minor)` out of `git version 2.45.2.windows.1`.
pub(crate) fn parse_git_version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().strip_prefix("git version ")?.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Whether the installed git is at least `(major, minor)`.
pub(crate) fn git_at_least(major: u32, minor: u32) -> bool {
    git_version().is_some_and(|v| v >= (major, minor))
}

/// What `git cat-file --batch` said about one object: its size, and its
/// bytes unless it was over the cap.
pub(crate) struct BatchObject {
    pub size: u64,
    pub bytes: Option<Vec<u8>>,
}

/// Reads the objects `oids` through **one** `git cat-file --batch`,
/// keeping at most `cap` bytes per object: a larger one is reported with
/// its size and its bytes are drained, never held, so a conflict on a
/// gigabyte file costs no memory. Asked one object at a time so the child
/// is never left mid-stream. A missing object is an error.
pub(crate) fn cat_file_batch_capped(
    repo_root: &Path,
    oids: &[String],
    cap: u64,
) -> Result<Vec<BatchObject>> {
    use std::io::{BufRead, BufReader, Read};

    let mut out = Vec::with_capacity(oids.len());
    if oids.is_empty() {
        return Ok(out);
    }
    let mut child = git(repo_root, &["cat-file", "--batch"])
        .stdin(Pipe::Piped)
        .stdout(Pipe::Piped)
        .stderr(Pipe::Null)
        .spawn()
        .map_err(spawn_failed)?;
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout was piped"));
    let io_err =
        |e: std::io::Error| gitpoulpi_core::Error::Backend(format!("git cat-file --batch: {e}"));
    for oid in oids {
        writeln!(stdin, "{oid}").map_err(io_err)?;
        stdin.flush().map_err(io_err)?;
        let mut header = String::new();
        stdout.read_line(&mut header).map_err(io_err)?;
        let mut words = header.split_whitespace();
        let size: u64 = match (words.next(), words.next(), words.next()) {
            (Some(_), Some("blob"), Some(size)) => size.parse().map_err(|_| {
                gitpoulpi_core::Error::Backend(format!("git cat-file gave `{}`", header.trim()))
            })?,
            _ => {
                return Err(gitpoulpi_core::Error::Backend(format!(
                    "git cat-file --batch: no blob for {oid} (`{}`)",
                    header.trim()
                )))
            }
        };
        let bytes = if size <= cap {
            let mut buf = vec![0u8; size as usize];
            stdout.read_exact(&mut buf).map_err(io_err)?;
            Some(buf)
        } else {
            std::io::copy(&mut (&mut stdout).take(size), &mut std::io::sink()).map_err(io_err)?;
            None
        };
        // The newline git prints after every object.
        let mut newline = [0u8; 1];
        stdout.read_exact(&mut newline).map_err(io_err)?;
        out.push(BatchObject { size, bytes });
    }
    drop(stdin);
    let _ = child.wait();
    Ok(out)
}

/// Reads the blobs named by `specs` (`:path` for the index) through one
/// `git cat-file --batch`, the lenient sibling of [`cat_file_batch_capped`]:
/// a spec that is missing, is not a blob (a submodule) or is over `cap`
/// answers `None`, and the rest still answer. A failure of the process
/// itself answers `None` for every spec.
pub(crate) fn cat_file_batch_lenient(
    repo_root: &Path,
    specs: &[String],
    cap: u64,
) -> Vec<Option<Vec<u8>>> {
    use std::io::{BufRead, BufReader, Read};

    let mut out: Vec<Option<Vec<u8>>> = Vec::with_capacity(specs.len());
    if specs.is_empty() {
        return out;
    }
    let Ok(mut child) = git(repo_root, &["cat-file", "--batch"])
        .stdin(Pipe::Piped)
        .stdout(Pipe::Piped)
        .stderr(Pipe::Null)
        .spawn()
    else {
        return vec![None; specs.len()];
    };
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout was piped"));
    let mut ask = |spec: &str| -> std::io::Result<Option<Vec<u8>>> {
        writeln!(stdin, "{spec}")?;
        stdin.flush()?;
        let mut header = String::new();
        stdout.read_line(&mut header)?;
        let mut words = header.split_whitespace();
        let (_, kind, size) = (words.next(), words.next(), words.next());
        let (Some(kind), Some(size)) = (kind, size.and_then(|s| s.parse::<u64>().ok())) else {
            // `<spec> missing` (or ambiguous): one line, no body.
            return Ok(None);
        };
        let bytes = if kind == "blob" && size <= cap {
            let mut buf = vec![0u8; size as usize];
            stdout.read_exact(&mut buf)?;
            Some(buf)
        } else {
            std::io::copy(&mut (&mut stdout).take(size), &mut std::io::sink())?;
            None
        };
        let mut newline = [0u8; 1];
        stdout.read_exact(&mut newline)?;
        Ok(bytes)
    };
    for spec in specs {
        match ask(spec) {
            Ok(bytes) => out.push(bytes),
            Err(_) => break,
        }
    }
    drop(stdin);
    let _ = child.wait();
    out.resize(specs.len(), None);
    out
}

/// `git merge-file`, whose exit status is the number of conflicts (0 to
/// 127) and only a larger one is a failure. Returns stdout.
pub(crate) fn run_merge_file(repo_root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = git(repo_root, args).output().map_err(spawn_failed)?;
    match output.status.code() {
        Some(code) if (0..=127).contains(&code) => Ok(output.stdout),
        _ => Err(failed(args, &String::from_utf8_lossy(&output.stderr))),
    }
}

/// How long a failed read waits before its one retry.
const READ_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(100);

/// Runs a read, and once more after a short pause if it failed (the process
/// killed by a signal, or a non-zero exit while the repository was changing
/// under it). A second failure is the answer: the caller gets the error with
/// its detail (exit code, `None` for a signal, and stderr), never a retry
/// loop. Reads only: a mutation that failed must never run twice.
pub(crate) fn read_with_retry<T>(op: impl FnMut() -> Result<T>) -> Result<T> {
    retry_once(op, || std::thread::sleep(READ_RETRY_PAUSE))
}

/// The policy of [`read_with_retry`], with the pause injectable.
fn retry_once<T>(mut op: impl FnMut() -> Result<T>, pause: impl FnOnce()) -> Result<T> {
    match op() {
        Ok(value) => Ok(value),
        Err(_) => {
            pause();
            op()
        }
    }
}

#[cfg(test)]
mod retry_tests {
    use super::*;

    fn died_by_signal() -> gitpoulpi_core::Error {
        failed_with(&["for-each-ref"], None, "")
    }

    #[test]
    fn a_read_that_succeeds_runs_once() {
        let mut calls = 0;
        let mut paused = false;
        let out = retry_once(
            || {
                calls += 1;
                Ok("ok")
            },
            || paused = true,
        );
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(calls, 1);
        assert!(!paused, "no pause without a failure");
    }

    #[test]
    fn a_read_killed_once_is_retried_and_succeeds() {
        let mut calls = 0;
        let out = retry_once(
            || {
                calls += 1;
                if calls == 1 {
                    Err(died_by_signal())
                } else {
                    Ok("ok")
                }
            },
            || {},
        );
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(calls, 2);
    }

    #[test]
    fn a_read_that_fails_twice_returns_the_second_error_with_its_detail() {
        let mut calls = 0;
        let out: Result<()> = retry_once(
            || {
                calls += 1;
                Err(if calls == 1 {
                    failed_with(&["for-each-ref"], Some(128), "first")
                } else {
                    failed_with(&["for-each-ref"], None, "free(): double free detected")
                })
            },
            || {},
        );
        let err = out.unwrap_err();
        assert_eq!(calls, 2);
        let detail = err.detail().expect("detail");
        assert_eq!(detail.exit_code, None);
        assert!(detail.stderr.contains("double free"), "{}", detail.stderr);
    }
}

#[cfg(test)]
mod failure_detail_tests {
    use super::*;

    /// Even if an address got past the argument checks, the transport
    /// allowlist stops a remote helper: `ext::` would run a command.
    #[test]
    fn the_transport_allowlist_blocks_remote_helpers() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("ran");
        let url = format!("ext::sh -c touch% {}", marker.display());
        assert!(run(dir.path(), &["ls-remote", &url]).is_err());
        assert!(!marker.exists(), "the helper command must not run");
        assert!(full_args(&["fetch"])
            .windows(2)
            .any(|w| w == ["-c", "protocol.allow=never"]));
    }

    /// The message and the detail of a failed command never hold a password
    /// that the tool (or the caller's arguments) echoed.
    #[test]
    fn a_failed_command_hides_credentials_everywhere() {
        let err = failed_with(
            &["push", "https://me:topsecret@host/r.git"],
            Some(128),
            "fatal: Authentication failed for 'https://me:topsecret@host/r.git/'\n",
        );
        let all = format!("{err} {err:?}");
        assert!(!all.contains("topsecret"), "{all}");
        let detail = err.detail().expect("detail");
        assert_eq!(detail.exit_code, Some(128));
        assert_eq!(detail.operation, "push");
        assert!(detail.command.as_deref().unwrap().starts_with("git push"));
        assert!(detail.stderr.contains("Authentication failed"));
    }
}

#[cfg(test)]
mod lfs_classifier_tests {
    use super::*;
    use gitpoulpi_core::domain::LfsUnavailableReason;
    use gitpoulpi_core::Error;

    fn is_missing(stderr: &str) -> bool {
        matches!(
            classify_lfs_failure(stderr),
            Some(Error::LfsUnavailable {
                reason: LfsUnavailableReason::Missing
            })
        )
    }

    /// The three messages recorded from real git on machines without
    /// `git-lfs` (a repository whose config or hooks still call it).
    #[test]
    fn the_recorded_missing_program_messages_are_recognized() {
        assert!(is_missing(
            "git-lfs filter-process: git-lfs: command not found\nfatal: a.bin: smudge filter lfs failed"
        ));
        assert!(is_missing(
            "git: 'lfs' is not a git command. See 'git --help'."
        ));
        assert!(is_missing(
            "\nThis repository is configured for Git LFS but 'git-lfs' was not found on your path. \
             If you no longer wish to use Git LFS, remove this hook by deleting the 'pre-push' file in the hooks directory."
        ));
    }

    #[test]
    fn ordinary_failures_are_not_mistaken_for_a_missing_program() {
        assert!(!is_missing("fatal: not a git repository"));
        assert!(!is_missing(
            "error: pathspec 'lfs' did not match any file(s) known to git"
        ));
        assert!(!is_missing("remote: Git LFS: (0 of 1 files) 404 not found"));
    }

    #[test]
    fn a_failed_command_carries_the_typed_error_or_the_plain_one() {
        assert!(matches!(
            failed(&["checkout", "x"], "git-lfs: command not found"),
            Error::LfsUnavailable { .. }
        ));
        assert!(
            matches!(failed(&["checkout", "x"], "boom"), Error::Git { message, .. } if message.contains("checkout x failed: boom"))
        );
    }
}

#[cfg(test)]
mod resolve_tests {
    use super::*;

    #[test]
    fn cmd_shim_resolves_to_the_mingw_binary_next_to_it() {
        let root = tempfile::tempdir().unwrap();
        let cmd = root.path().join("cmd");
        let bin = root.path().join("mingw64").join("bin");
        std::fs::create_dir_all(&cmd).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(cmd.join("git.exe"), "").unwrap();
        let path = std::env::join_paths([cmd.clone()]).unwrap();
        // No real binary yet: keep the shim (None means "use plain git").
        assert_eq!(windows_unshimmed_git(Some(&path)), None);
        std::fs::write(bin.join("git.exe"), "").unwrap();
        assert_eq!(
            windows_unshimmed_git(Some(&path)),
            Some(bin.join("git.exe"))
        );
        // A git that is not in a `cmd` directory is left alone.
        let path = std::env::join_paths([bin]).unwrap();
        assert_eq!(windows_unshimmed_git(Some(&path)), None);
    }
}

#[cfg(test)]
mod stdin_writer_tests {
    use super::*;

    #[test]
    fn a_stdin_the_child_never_reads_is_reported_not_swallowed() {
        let dir = tempfile::tempdir().unwrap();
        // `git --version` exits 0 without reading stdin; more than a pipe
        // buffer of input makes the writer thread fail with a broken pipe.
        let input = vec![b'x'; 4 << 20];
        assert!(run_bytes_with_stdin(dir.path(), &["--version"], &input).is_err());
        assert!(run_with_stdin(dir.path(), &["--version"], &"x".repeat(4 << 20)).is_err());
    }
}

#[cfg(test)]
mod network_auth_tests {
    use super::*;

    fn envs(cmd: &Command) -> Vec<(String, Option<String>)> {
        cmd.get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect()
    }

    /// An entry puts its settings among the global options, before the
    /// subcommand, and the global credential mode does not apply next to it.
    #[test]
    fn an_entry_replaces_the_global_mode_and_sits_before_the_subcommand() {
        let dir = tempfile::tempdir().unwrap();
        set_network_auth(
            dir.path(),
            Some(NetworkAuth {
                credential_helpers: Some(vec!["!h".into()]),
                credential_url_helpers: vec![("https://h".into(), "!u".into())],
                credential_username: Some("u".into()),
                no_prompt: true,
                reset_extra_header: true,
                ssh_command: Some("ssh -i k".into()),
                env: vec![("GRANT".into(), "g1".into())],
            }),
        );
        let mut cmd = Command::new("git");
        let extra = apply_network_auth(&mut cmd, dir.path());
        let all = full_args_with(&extra, &["fetch", "origin"]);
        let flat = all.join(" ");
        assert!(
            flat.contains(
                "-c credential.helper= -c credential.helper=!h \
                 -c credential.https://h.helper=!u -c credential.username=u \
                 -c core.askPass= -c http.extraHeader= fetch origin"
            ),
            "{flat}"
        );
        // The transport allowlist is still in front of everything.
        assert!(
            flat.starts_with("--no-pager -c protocol.allow=never"),
            "{flat}"
        );
        let env = envs(&cmd);
        let get = |name: &str| env.iter().find(|(k, _)| k == name).cloned();
        assert_eq!(
            get("GIT_SSH_COMMAND"),
            Some(("GIT_SSH_COMMAND".into(), Some("ssh -i k".into())))
        );
        assert_eq!(get("GRANT").and_then(|e| e.1), Some("g1".into()));
        assert_eq!(
            get("GIT_TERMINAL_PROMPT").and_then(|e| e.1),
            Some("0".into())
        );
        assert_eq!(get("GIT_ASKPASS"), Some(("GIT_ASKPASS".into(), None)));
        assert_eq!(get("SSH_ASKPASS"), Some(("SSH_ASKPASS".into(), None)));

        set_network_auth(dir.path(), None);
        let mut cmd = Command::new("git");
        let extra = apply_network_auth(&mut cmd, dir.path());
        assert!(
            !extra.iter().any(|a| a.starts_with("core.askPass")),
            "an entry survived its removal: {extra:?}"
        );
    }

    /// A repository has its own entry: another repository's root finds
    /// nothing, and another spelling of the same root finds it.
    #[test]
    fn entries_are_keyed_by_repository_root() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        set_network_auth(
            a.path(),
            Some(NetworkAuth {
                no_prompt: true,
                ..NetworkAuth::default()
            }),
        );
        assert!(network_auth_for(a.path()).is_some());
        assert!(network_auth_for(b.path()).is_none());
        let dotted = a.path().join(".");
        assert!(network_auth_for(&dotted).is_some());
        set_network_auth(a.path(), None);
        assert!(network_auth_for(a.path()).is_none());
    }
}
