//! Git in WSL: a [`GitRunner`] that runs every git command of
//! `SystemGitBackend` inside a WSL distribution (Windows only).
//!
//! **One `wsl.exe` per daemon and distribution.** Starting `wsl.exe` costs a
//! Windows process plus a round trip to the WSL service, far more than git
//! itself on a small repository; a git client starts dozens of git commands
//! per refresh. So the runner starts `wsl.exe` once, running a small helper
//! of ours inside the distribution, and sends it every git command over the
//! pipe (`frame.rs`); the helper runs git there and streams stdout, stderr
//! and the exit code back. Commands run concurrently, each with its own
//! process group; when the pipe breaks the next command starts a new
//! `wsl.exe` (after a failed start, at most every [`RETRY_AFTER`]); when the
//! daemon ends, the pipe closes and the helper kills what still runs.
//!
//! **The helper** is a static `x86_64-unknown-linux-musl` binary built from
//! `helper_main.rs` by `build.rs` with `rustc` alone and embedded in the
//! Windows build; on first use it is copied to
//! `~/.cache/gitpoulpi/wsl-helper-<hash>` in the distribution (a new build
//! brings a new hash). Nothing is needed in the distribution but git: a
//! POSIX `sh` loop cannot multiplex several processes' binary stdin, stdout
//! and stderr over one pipe, and Perl or Python are not in every
//! distribution. `GITPOULPI_WSL_HELPER` names another helper file (a
//! development build).
//!
//! **Paths** are translated both ways (`paths.rs`). **Line endings**: git
//! for Windows usually sets `core.autocrlf` in its system or global config,
//! which git in WSL does not read; a working tree checked out by one would
//! then look modified to the other. So when the working tree is on a Windows
//! drive, the runner hands git in WSL the Windows side's `core.autocrlf` and
//! `core.eol` as its *system* config (`GIT_CONFIG_SYSTEM`, which includes the
//! distribution's own `/etc/gitconfig` first): WSL's `~/.gitconfig` and the
//! repository's own config still win.
//!
//! [`GitRunner`]: crate::runner::GitRunner

pub mod channel;
pub mod check;
pub mod detect;
pub mod focus;
pub mod frame;
#[cfg(unix)]
mod helper;
pub mod paths;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{WslStatus, WslUnavailableReason};
use gitpoulpi_core::{Error, Result};

use crate::runner::{GitRequest, GitRunner, RemoteChild, RunnerUnavailable};
use channel::Channel;
use paths::{PathMap, WslPaths};

/// After a failed start, how long the same failure is answered before
/// `wsl.exe` is tried again.
pub const RETRY_AFTER: Duration = Duration::from_secs(5);

/// The helper this build carries, when it was built with the Linux target.
#[cfg(gitpoulpi_wsl_helper)]
static EMBEDDED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/gitpoulpi-wsl-helper"));
#[cfg(not(gitpoulpi_wsl_helper))]
static EMBEDDED: &[u8] = &[];

/// The helper's bytes: `GITPOULPI_WSL_HELPER` (a file) when set, else the
/// embedded one; `None` when there is neither.
pub fn helper_bytes() -> Option<std::borrow::Cow<'static, [u8]>> {
    if let Some(path) = std::env::var_os("GITPOULPI_WSL_HELPER").filter(|p| !p.is_empty()) {
        return std::fs::read(path).ok().map(Into::into);
    }
    (!EMBEDDED.is_empty()).then_some(std::borrow::Cow::Borrowed(EMBEDDED))
}

/// The name the helper is installed under: its content's hash, so a new
/// build never runs an older helper.
pub fn helper_file_name(bytes: &[u8]) -> String {
    use sha2::Digest;
    let hash = sha2::Sha256::digest(bytes);
    let hex: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("wsl-helper-{hex}")
}

/// The `sh` script `wsl.exe` runs: the helper when it is installed, else the
/// missing line.
pub fn launch_script(name: &str) -> String {
    format!(
        "f=\"$HOME/.cache/gitpoulpi/{name}\"; if [ -x \"$f\" ]; then exec \"$f\"; fi; echo {}",
        frame::MISSING_LINE
    )
}

/// The `sh` script that installs the helper from its stdin.
pub fn install_script(name: &str) -> String {
    format!(
        "set -e; d=\"$HOME/.cache/gitpoulpi\"; mkdir -p \"$d\"; t=\"$d/.{name}.$$\"; \
         cat > \"$t\"; chmod 755 \"$t\"; mv -f \"$t\" \"$d/{name}\""
    )
}

/// The system config handed to git in WSL for a working tree on a Windows
/// drive (see the module docs), `None` when the Windows side sets neither
/// value.
pub fn carried_system_config(autocrlf: Option<&str>, eol: Option<&str>) -> Option<String> {
    let clean = |v: Option<&str>| {
        v.map(str::trim)
            .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric()))
            .map(str::to_string)
    };
    let (autocrlf, eol) = (clean(autocrlf), clean(eol));
    if autocrlf.is_none() && eol.is_none() {
        return None;
    }
    let mut text = String::from(
        "# Written by GitPoulpi for git in WSL: Git for Windows's line-ending\n\
         # settings, below the distribution's own system config.\n\
         [include]\n\tpath = /etc/gitconfig\n[core]\n",
    );
    if let Some(v) = autocrlf {
        text.push_str(&format!("\tautocrlf = {v}\n"));
    }
    if let Some(v) = eol {
        text.push_str(&format!("\teol = {v}\n"));
    }
    Some(text)
}

/// How the runner reaches a helper.
enum Launch {
    /// `wsl.exe` and the distribution `git_backend.wsl_distro` names (empty:
    /// the default one).
    Wsl { setting: String },
    /// The helper on a thread of this process, no path translation (tests).
    #[cfg(unix)]
    InProcess,
}

/// What a live connection knows.
struct Connected {
    channel: Arc<Channel>,
    map: PathMap,
    version: Option<(u32, u32)>,
    /// `GIT_CONFIG_SYSTEM` for working trees on a Windows drive (its path in
    /// the distribution).
    system_config: Option<String>,
    /// The `wsl.exe` process, ended when the runner is dropped.
    process: Option<std::process::Child>,
}

#[derive(Default)]
struct State {
    live: Option<Connected>,
    /// The last failed start, answered until [`RETRY_AFTER`] has passed.
    failed: Option<(Instant, WslUnavailableReason)>,
    /// How repositories were opened (`\\wsl$\` or `\\wsl.localhost\`).
    unc_host: Option<String>,
}

/// Git in WSL (see the module docs).
pub struct WslRunner {
    launch: Launch,
    state: Mutex<State>,
}

impl WslRunner {
    /// The runner for the distribution `setting` names (empty: WSL's
    /// default). Nothing starts until the first command.
    pub fn new(setting: &str) -> Self {
        Self {
            launch: Launch::Wsl {
                setting: setting.trim().to_string(),
            },
            state: Mutex::new(State::default()),
        }
    }

    /// A runner over the helper served on a thread of this process, with no
    /// path translation: what the tests use off Windows to run the real
    /// helper, protocol and `SystemGitBackend` over the runner, with git.
    #[cfg(unix)]
    pub fn in_process() -> Self {
        Self {
            launch: Launch::InProcess,
            state: Mutex::new(State::default()),
        }
    }

    /// The live connection, started (or restarted) when needed.
    fn connection(
        &self,
    ) -> std::result::Result<(Arc<Channel>, PathMap, Option<String>), WslUnavailableReason> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(live) = &state.live {
            if !live.channel.is_dead() {
                return Ok((
                    Arc::clone(&live.channel),
                    live.map.clone(),
                    live.system_config.clone(),
                ));
            }
        }
        if let Some(old) = state.live.take() {
            end_process(old);
        }
        if let Some((at, reason)) = &state.failed {
            if at.elapsed() < RETRY_AFTER {
                return Err(reason.clone());
            }
        }
        match self.connect() {
            Ok(mut live) => {
                if let (PathMap::Wsl(w), Some(host)) = (&mut live.map, &state.unc_host) {
                    w.unc_host = host.clone();
                }
                let out = (
                    Arc::clone(&live.channel),
                    live.map.clone(),
                    live.system_config.clone(),
                );
                state.failed = None;
                state.live = Some(live);
                Ok(out)
            }
            Err(reason) => {
                tracing::warn!("git in WSL: {}", reason.message()); // i18n-english
                state.failed = Some((Instant::now(), reason.clone()));
                Err(reason)
            }
        }
    }

    fn connect(&self) -> std::result::Result<Connected, WslUnavailableReason> {
        match &self.launch {
            #[cfg(unix)]
            Launch::InProcess => {
                let channel = channel::in_process().map_err(|e| WslUnavailableReason::Broken {
                    detail: e.to_string(),
                })?;
                let version = ask(&channel, "git", &["--version"])
                    .ok()
                    .and_then(|v| crate::process::parse_git_version(&v));
                Ok(Connected {
                    channel,
                    map: PathMap::Identity,
                    version,
                    system_config: None,
                    process: None,
                })
            }
            Launch::Wsl { setting } => connect_wsl(setting),
        }
    }

    /// Whether git in WSL is usable now (it starts the connection).
    pub fn status(&self) -> WslStatus {
        match self.connection() {
            Ok((channel, map, _)) => {
                let distro = match &map {
                    PathMap::Wsl(w) => w.distro.clone(),
                    PathMap::Identity => "local".into(),
                };
                let version = ask(&channel, "git", &["--version"]).unwrap_or_default();
                WslStatus::Ready {
                    distro,
                    git_version: version
                        .trim()
                        .trim_start_matches("git version ")
                        .to_string(),
                }
            }
            Err(reason) => WslStatus::Unavailable(reason),
        }
    }

    fn map(&self) -> PathMap {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match &state.live {
            Some(live) => live.map.clone(),
            None => match &self.launch {
                #[cfg(unix)]
                Launch::InProcess => PathMap::Identity,
                Launch::Wsl { .. } => PathMap::Wsl(WslPaths::new("", "/mnt/")),
            },
        }
    }

    fn note_host(&self, cwd: &Path) {
        let text = cwd.to_string_lossy().to_ascii_lowercase();
        let host = if text.contains(r"\\wsl$\") {
            "wsl$"
        } else if text.contains(r"\\wsl.localhost\") {
            "wsl.localhost"
        } else {
            return;
        };
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.unc_host = Some(host.to_string());
        if let Some(Connected {
            map: PathMap::Wsl(w),
            ..
        }) = &mut state.live
        {
            w.unc_host = host.to_string();
        }
    }
}

impl Drop for WslRunner {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(live) = state.live.take() {
            end_process(live);
        }
    }
}

/// Closes the helper's stdin (it kills what runs and exits), then ends
/// `wsl.exe` if it has not ended within a moment.
fn end_process(live: Connected) {
    live.channel.close();
    if let Some(mut child) = live.process {
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = child.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}

/// Runs `program args` through the helper and returns its stdout (an error
/// when it cannot start or fails).
fn ask(channel: &Arc<Channel>, program: &str, args: &[&str]) -> std::io::Result<String> {
    use std::io::Read;
    let mut child = channel.spawn(&frame::Spawn {
        program: program.into(),
        args: args.iter().map(|a| (*a).to_string()).collect(),
        stdout: true,
        ..Default::default()
    })?;
    let mut out = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        pipe.read_to_string(&mut out)?;
    }
    let status = child.process.wait()?;
    if status.success() {
        Ok(out)
    } else {
        Err(std::io::Error::other(format!("{program} failed")))
    }
}

/// Starts `wsl.exe` running `script` in `distro`. This may start the WSL
/// virtual machine, whose WSLg window then takes the foreground: the
/// window that had it gets it back (`focus`).
#[cfg(windows)]
fn start_wsl(distro: &str, script: &str, stdin: bool) -> std::io::Result<std::process::Child> {
    use std::process::Stdio;
    focus::watch_start();
    detect::wsl_command()
        .args(["-d", distro, "--cd", "~", "--exec", "sh", "-c", script])
        .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(windows)]
fn connect_wsl(setting: &str) -> std::result::Result<Connected, WslUnavailableReason> {
    use std::io::Write;
    let bytes = helper_bytes().ok_or(WslUnavailableReason::HelperNotBuilt)?;
    let distro = detect::resolve_distro(setting)?;
    let name = helper_file_name(&bytes);
    let broken = |e: std::io::Error| WslUnavailableReason::Broken {
        detail: e.to_string(),
    };
    let launch = || -> std::io::Result<(std::process::Child, std::io::Result<Arc<Channel>>)> {
        let mut child = start_wsl(&distro, &launch_script(&name), true)?;
        let stdin = child.stdin.take().expect("stdin was piped");
        let stdout = child.stdout.take().expect("stdout was piped");
        let channel = Channel::connect(Box::new(stdin), Box::new(stdout));
        Ok((child, channel))
    };
    let (mut process, mut channel) = launch().map_err(|_| WslUnavailableReason::NotInstalled)?;
    if matches!(&channel, Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
        let _ = process.wait();
        // First use (or a new build): install the helper, then start again.
        let mut install = start_wsl(&distro, &install_script(&name), true).map_err(broken)?;
        let mut pipe = install.stdin.take().expect("stdin was piped");
        pipe.write_all(&bytes).map_err(broken)?;
        drop(pipe);
        let done = install.wait().map_err(broken)?;
        if !done.success() {
            return Err(WslUnavailableReason::Broken {
                detail: format!("installing the helper in {distro} failed ({done})"),
            });
        }
        (process, channel) = launch().map_err(broken)?;
    }
    let channel = match channel {
        Ok(c) => c,
        Err(e) => {
            let _ = process.kill();
            return Err(broken(e));
        }
    };
    let version_text = match ask(&channel, "git", &["--version"]) {
        Ok(text) => text,
        Err(_) => {
            let reason = WslUnavailableReason::GitMissing {
                distro: distro.clone(),
            };
            remember_found(&distro, &WslStatus::Unavailable(reason.clone()));
            return Err(reason);
        }
    };
    let (git_version, version) = match detect::check_git_version(&distro, &version_text) {
        Ok(found) => found,
        Err(reason) => {
            remember_found(&distro, &WslStatus::Unavailable(reason.clone()));
            return Err(reason);
        }
    };
    remember_found(
        &distro,
        &WslStatus::Ready {
            distro: distro.clone(),
            git_version,
        },
    );
    let mount_root = ask(&channel, "wslpath", &["-u", "C:\\"])
        .ok()
        .and_then(|out| paths::mount_root_from_wslpath(&out))
        .unwrap_or_else(|| "/mnt/".into());
    let map = PathMap::Wsl(WslPaths::new(&distro, &mount_root));
    let system_config =
        write_carried_config(&distro).and_then(|p| map.to_wsl(&p.to_string_lossy()).ok());
    tracing::info!(
        "git in WSL: {distro}, {}, drives under {mount_root}", // i18n-english
        version_text.trim()
    );
    Ok(Connected {
        channel,
        map,
        version: Some(version),
        system_config,
        process: Some(process),
    })
}

#[cfg(not(windows))]
fn connect_wsl(_setting: &str) -> std::result::Result<Connected, WslUnavailableReason> {
    Err(WslUnavailableReason::NotWindows)
}

/// Writes the carried line-ending config (see the module docs) for
/// `distro` next to the other temporary files, from the Windows git's
/// system and global config. `None` when there is nothing to carry.
#[cfg(windows)]
fn write_carried_config(distro: &str) -> Option<PathBuf> {
    let read = |key: &str| {
        let mut cmd = std::process::Command::new(crate::process::git_program());
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd.args(["config", "--get", key])
            .current_dir(std::env::temp_dir())
            .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let text = carried_system_config(
        read("core.autocrlf").as_deref(),
        read("core.eol").as_deref(),
    )?;
    let path = std::env::temp_dir().join(format!("gitpoulpi-wsl-{}.gitconfig", safe_name(distro)));
    std::fs::write(&path, text).ok()?;
    Some(path)
}

fn unavailable(reason: WslUnavailableReason) -> std::io::Error {
    std::io::Error::other(RunnerUnavailable(reason))
}

impl GitRunner for WslRunner {
    fn kind(&self) -> &'static str {
        "wsl"
    }

    fn ready(&self) -> Result<()> {
        self.connection()
            .map(|_| ())
            .map_err(|reason| Error::WslUnavailable { reason })
    }

    fn spawn(&self, request: GitRequest) -> std::io::Result<RemoteChild> {
        self.note_host(&request.cwd);
        let mut last = None;
        // One retry: a pipe that broke since the last command is replaced.
        for _ in 0..2 {
            let (channel, map, system_config) = self.connection().map_err(unavailable)?;
            let cwd_text = paths::host_text(&request.cwd);
            let cwd = map
                .to_wsl(&cwd_text)
                .map_err(|path| unavailable(WslUnavailableReason::PathUnreachable { path }))?;
            let args = map
                .map_args(&request.args)
                .map_err(|path| unavailable(WslUnavailableReason::PathUnreachable { path }))?;
            let mut env = Vec::with_capacity(request.env.len() + 1);
            for (k, v) in &request.env {
                let v = map
                    .map_env_value(v)
                    .map_err(|path| unavailable(WslUnavailableReason::PathUnreachable { path }))?;
                env.push((k.clone(), v));
            }
            if let (Some(config), PathMap::Wsl(w)) = (&system_config, &map) {
                let on_drive = cwd.starts_with(&w.mount_root);
                if on_drive && !env.iter().any(|(k, _)| k == "GIT_CONFIG_SYSTEM") {
                    env.push(("GIT_CONFIG_SYSTEM".into(), config.clone()));
                }
            }
            let spawn = frame::Spawn {
                program: "git".into(),
                args,
                cwd,
                env,
                env_remove: request.env_remove.clone(),
                stdin: request.stdin,
                stdout: request.stdout,
                stderr: request.stderr,
            };
            match channel.spawn(&spawn) {
                Ok(child) => return Ok(child),
                Err(e) if channel.is_dead() => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| std::io::Error::other("the WSL helper stopped")))
    }

    fn to_git_path(&self, host: &Path) -> Result<String> {
        self.map()
            .to_wsl(&paths::host_text(host))
            .map_err(|path| Error::WslUnavailable {
                reason: WslUnavailableReason::PathUnreachable { path },
            })
    }

    fn to_host_path(&self, git: &str) -> PathBuf {
        self.map().to_host(git)
    }

    fn map_message(&self, text: &str) -> String {
        self.map().map_message(text)
    }

    fn git_version(&self) -> Option<(u32, u32)> {
        let _ = self.connection();
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.live.as_ref().and_then(|l| l.version)
    }
}

/// A distribution's name as a file name part.
fn safe_name(distro: &str) -> String {
    distro
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Where the last connection to `distro` wrote what it found.
fn found_file(distro: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gitpoulpi-wsl-{}.found.json", safe_name(distro)))
}

/// Records what a connection to `distro` found about its git (ready with
/// its version, or missing, or too old), for Settings to show: the runner
/// runs in the daemon, Settings in a frontend, and no check of its own may
/// start the WSL virtual machine for it (`check`). Next to the carried
/// config, in the temporary folder.
pub fn remember_found(distro: &str, status: &WslStatus) {
    if let Ok(text) = serde_json::to_string(status) {
        let _ = std::fs::write(found_file(distro), text);
    }
}

/// What the last connection to `distro` found ([`remember_found`]), `None`
/// when no git command has run there yet.
pub fn last_found(distro: &str) -> Option<WslStatus> {
    let text = std::fs::read_to_string(found_file(distro)).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scripts_install_and_start_the_helper_by_its_hash() {
        let name = helper_file_name(b"helper bytes");
        assert!(name.starts_with("wsl-helper-") && name.len() == "wsl-helper-".len() + 16);
        assert_ne!(name, helper_file_name(b"other bytes"));
        let launch = launch_script(&name);
        assert!(
            launch.contains(&name)
                && launch.contains("exec")
                && launch.contains(frame::MISSING_LINE)
        );
        let install = install_script(&name);
        assert!(
            install.contains("cat >") && install.contains("chmod 755") && install.contains("mv -f")
        );
    }

    #[test]
    fn the_carried_config_holds_only_safe_line_ending_values() {
        assert_eq!(carried_system_config(None, None), None);
        assert_eq!(carried_system_config(Some(""), Some(" ")), None);
        let text = carried_system_config(Some("true\n"), None).unwrap();
        assert!(text.contains("path = /etc/gitconfig"));
        assert!(text.contains("autocrlf = true"));
        assert!(!text.contains("eol"));
        let both = carried_system_config(Some("input"), Some("lf")).unwrap();
        assert!(both.contains("autocrlf = input") && both.contains("eol = lf"));
        // Nothing that could inject another config line.
        assert_eq!(carried_system_config(Some("true\n[x]"), None), None);
        // The include comes first: the carried values win over /etc/gitconfig.
        assert!(text.find("[include]").unwrap() < text.find("autocrlf").unwrap());
    }

    #[test]
    fn off_windows_the_status_says_so() {
        if !cfg!(windows) {
            assert_eq!(
                check::WslChecker::global().status(""),
                Some(WslStatus::Unavailable(WslUnavailableReason::NotWindows))
            );
            assert!(matches!(
                WslRunner::new("").ready(),
                Err(Error::WslUnavailable {
                    reason: WslUnavailableReason::NotWindows
                })
            ));
        }
    }

    #[test]
    fn what_a_connection_found_is_read_back() {
        let distro = format!("Test Distro {}", std::process::id());
        assert_eq!(last_found(&distro), None);
        let ready = WslStatus::Ready {
            distro: distro.clone(),
            git_version: "2.43.0".into(),
        };
        remember_found(&distro, &ready);
        assert_eq!(last_found(&distro), Some(ready));
        let missing = WslStatus::Unavailable(WslUnavailableReason::GitMissing {
            distro: distro.clone(),
        });
        remember_found(&distro, &missing);
        assert_eq!(last_found(&distro), Some(missing));
        let _ = std::fs::remove_file(found_file(&distro));
    }

    #[cfg(unix)]
    #[test]
    fn the_in_process_runner_runs_git_and_reports_ready() {
        let runner = WslRunner::in_process();
        assert!(runner.ready().is_ok());
        assert!(runner.git_version().is_some());
        assert!(runner.status().is_ready());
    }
}
