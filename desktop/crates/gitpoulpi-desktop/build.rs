//! The short hash a development build shows next to its version in the title bar (`GITPOULPI_GIT_HASH`, read
//! with `option_env!`), as the terminal UI's build script does: none for a release archive
//! (`GITPOULPI_DIST`) or when the sources are not a checkout.

mod build_crates;

use std::path::PathBuf;
use std::process::Command;

fn run_git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

fn main() {
    build_crates::run();
    println!("cargo:rerun-if-env-changed=GITPOULPI_DIST");
    if std::env::var_os("GITPOULPI_DIST").is_some() {
        return;
    }
    let Some(hash) = run_git(&["rev-parse", "--short=7", "HEAD"]) else {
        return;
    };
    println!("cargo:rustc-env=GITPOULPI_GIT_HASH={hash}");
    let watch = |what: &str| {
        if let Some(path) = run_git(&["rev-parse", "--git-path", what]) {
            let path = PathBuf::from(path);
            if path.exists() {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
    };
    watch("HEAD");
    if let Some(branch) = run_git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&branch);
    }
}
