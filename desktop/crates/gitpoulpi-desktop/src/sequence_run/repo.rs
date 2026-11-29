//! The repository's own sequences (`.gitpoulpi/sequences.toml`) in the window: what the active
//! repository's file holds and whether the user trusted exactly that. The file can come from other
//! people, so it is read through `gitpoulpi_session::inspect_repo_sequences`; only a trusted file
//! reaches the registry (palette rows, shortcuts, runs), an untrusted or changed one only raises the
//! notice and the three palette commands (review, trust, ignore). The trust record is
//! `RepoState::trusted_sequences`, written here and by the Sequences page for the user's own edits.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use gitpoulpi_config::sequences::SequenceDef;
use gitpoulpi_i18n::msg::sequence_run as m;
use gitpoulpi_session::{inspect_repo_sequences, RepoSequences, RepoState, SequencesTrust};
use gpui_kit::{App, Window};

use crate::commands::status;
use crate::dialogs::{self, Choice, Spec};

type Stamp = [Option<(SystemTime, u64)>; 2];

struct Entry {
    root: PathBuf,
    stamp: Stamp,
    seen: RepoSequences,
    /// The hash the user chose to ignore for this session.
    ignored: Option<String>,
}

static REPO: Mutex<Option<Entry>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Option<Entry>) -> R) -> R {
    f(&mut REPO.lock().unwrap_or_else(|e| e.into_inner()))
}

fn stamp_of(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn state_file(root: &Path) -> PathBuf {
    gitpoulpi_link::repo_state_path::repo_state_path(root)
}

fn stamps(root: &Path) -> Stamp {
    [
        stamp_of(&gitpoulpi_config::sequences::repo_file(root)),
        stamp_of(&state_file(root)),
    ]
}

fn read(root: &Path) -> RepoSequences {
    let state = RepoState::load(&state_file(root)).unwrap_or_default();
    inspect_repo_sequences(root, &state)
}

/// The question to ask: how many sequences the file defines, and whether it was trusted once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub count: usize,
    pub changed: bool,
}

impl Notice {
    pub fn text(&self) -> String {
        let n = self.count as u64;
        if self.changed {
            m::repo_notice_changed(n)
        } else {
            m::repo_notice(n)
        }
    }
}

/// Follows `root` (the active repository) and its file: cheap (two `stat`s) unless something moved.
/// `true` when it was read again, so the keymap must be rebuilt.
pub fn sync(root: &Path) -> bool {
    let now = stamps(root);
    let moved = with(|e| e.as_ref().is_none_or(|e| e.root != root || e.stamp != now));
    if moved {
        load(root);
    }
    moved
}

/// Re-reads the file for `root` now.
pub fn load(root: &Path) {
    let seen = read(root);
    let stamp = stamps(root);
    with(|slot| {
        // An "ignore" holds only while the file stays what it was when the user ignored it.
        let ignored = slot
            .take()
            .filter(|e| e.root == root)
            .and_then(|e| e.ignored)
            .filter(|h| *h == seen.hash);
        *slot = Some(Entry {
            root: root.to_path_buf(),
            stamp,
            seen,
            ignored,
        });
    });
}

/// Forgets the repository (the Home tab is on screen). `true` when there was one.
pub fn forget() -> bool {
    with(|slot| slot.take().is_some())
}

/// The repository sequences that may be offered: the file's, when trusted.
pub fn trusted_defs() -> Vec<SequenceDef> {
    with(|slot| {
        slot.as_ref()
            .map(|e| e.seen.trusted().to_vec())
            .unwrap_or_default()
    })
}

/// The trusted sequences of `root` read from disk right now (what a run starts from: what runs is
/// what is trusted at that moment).
pub fn fresh_trusted(root: &Path) -> Vec<SequenceDef> {
    read(root).trusted().to_vec()
}

/// The file waits for an answer (ignored or not): what the palette commands need.
pub fn pending() -> Option<Notice> {
    with(|slot| {
        let e = slot.as_ref()?;
        e.seen.needs_answer().then(|| Notice {
            count: e.seen.defs.len(),
            changed: e.seen.trust == SequencesTrust::Changed,
        })
    })
}

/// The file waits for an answer and the user did not ignore it: the notice to show.
pub fn notice() -> Option<Notice> {
    with(|slot| {
        let e = slot.as_ref()?;
        if !e.seen.needs_answer() || e.ignored.as_deref() == Some(e.seen.hash.as_str()) {
            return None;
        }
        Some(Notice {
            count: e.seen.defs.len(),
            changed: e.seen.trust == SequencesTrust::Changed,
        })
    })
}

/// The file's sequences, trusted or not, for the review.
pub fn reviewed() -> Vec<SequenceDef> {
    with(|slot| {
        slot.as_ref()
            .map(|e| e.seen.defs.clone())
            .unwrap_or_default()
    })
}

fn root() -> Option<PathBuf> {
    with(|slot| slot.as_ref().map(|e| e.root.clone()))
}

/// Hides the notice until the file changes.
pub fn ignore() {
    with(|slot| {
        if let Some(e) = slot.as_mut() {
            e.ignored = Some(e.seen.hash.clone());
        }
    });
}

/// Trusts the file as it is on disk now: the hash recorded is the one of the sequences just read, so
/// what was reviewed is what is trusted. Returns how many sequences, or why it could not be saved.
pub fn trust() -> Result<usize, String> {
    let root = root().ok_or_else(|| "no repository".to_string())?;
    trust_at(&root)
}

fn trust_at(root: &Path) -> Result<usize, String> {
    let seen = read(root);
    if seen.defs.is_empty() {
        return Ok(0);
    }
    let path = state_file(root);
    let mut state = RepoState::load(&path).unwrap_or_default();
    state.trust_sequences(
        &seen.hash,
        seen.defs.iter().map(|d| d.id.clone()).collect(),
        gitpoulpi_session::now_seconds(),
    );
    state.save(&path).map_err(|e| e.to_string())?;
    load(root);
    Ok(seen.defs.len())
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
        let defs = read(dir.path()).defs;
        let lines = review_lines(&defs);
        assert!(lines.iter().any(|l| l.contains("stage_all")));
        assert!(lines.iter().any(|l| l.contains("Ship it")));
    }
}
