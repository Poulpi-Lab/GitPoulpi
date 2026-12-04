//! The Git backend settings reach a running daemon live: a family forced
//! to system git is answered by system git, and once the choice goes back
//! to Inherit (libgit2 main) the same daemon answers with libgit2, with no
//! restart. Plus the `config` keys themselves through the CLI (what MCP's
//! `config_get` / `config_set` tools run).
//!
//! The discriminator is the one of `config.rs`: a `PATH` with no `git` on
//! it, where libgit2 answers `status` and system git cannot.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::WorkingTree;
use gitpoulpi_testkit::FixtureRepoBuilder;
use serde_json::Value;

const CLI_TIMEOUT: Duration = Duration::from_secs(30);

/// One `gitpoulpi` run with stdout/stderr in files (a detached daemon child
/// may hold a pipe open, see `daemon.rs`), returning (success, JSON).
fn run(config: &Path, cwd: &Path, env: &[(&str, &str)], args: &[&str]) -> (bool, Value) {
    let stdout_file = tempfile::NamedTempFile::new().unwrap();
    let stderr_file = tempfile::NamedTempFile::new().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_gitpoulpi"));
    command
        .env("GITPOULPI_CONFIG_DIR", config)
        .current_dir(cwd)
        .arg("--json")
        .args(args)
        .stdout(stdout_file.reopen().unwrap())
        .stderr(stderr_file.reopen().unwrap());
    for (k, v) in env {
        command.env(k, v);
    }
    let mut child = command.spawn().unwrap();
    let deadline = Instant::now() + CLI_TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("gitpoulpi {args:?} did not exit within {CLI_TIMEOUT:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = std::fs::read_to_string(stdout_file.path()).unwrap_or_default();
    let stderr = std::fs::read_to_string(stderr_file.path()).unwrap_or_default();
    let value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("not JSON ({err}): stdout={stdout} stderr={stderr}"));
    (status.success(), value)
}

struct StopOnDrop {
    config: std::path::PathBuf,
    session: &'static str,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        let _ = Command::new(env!("CARGO_BIN_EXE_gitpoulpi"))
            .env("GITPOULPI_CONFIG_DIR", &self.config)
            .args(["-s", self.session, "daemon", "stop", "--json"])
            .output();
    }
}

#[test]
fn a_running_daemon_follows_a_changed_family_choice_without_a_restart() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("new.txt"), "hello").unwrap();
    let config = tempfile::tempdir().unwrap();
    let no_git = tempfile::tempdir().unwrap();
    let path_without_git = no_git.path().to_string_lossy().into_owned();
    let env = [("PATH", path_without_git.as_str())];
    let root = repo.root().to_string_lossy().into_owned();
    let session = "git-backend-live";
    let _stop = StopOnDrop {
        config: config.path().to_path_buf(),
        session,
    };
    std::fs::write(
        config.path().join("config.toml"),
        "[git_backend.operations]\nstatus = \"system-git\"\n",
    )
    .unwrap();

    let (started, json) = run(
        config.path(),
        repo.root(),
        &env,
        &["-s", session, "daemon", "start"],
    );
    assert!(started, "{json}");

    // Forced to system git: with no git on PATH, status cannot answer.
    let (answered, json) = run(
        config.path(),
        repo.root(),
        &env,
        &["-s", session, "--repo", &root, "status"],
    );
    assert!(
        !answered,
        "status forced to system git answered with no git on PATH: {json}"
    );

    // Back to Inherit (libgit2 main), in the file only: the same daemon
    // answers from libgit2 once it has looked at the file again.
    std::fs::write(config.path().join("config.toml"), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let tree = loop {
        let (answered, json) = run(
            config.path(),
            repo.root(),
            &env,
            &["-s", session, "--repo", &root, "status"],
        );
        if answered {
            break serde_json::from_value::<WorkingTree>(json).unwrap();
        }
        assert!(
            Instant::now() < deadline,
            "the daemon never followed the setting: {json}"
        );
        std::thread::sleep(Duration::from_millis(200));
    };
    assert_eq!(tree.files.len(), 1);
    assert_eq!(tree.files[0].path.to_str(), Some("new.txt"));
}

#[test]
fn the_git_backend_keys_read_and_write_through_config() {
    let config = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let ok = |args: &[&str]| {
        let (success, json) = run(config.path(), cwd.path(), &[], args);
        assert!(success, "{args:?}: {json}");
        json
    };
    let main = ok(&["config", "get", "git_backend.main"]);
    assert_eq!(main["value"], Value::Null, "{main}");
    assert_eq!(main["source"], Value::from("default"), "{main}");
    ok(&["config", "set", "git_backend.main", "system-git"]);
    ok(&["config", "set", "git_backend.operations.diff", "libgit2"]);
    let main = ok(&["config", "get", "git_backend.main"]);
    assert_eq!(main["value"], Value::from("system-git"), "{main}");
    assert_eq!(main["source"], Value::from("file"), "{main}");
    let diff = ok(&["config", "get", "git_backend.operations.diff"]);
    assert_eq!(diff["value"], Value::from("libgit2"), "{diff}");
    // A word that names no backend is refused, the file unchanged.
    let (refused, json) = run(
        config.path(),
        cwd.path(),
        &[],
        &["config", "set", "git_backend.operations.diff", "mercurial"],
    );
    assert!(!refused, "{json}");
    let diff = ok(&["config", "get", "git_backend.operations.diff"]);
    assert_eq!(diff["value"], Value::from("libgit2"), "{diff}");
    // The older key still reads, and an env variable for it beats the file.
    let (_, env) = run(
        config.path(),
        cwd.path(),
        &[("GITPOULPI_GENERAL_DEFAULT_BACKEND", "git2")],
        &["config", "get", "git_backend.main"],
    );
    assert_eq!(env["value"], Value::from("libgit2"), "{env}");
}

// No test reads or writes the real config, data dir or credentials of whoever runs it.
gitpoulpi_testkit::isolate_binary!();
