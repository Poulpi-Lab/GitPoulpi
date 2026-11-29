//! The pure part of the show intents (see the mcp-show-ui design
//! sections 5.1 and 5.2): what to do next about a commit that may not be
//! loaded yet, and which ref a name means. No terminal, no window state, so
//! it is unit-tested here; a frontend's window applies it (the TUI's
//! `event_loop/window/agent_show.rs` and `agent_look.rs`).
//!
//! Besides the Log paging ([`commit_step`]) it holds the two decisions every
//! frontend's reveal tick shares: whether a pending reveal may still run
//! ([`gate`]) and where a diff line is ([`line_step`]).

use std::time::Instant;

use gitpoulpi_app::diff::{row_of_line, DiffRow};
use gitpoulpi_app::refs_tree::{ref_full_name, RefRowKind, RefTreeRow};
use gitpoulpi_core::domain::{Oid, Ref, RefKind};

/// Past this many pages paged in for one intent, the commit is "older than
/// the first N commits loaded" (plan section 5.2).
pub const MAX_PAGES: u32 = 20;
/// ... or past this many commits held, whichever comes first.
pub const MAX_COMMITS: usize = 10_000;

/// Where a commit is, as far as the loaded Log can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// A row of the Log as drawn (the display index).
    Shown(usize),
    /// Loaded, but the soloed refs hide it: never unhidden for an agent.
    Filtered,
    /// Not among the loaded commits (yet).
    Missing,
}

/// What the window knows about the lazy Log.
#[derive(Debug, Clone, Copy)]
pub struct LogFacts {
    pub presence: Presence,
    /// Commits held.
    pub loaded: usize,
    /// Pages this intent already asked for.
    pub pages: u32,
    /// A page request is in flight.
    pub loading: bool,
    /// The lazy loader would ask for one more page now (lazy loading is on,
    /// history is not exhausted, the configured ceiling is not reached).
    pub can_page: bool,
}

/// The next step towards showing a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitStep {
    /// Select this display row.
    Select(usize),
    /// Loaded but hidden by the soloed refs: answer `Partial`.
    Hidden,
    /// A page is on its way.
    Wait,
    /// Ask for one more page.
    RequestPage,
    /// Give up: the text of the `NotFound`.
    GiveUp(String),
}

pub fn commit_step(f: &LogFacts) -> CommitStep {
    match f.presence {
        Presence::Shown(row) => CommitStep::Select(row),
        Presence::Filtered => CommitStep::Hidden,
        Presence::Missing if f.loading => CommitStep::Wait,
        Presence::Missing if f.pages >= MAX_PAGES || f.loaded >= MAX_COMMITS => {
            CommitStep::GiveUp(format!(
                "commit is older than the first {} commits loaded", // i18n-english
                f.loaded
            ))
        }
        Presence::Missing if !f.can_page => CommitStep::GiveUp(format!(
            "commit is not among the {} commits the Log holds", // i18n-english
            f.loaded
        )),
        Presence::Missing => CommitStep::RequestPage,
    }
}

/// Which kind of pending reveal is being ticked: it decides whether
/// giving up is a refusal or a `Partial` (the view already moved).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevealKind {
    /// `show commit` / `show ref`; `moved`: a ref row is already selected.
    Show { moved: bool },
    /// `show diff` / `show file`; `opened`: the view is already open.
    View { opened: bool },
    /// A `highlight` waiting for the whole-file rows: always `Partial`.
    Highlight,
}

/// Why a pending reveal stops before its next step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// The user pressed a key or clicked since it started: the user wins.
    UserTookOver,
    /// The current step's deadline passed.
    Timeout,
}

/// Whether a pending reveal runs its next step, or ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Proceed,
    /// End with `reason`; `partial`: answer `Partial` (else `Refused`).
    Stop {
        reason: StopReason,
        partial: bool,
    },
}

/// The check every reveal tick makes first: the user's input beats
/// everything, then the step deadline.
pub fn gate(input_since_start: bool, now: Instant, until: Instant, kind: RevealKind) -> Gate {
    let moved = match kind {
        RevealKind::Show { moved } => moved,
        RevealKind::View { opened } => opened,
        RevealKind::Highlight => true,
    };
    if input_since_start {
        // Only a highlight answers a takeover as `Partial`.
        return Gate::Stop {
            reason: StopReason::UserTookOver,
            partial: kind == RevealKind::Highlight,
        };
    }
    if now >= until {
        return Gate::Stop {
            reason: StopReason::Timeout,
            partial: moved,
        };
    }
    Gate::Proceed
}

/// What to do about a diff line an agent named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStep {
    /// Put the cursor on this row and scroll to it.
    Place(usize),
    /// Outside every hunk: switch to the whole-file layout once and wait.
    Widen,
    /// Outside every hunk and the layout was the agent's choice.
    NotInHunk,
    /// Not on that side of the whole file.
    NotInSide,
}

/// Finds `line` on `side` (`0` old, `1` new) among the drawn `rows`.
/// `hunks_only`: the diff shows only the hunks; `layout_chosen`: the intent
/// set the layout itself (`whole_file`), so it is never widened for it.
pub fn line_step(
    rows: &[DiffRow],
    side: usize,
    line: u32,
    hunks_only: bool,
    layout_chosen: bool,
) -> LineStep {
    match row_of_line(rows, side, line) {
        Some(row) => LineStep::Place(row),
        None if hunks_only && !layout_chosen => LineStep::Widen,
        None if hunks_only => LineStep::NotInHunk,
        None => LineStep::NotInSide,
    }
}

/// A ref a name stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefTarget {
    pub kind: RefRowKind,
    /// The name the sidebar's rows key on (`ref_full_name`): a branch or
    /// tag's bare name, a remote branch's `remote/name`.
    pub name: String,
    pub target: Oid,
}

/// Finds the ref called `wanted`: a full name (`refs/heads/x`,
/// `refs/remotes/origin/x`, `refs/tags/v1`) or a short one, tried as a local
/// branch, then a remote branch, then a tag.
pub fn find_ref(refs: &[Ref], wanted: &str) -> Option<RefTarget> {
    let (only, short) = if let Some(rest) = wanted.strip_prefix("refs/heads/") {
        (Some(RefRowKind::Local), rest)
    } else if let Some(rest) = wanted.strip_prefix("refs/remotes/") {
        (Some(RefRowKind::Remote), rest)
    } else if let Some(rest) = wanted.strip_prefix("refs/tags/") {
        (Some(RefRowKind::Tag), rest)
    } else {
        (None, wanted)
    };
    let kind_of = |r: &Ref| match r.kind {
        RefKind::LocalBranch { .. } => RefRowKind::Local,
        RefKind::RemoteBranch { .. } => RefRowKind::Remote,
        RefKind::Tag { .. } => RefRowKind::Tag,
    };
    [RefRowKind::Local, RefRowKind::Remote, RefRowKind::Tag]
        .into_iter()
        .filter(|k| only.is_none_or(|o| o == *k))
        .find_map(|kind| {
            refs.iter()
                .find(|r| kind_of(r) == kind && ref_full_name(r) == short)
                .map(|r| RefTarget {
                    kind,
                    name: short.to_string(),
                    target: r.target,
                })
        })
}

/// The collapse keys of the folders above the leaf `leaf` in `rows` (the
/// section's rows with nothing collapsed): what to open so the row shows.
pub fn folders_to_open(rows_all: &[RefTreeRow], leaf: &str) -> Vec<String> {
    let Some(at) = rows_all.iter().position(|r| r.leaf_name() == Some(leaf)) else {
        return Vec::new();
    };
    let mut depth = rows_all[at].depth();
    let mut out = Vec::new();
    for row in rows_all[..at].iter().rev() {
        if depth == 0 {
            break;
        }
        if let RefTreeRow::Folder { path, depth: d, .. } = row {
            if *d < depth {
                out.push(path.clone());
                depth = *d;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::refs_tree::ref_display_rows;
    use gitpoulpi_core::domain::RefVisibility;
    use std::collections::HashSet;

    fn facts(presence: Presence) -> LogFacts {
        LogFacts {
            presence,
            loaded: 100,
            pages: 0,
            loading: false,
            can_page: true,
        }
    }

    #[test]
    fn a_loaded_commit_is_selected_and_a_filtered_one_is_never_unhidden() {
        assert_eq!(
            commit_step(&facts(Presence::Shown(7))),
            CommitStep::Select(7)
        );
        assert_eq!(commit_step(&facts(Presence::Filtered)), CommitStep::Hidden);
    }

    #[test]
    fn a_missing_commit_pages_in_one_page_at_a_time() {
        assert_eq!(
            commit_step(&facts(Presence::Missing)),
            CommitStep::RequestPage
        );
        let waiting = LogFacts {
            loading: true,
            ..facts(Presence::Missing)
        };
        assert_eq!(commit_step(&waiting), CommitStep::Wait);
    }

    #[test]
    fn paging_stops_at_the_page_cap_the_commit_cap_and_the_end_of_history() {
        let capped = LogFacts {
            pages: MAX_PAGES,
            ..facts(Presence::Missing)
        };
        assert!(matches!(commit_step(&capped), CommitStep::GiveUp(m) if m.contains("older")));
        let big = LogFacts {
            loaded: MAX_COMMITS,
            ..facts(Presence::Missing)
        };
        assert!(matches!(commit_step(&big), CommitStep::GiveUp(_)));
        let end = LogFacts {
            can_page: false,
            ..facts(Presence::Missing)
        };
        assert!(matches!(commit_step(&end), CommitStep::GiveUp(_)));
        // A page in flight is waited for even at the end of the budget.
        let last = LogFacts {
            pages: MAX_PAGES,
            loading: true,
            ..facts(Presence::Missing)
        };
        assert_eq!(commit_step(&last), CommitStep::Wait);
    }

    #[test]
    fn the_user_beats_the_deadline_and_a_timeout_is_partial_only_once_moved() {
        let now = Instant::now();
        let later = now + std::time::Duration::from_secs(1);
        let show = RevealKind::Show { moved: false };
        assert_eq!(gate(false, now, later, show), Gate::Proceed);
        assert_eq!(
            gate(true, later, now, show),
            Gate::Stop {
                reason: StopReason::UserTookOver,
                partial: false
            }
        );
        assert_eq!(
            gate(false, later, now, show),
            Gate::Stop {
                reason: StopReason::Timeout,
                partial: false
            }
        );
        let opened = RevealKind::View { opened: true };
        assert_eq!(
            gate(false, later, now, opened),
            Gate::Stop {
                reason: StopReason::Timeout,
                partial: true
            }
        );
        assert_eq!(
            gate(true, now, later, RevealKind::Highlight),
            Gate::Stop {
                reason: StopReason::UserTookOver,
                partial: true
            }
        );
    }

    #[test]
    fn a_line_outside_the_hunks_widens_once_unless_the_layout_was_chosen() {
        let row = |n| DiffRow {
            numbers: [Some(n), Some(n)],
            ..Default::default()
        };
        let rows = vec![row(10), row(11)];
        assert_eq!(line_step(&rows, 1, 11, true, false), LineStep::Place(1));
        assert_eq!(line_step(&rows, 1, 50, true, false), LineStep::Widen);
        assert_eq!(line_step(&rows, 1, 50, true, true), LineStep::NotInHunk);
        assert_eq!(line_step(&rows, 0, 50, false, false), LineStep::NotInSide);
    }

    fn r(kind: RefKind, byte: u8) -> Ref {
        Ref {
            kind,
            target: Oid([byte; 20]),
            visibility: RefVisibility::Shown,
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn refs() -> Vec<Ref> {
        vec![
            r(
                RefKind::LocalBranch {
                    name: "main".into(),
                },
                1,
            ),
            r(
                RefKind::LocalBranch {
                    name: "feature/deep/x".into(),
                },
                2,
            ),
            r(
                RefKind::RemoteBranch {
                    remote: "origin".into(),
                    name: "main".into(),
                },
                3,
            ),
            r(RefKind::Tag { name: "v1".into() }, 4),
        ]
    }

    #[test]
    fn a_ref_is_found_by_full_or_short_name() {
        let refs = refs();
        let main = find_ref(&refs, "main").unwrap();
        assert_eq!((main.kind, main.target), (RefRowKind::Local, Oid([1; 20])));
        assert_eq!(
            find_ref(&refs, "refs/heads/feature/deep/x").unwrap().name,
            "feature/deep/x"
        );
        let remote = find_ref(&refs, "origin/main").unwrap();
        assert_eq!(
            (remote.kind, remote.target),
            (RefRowKind::Remote, Oid([3; 20]))
        );
        assert_eq!(
            find_ref(&refs, "refs/remotes/origin/main").unwrap().kind,
            RefRowKind::Remote
        );
        assert_eq!(find_ref(&refs, "v1").unwrap().kind, RefRowKind::Tag);
        assert!(find_ref(&refs, "refs/tags/main").is_none());
        assert!(find_ref(&refs, "nope").is_none());
    }

    #[test]
    fn the_folders_above_a_leaf_are_the_ones_to_open() {
        let names = vec!["feature/deep/x".to_string(), "main".to_string()];
        let rows = ref_display_rows(&names, RefRowKind::Local, true, &HashSet::new(), &[]);
        assert_eq!(
            folders_to_open(&rows, "feature/deep/x"),
            vec!["feature/deep".to_string(), "feature".to_string()]
        );
        assert!(folders_to_open(&rows, "main").is_empty());
        assert!(folders_to_open(&rows, "absent").is_empty());
    }
}
