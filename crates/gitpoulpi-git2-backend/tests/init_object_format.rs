//! A repository GitPoulpi creates is SHA-1 on a machine whose git makes SHA-256 ones: by the setting
//! (`init.defaultObjectFormat`), by the variable (`GIT_DEFAULT_HASH`), and one day by git's own default.
//!
//! Both are read from the environment of the process, so each case runs this binary again with that
//! environment instead of changing the one every other test shares.

use std::path::Path;
use std::process::Command;

use gitpoulpi_core::GitBackend;

const CHILD: &str = "GITPOULPI_TEST_HOSTILE_DEFAULT";

/// Whether a plain `git init` makes a SHA-256 repository here: the check below proves nothing otherwise.
fn git_defaults_to_sha256() -> bool {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let out = Command::new("git")
        .args(["init", "-q"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    gitpoulpi_core::object_format::check(dir.path()).is_err()
}

/// Runs only inside the process [`in_a_child`] starts.
#[test]
fn child_creates_sha1_repositories() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    if !git_defaults_to_sha256() {
        println!("NOT HOSTILE");
        return;
    }
    let backends: [&dyn GitBackend; 2] = [
        &gitpoulpi_cli_backend::SystemGitBackend::new(),
        &gitpoulpi_git2_backend::Git2Backend::new(),
    ];
    for backend in backends {
        gitpoulpi_testkit::contract::check_init_creates_a_sha1_repository(backend);
    }
    println!("CHECKED");
}

fn in_a_child(global_config: &Path, default_hash: Option<&str>) -> String {
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", "child_creates_sha1_repositories", "--nocapture"])
        .env(CHILD, "1")
        .env("GIT_CONFIG_GLOBAL", global_config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_DEFAULT_HASH");
    if let Some(hash) = default_hash {
        child.env("GIT_DEFAULT_HASH", hash);
    }
    let out = child.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    text
}

#[test]
fn init_stays_sha1_when_the_variable_says_sha256() {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let config = dir.path().join("gitconfig");
    std::fs::write(&config, "").unwrap();
    let text = in_a_child(&config, Some("sha256"));
    assert!(text.contains("CHECKED"), "{text}");
}

#[test]
fn init_stays_sha1_when_the_setting_says_sha256() {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let config = dir.path().join("gitconfig");
    std::fs::write(&config, "[init]\n\tdefaultObjectFormat = sha256\n").unwrap();
    let text = in_a_child(&config, None);
    if text.contains("NOT HOSTILE") {
        eprintln!("SKIPPED: this git does not know init.defaultObjectFormat");
        return;
    }
    assert!(text.contains("CHECKED"), "{text}");
}
