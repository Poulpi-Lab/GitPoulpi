//! The installed git's version line, for a frontend's diagnostics, so none
//! runs `git --version` itself.
//!
//! The subprocess runs once per process on a thread of its own (a frontend's
//! render loop must never wait on it): the first caller gets a placeholder,
//! the next one the answer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// The placeholder until the probe has answered.
pub const STILL_ASKING: &str = "(still being asked)";

/// What the probe says when no git can be started.
pub const NOT_FOUND: &str = "not found";

/// `git --version` (`git version 2.45.2`), or [`STILL_ASKING`] while the
/// first probe is running, or [`NOT_FOUND`]. Never blocks.
pub fn git_version() -> String {
    static VERSION: OnceLock<String> = OnceLock::new();
    static ASKED: AtomicBool = AtomicBool::new(false);
    if let Some(v) = VERSION.get() {
        return v.clone();
    }
    if !ASKED.swap(true, Ordering::SeqCst) {
        let _ = std::thread::Builder::new()
            .name("git-version".into())
            .spawn(|| {
                let text = std::process::Command::new(gitpoulpi_cli_backend::git_program())
                    .arg("--version")
                    .output()
                    .ok()
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| NOT_FOUND.to_string());
                let _ = VERSION.set(text);
            });
    }
    STILL_ASKING.to_string()
}

/// Starts the probe early (opening a log, a first failure), so a report made
/// a moment later has the answer.
pub fn warm_up() {
    let _ = git_version();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_arrives_without_blocking_the_caller() {
        let first = git_version();
        assert!(
            first == STILL_ASKING || first.starts_with("git version"),
            "{first}"
        );
        for _ in 0..100 {
            let text = git_version();
            if text != STILL_ASKING {
                assert!(
                    text.starts_with("git version") || text == NOT_FOUND,
                    "{text}"
                );
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the probe never answered");
    }
}
