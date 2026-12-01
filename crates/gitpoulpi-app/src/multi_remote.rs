//! The remotes badge of a branch with extra push targets, as words: `⇉3` in a Log pill, the longer forms in a
//! Refs row, and the tooltip. One place turns the daemon's `Ref.multi_remote` into text and a health, so the
//! terminal UI and the desktop tell the same story (each draws the health in its own colours).
//!
//! The glyphs (U+21C9, U+2191, U+2193) are text-default. Health: in sync, pending (some remote is only ahead,
//! behind or still without the branch), diverged (one has diverged or shares no history).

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

/// `⇉3`.
pub fn compact_form(targets: &[RemoteTargetState]) -> String {
    format!("{GLYPH}{}", targets.len())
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

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::TargetRole;

    fn target(remote: &str, relation: RemoteRelation) -> RemoteTargetState {
        RemoteTargetState {
            remote: remote.into(),
            branch: "feat".into(),
            role: TargetRole::PushTo,
            pull: false,
            tracking: Some(format!("{remote}/feat")),
            relation,
            missing: false,
        }
    }

    #[test]
    fn the_compact_form_counts_the_remotes_and_the_health_is_the_worst_of_them() {
        let both = [
            target("origin", RemoteRelation::UpToDate),
            target("gitlab", RemoteRelation::LocalAhead(2)),
        ];
        assert_eq!(compact_form(&both), "\u{21C9}2");
        assert_eq!(health(&both), Health::Pending);
        let diverged = [
            target("origin", RemoteRelation::UpToDate),
            target(
                "gitlab",
                RemoteRelation::Diverged {
                    ahead: 1,
                    behind: 1,
                },
            ),
        ];
        assert_eq!(health(&diverged), Health::Diverged);
        assert_eq!(
            health(&[target("origin", RemoteRelation::UpToDate)]),
            Health::InSync
        );
    }

    #[test]
    fn the_tooltip_has_a_title_a_line_per_remote_and_the_hint() {
        let lines = tooltip_lines(
            "feat",
            &[
                target("origin", RemoteRelation::UpToDate),
                target("gitlab", RemoteRelation::RemoteAhead(3)),
            ],
        );
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], m::tip_title("feat"));
        assert_eq!(lines[3], m::TIP_OPEN_HINT.get());
    }
}
