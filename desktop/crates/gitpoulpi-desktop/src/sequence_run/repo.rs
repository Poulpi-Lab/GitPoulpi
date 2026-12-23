//! The repository's own sequences (`.gitpoulpi/sequences.toml`) in the window: what the active
//! repository's file holds and whether the user trusted exactly that. The file can come from other
//! people, so it is read through `gitpoulpi_session::inspect_repo_sequences`; only a trusted file
//! reaches the registry (palette rows, shortcuts, runs), an untrusted or changed one only raises the
//! notice and the three palette commands (review, trust, ignore). The trust record is
//! `RepoState::trusted_sequences`, written here and by the Sequences page for the user's own edits.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use gitpoulpi_config::sequences::SequenceDef;
use gitpoulpi_i18n::msg::sequence_run as m;
use gitpoulpi_link::sequence_repo::{Notice, RepoSequenceWatch};
use gpui_kit::{App, Window};

use crate::commands::status;
use crate::dialogs::{self, Choice, Spec};

/// Where a repository's state file lives (the trust record is in it).
pub fn state_file(root: &Path) -> PathBuf {
    gitpoulpi_link::repo_state_path::repo_state_path(root)
}

thread_local! {
    /// The watch of the active repository's file (the shared model; the window owns the one instance). The UI
    /// thread's own, as every function here is called from it: windows of parallel tests, one thread each,
    /// would otherwise take the watch from each other, and each time rebuild their keymap and draw.
    static WATCH: RefCell<RepoSequenceWatch> = const { RefCell::new(RepoSequenceWatch::new(state_file)) };
}

fn with<R>(f: impl FnOnce(&mut RepoSequenceWatch) -> R) -> R {
    WATCH.with_borrow_mut(f)
}

/// The words of the notice.
pub fn notice_text(notice: &Notice) -> String {
    let n = notice.count as u64;
    if notice.changed {
        m::repo_notice_changed(n)
    } else {
        m::repo_notice(n)
    }
}

/// Follows `root` (the active repository) and its file. `true` when it was read again, so the keymap
/// must be rebuilt.
pub fn sync(root: &Path) -> bool {
    with(|w| w.sync(root))
}

/// Forgets the repository (the Home tab is on screen). `true` when there was one.
pub fn forget() -> bool {
    with(|w| {
        let had = w.root().is_some();
        *w = RepoSequenceWatch::new(state_file);
        had
    })
}

/// The repository sequences that may be offered: the file's, when trusted.
pub fn trusted_defs() -> Vec<SequenceDef> {
    with(|w| w.trusted_defs())
}

/// The trusted sequences of `root` read from disk right now.
pub fn fresh_trusted(root: &Path) -> Vec<SequenceDef> {
    gitpoulpi_link::sequence_repo::fresh_trusted(root, state_file)
}

/// The file waits for an answer (ignored or not): what the palette commands need.
pub fn pending() -> Option<Notice> {
    with(|w| w.pending())
}

/// The file waits for an answer and the user did not ignore it: the notice to show.
pub fn notice() -> Option<Notice> {
    with(|w| w.notice())
}

/// The file's sequences, trusted or not, for the review.
pub fn reviewed() -> Vec<SequenceDef> {
    with(|w| w.reviewed())
}

/// Hides the notice until the file changes.
pub fn ignore() {
    with(|w| w.ignore());
}

/// Trusts the file as it is on disk now. Returns how many sequences, or why it could not be saved.
pub fn trust() -> Result<usize, String> {
    with(|w| w.trust())
}

/// Whether the user's own edit may count as trusted (see the shared rule).
pub fn trusted_before_edit(root: &Path) -> bool {
    gitpoulpi_link::sequence_repo::trusted_before_edit(root, state_file)
}

/// After the user wrote the file in Settings: trusts it again when it was trusted before the edit.
pub fn retrust_after_edit(root: &Path, was_trusted: bool) {
    with(|w| w.retrust_after_edit(root, was_trusted));
}

/// One line per step, a heading per sequence.
pub fn review_lines(defs: &[SequenceDef]) -> Vec<String> {
    use gitpoulpi_config::sequences::PauseMode;
    let mut out = vec![m::REPO_REVIEW_INTRO.get().to_string()];
    for def in defs {
        let name = if def.name.trim().is_empty() {
            &def.id
        } else {
            &def.name
        };
        out.push(String::new());
        out.push(m::repo_review_sequence(name, &def.id));
        for (i, step) in def.steps.iter().enumerate() {
            let mut line = format!("  {}", m::repo_review_step((i + 1) as u64, &step.run));
            match step.pause {
                PauseMode::Always => {
                    line.push_str("  \u{b7} ");
                    line.push_str(m::REPO_REVIEW_PAUSE_ALWAYS.get());
                }
                PauseMode::Never => {
                    line.push_str("  \u{b7} ");
                    line.push_str(m::REPO_REVIEW_PAUSE_NEVER.get());
                }
                PauseMode::Default => {}
            }
            if !step.options.is_empty() {
                let options: Vec<String> = step
                    .options
                    .iter()
                    .map(|(k, v)| match v {
                        toml::Value::String(s) => format!("{k}={s}"),
                        other => format!("{k}={other}"),
                    })
                    .collect();
                line.push_str("  \u{b7} ");
                line.push_str(&m::repo_review_options(options.join(", ")));
            }
            out.push(line);
        }
    }
    out
}

/// `Sequence: Trust This Repository's Sequences`.
pub fn trust_now(cx: &mut App) {
    match trust() {
        Ok(n) => {
            status::set(cx, m::say_repo_trusted(n as u64));
            crate::prefs::PrefsStore::reinstall_keymap(cx);
        }
        Err(why) => status::set_error(cx, why),
    }
}

/// `Sequence: Ignore This Repository's Sequences`.
pub fn ignore_now(cx: &mut App) {
    ignore();
    status::set(cx, m::SAY_REPO_IGNORED.get());
}

/// `Sequence: Review This Repository's Sequences`: every sequence and step, then Trust or Close.
pub fn review(window: &mut Window, cx: &mut App) {
    let defs = reviewed();
    if defs.is_empty() {
        return;
    }
    dialogs::open(
        window,
        cx,
        Spec {
            title: m::REPO_REVIEW_TITLE.get().to_string(),
            lines: review_lines(&defs),
            choices: vec![
                Choice::new(m::REPO_REVIEW_TRUST.get()),
                Choice::new(m::REPO_REVIEW_CLOSE.get()),
            ],
            hint: String::new(),
            highlight_first: false,
            yes_no_keys: false,
        },
        |ix, cx| {
            if ix == 0 {
                trust_now(cx);
            }
        },
        || {},
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "[[sequences]]\nid = \"ship\"\nname = \"Ship it\"\n[[sequences.steps]]\nrun = \"stage_all\"\n";

    #[test]
    fn the_review_lists_every_step() {
        let dir = tempfile::tempdir().unwrap();
        let file = gitpoulpi_config::sequences::repo_file(dir.path());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, ONE).unwrap();
        let mut w = RepoSequenceWatch::new(state_file);
        w.load(dir.path());
        let defs = w.reviewed();
        let lines = review_lines(&defs);
        assert!(lines.iter().any(|l| l.contains("stage_all")));
        assert!(lines.iter().any(|l| l.contains("Ship it")));
    }

    /// Falsified: with one watch for the process, the other thread's repository takes it and this one is
    /// read again.
    #[test]
    fn a_window_of_another_thread_does_not_take_the_watch() {
        let (mine, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert!(sync(mine.path()), "read a first time");
        std::thread::scope(|s| {
            s.spawn(|| assert!(sync(other.path())));
        });
        assert!(!sync(mine.path()), "nothing moved here");
    }
}
