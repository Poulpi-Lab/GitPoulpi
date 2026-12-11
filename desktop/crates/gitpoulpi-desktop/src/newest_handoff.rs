//! Dev mode's "newest build" for a start from a shortcut: with `ui.launcher_build = "newest"` a shortcut
//! names one build (`desktop/target/dist` or `desktop/target/release`, whichever was newest when it was
//! written), and the window must still come from the one built last. There is no launch helper between a
//! windowed shortcut and this program, so the program itself hands the start over, first thing in `main`,
//! before any window or daemon work: it starts the newest sibling build with the same arguments and ends.
//!
//! The handed-over start carries [`HANDOFF_ENV`], so it never hands over again (no loop, even when a build
//! finishes in between). Only a start with `--launcher` does it: a start from a terminal or a script runs
//! the exe it names.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Set on the start a handover makes: that start runs, whatever is newer by then.
pub const HANDOFF_ENV: &str = "GITPOULPI_DESKTOP_HANDED_OVER";

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// The build a start of `current` must hand over to, or `None` to go on here. Only a start from a
/// shortcut (`launcher`), in newest mode (`newest`: dev mode and `ui.launcher_build = "newest"`), that
/// was not handed over already (`handed`), and only when the newest build of `current`'s workspace
/// ([`gitpoulpi_config::dev_mode::newest_build`]) is another file. Reads file times, never starts
/// anything.
pub fn target(current: &Path, launcher: bool, newest: bool, handed: bool) -> Option<PathBuf> {
    if !launcher || !newest || handed {
        return None;
    }
    let best = gitpoulpi_config::dev_mode::newest_build(current);
    (!same_path(&best, current)).then_some(best)
}

/// Hands this start over to the newest build when [`target`] says so; true when that build was started
/// (the caller then ends). Reads `config.toml` only for a start with `--launcher`.
pub fn hand_over() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let launcher = args.iter().any(|a| a == "--launcher");
    let handed = std::env::var_os(HANDOFF_ENV).is_some();
    if !launcher || handed {
        return false;
    }
    let Ok(current) = std::env::current_exe() else {
        return false;
    };
    let newest = gitpoulpi_config::dev_mode::launcher_newest_on_disk(&current);
    let Some(build) = target(&current, launcher, newest, handed) else {
        return false;
    };
    std::process::Command::new(build)
        .args(&args)
        .env(HANDOFF_ENV, "1")
        .spawn()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    /// A checkout with its desktop workspace and both builds of the program; `newer` is built last.
    fn builds(root: &Path, newer: &str) -> (PathBuf, PathBuf) {
        std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::create_dir_all(root.join("crates/gitpoulpi-tui")).unwrap();
        let ws = root.join("desktop");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("Cargo.toml"), "[workspace]\n").unwrap();
        let mut out = Vec::new();
        for profile in ["dist", "release"] {
            let dir = ws.join("target").join(profile);
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("gitpoulpi-desktop.exe");
            let age = if profile == newer { 10 } else { 100 };
            std::fs::File::create(&exe)
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
            out.push(exe);
        }
        (out[0].clone(), out[1].clone())
    }

    #[test]
    fn a_shortcut_start_of_the_older_build_hands_over_to_the_newer_one() {
        let tmp = tempfile::tempdir().unwrap();
        let (dist, release) = builds(tmp.path(), "release");
        assert_eq!(target(&dist, true, true, false), Some(release.clone()));
        // The newest build itself goes on.
        assert_eq!(target(&release, true, true, false), None);
    }

    #[test]
    fn no_handover_without_the_launcher_flag_newest_mode_or_after_one_handover() {
        let tmp = tempfile::tempdir().unwrap();
        let (dist, _) = builds(tmp.path(), "release");
        assert_eq!(
            target(&dist, false, true, false),
            None,
            "not from a shortcut"
        );
        assert_eq!(target(&dist, true, false, false), None, "newest mode off");
        assert_eq!(target(&dist, true, true, true), None, "already handed over");
    }

    #[test]
    fn a_build_outside_a_checkout_never_hands_over() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("bin/gitpoulpi-desktop.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        assert_eq!(target(&exe, true, true, false), None);
    }
}
