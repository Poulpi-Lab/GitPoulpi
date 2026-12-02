//! The remotes badge of a branch with extra push targets: `origin ↑2 · gitlab ↑2↓1 · backup new` where it
//! fits, `⇉3 ↑2↓1` in a narrow row, `⇉3` as the last resort. One place turns the daemon's
//! `Ref.multi_remote` into words, health and the tooltip, so the Refs row and the tooltip cannot tell
//! different stories. The colour is the frontend's: green for [`Health::InSync`], yellow for
//! [`Health::Pending`], red for [`Health::Diverged`].
//!
//! The terminal UI's `multi_remote_badge` states the same rules over its own cell widths; the pure part is
//! here for the desktop.

use gitpoulpi_core::domain::{RemoteRelation, RemoteTargetState};
use gitpoulpi_i18n::msg::multi_remote as m;

/// The "several remotes" glyph (U+21C9, rightwards paired arrows).
pub const GLYPH: &str = "\u{21C9}";

/// How the remotes of a branch stand as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    InSync,
    /// Some remote is only ahead or behind, has no copy yet or is gone.
    Pending,
    Diverged,
}

pub fn health(targets: &[RemoteTargetState]) -> Health {
    let mut out = Health::InSync;
    for t in targets {
        let h = if t.missing {
            Health::Pending
        } else {
            match t.relation {
                RemoteRelation::UpToDate => Health::InSync,
                RemoteRelation::LocalAhead(_)
                | RemoteRelation::RemoteAhead(_)
                | RemoteRelation::Absent => Health::Pending,
                RemoteRelation::Diverged { .. } | RemoteRelation::Unrelated => Health::Diverged,
            }
        };
        match (out, h) {
            (_, Health::Diverged) => out = Health::Diverged,
            (Health::InSync, Health::Pending) => out = Health::Pending,
            _ => {}
        }
    }
    out
}

/// `↑2`, `↓1`, `↑2↓1`, `=`, or the word for the other states.
fn relation_text(t: &RemoteTargetState) -> String {
    if t.missing {
        return m::STATE_GONE.get().to_string();
    }
    match t.relation {
        RemoteRelation::UpToDate => "=".to_string(),
        RemoteRelation::LocalAhead(n) => format!("\u{2191}{n}"),
        RemoteRelation::RemoteAhead(n) => format!("\u{2193}{n}"),
        RemoteRelation::Diverged { ahead, behind } => format!("\u{2191}{ahead}\u{2193}{behind}"),
        RemoteRelation::Absent => m::STATE_NEW.get().to_string(),
        RemoteRelation::Unrelated => m::STATE_UNRELATED.get().to_string(),
    }
}

/// `origin ↑2 · gitlab ↑2↓1 · backup new`.
pub fn wide_form(targets: &[RemoteTargetState]) -> String {
    targets
        .iter()
        .map(|t| format!("{} {}", t.remote, relation_text(t)))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// `⇉3`.
pub fn compact_form(targets: &[RemoteTargetState]) -> String {
    format!("{GLYPH}{}", targets.len())
}

/// `⇉3 ↑2↓1`: the count of remotes and the largest ahead and behind among them (`=` when all are in sync,
/// nothing when only counts are unknown).
pub fn narrow_form(targets: &[RemoteTargetState]) -> String {
    let (mut ahead, mut behind) = (0u32, 0u32);
    for t in targets.iter().filter(|t| !t.missing) {
        match t.relation {
            RemoteRelation::LocalAhead(n) => ahead = ahead.max(n),
            RemoteRelation::RemoteAhead(n) => behind = behind.max(n),
            RemoteRelation::Diverged {
                ahead: a,
                behind: b,
            } => {
                ahead = ahead.max(a);
                behind = behind.max(b);
            }
            _ => {}
        }
    }
    let mut out = compact_form(targets);
    if health(targets) == Health::InSync {
        out.push_str(" =");
    } else if ahead > 0 || behind > 0 {
        out.push(' ');
        if ahead > 0 {
            out.push_str(&format!("\u{2191}{ahead}"));
        }
        if behind > 0 {
            out.push_str(&format!("\u{2193}{behind}"));
        }
    }
    out
}

/// The most informative form that fits `budget` display columns, `None` when not even the compact one does
/// (the terminal UI's `multi_remote_badge::fit`).
pub fn fit(targets: &[RemoteTargetState], budget: usize) -> Option<String> {
    use unicode_width::UnicodeWidthStr as _;
    if targets.is_empty() {
        return None;
    }
    [
        wide_form(targets),
        narrow_form(targets),
        compact_form(targets),
    ]
    .into_iter()
    .find(|f| f.width() <= budget)
}

/// The tooltip: a title, then one line per remote in words.
pub fn tooltip_lines(branch: &str, targets: &[RemoteTargetState]) -> Vec<String> {
    let mut lines = vec![m::tip_title(branch)];
    for t in targets {
        lines.push(if t.missing {
            m::tip_gone(&t.remote)
        } else {
            match t.relation {
                RemoteRelation::UpToDate => m::tip_in_sync(&t.remote),
                RemoteRelation::LocalAhead(n) => m::tip_ahead(&t.remote, n),
                RemoteRelation::RemoteAhead(n) => m::tip_behind(&t.remote, n),
                RemoteRelation::Diverged { ahead, behind } => {
                    m::tip_diverged(&t.remote, ahead, behind)
                }
                RemoteRelation::Absent => m::tip_new(&t.remote),
                RemoteRelation::Unrelated => m::tip_unrelated(&t.remote),
            }
        });
    }
    lines.push(m::TIP_OPEN_HINT.get().to_string());
    lines
}
