//! The strip over the Log's top row while a repository has a pending
//! auto-stash: GitPoulpi stashed local changes to run an operation and has
//! not put them back (a conflicted pop, or a crash in between). Its text and
//! its buttons as plain data; each button has a palette command
//! (`AutoStashPop`, `AutoStashFinish`, `AutoStashKeep`, `AutoStashShow`,
//! `AutoStashStartOver`, `AutoStashDrop`, `AutoStashAiResolve`, and
//! `OpenMergeEditor` for Resolve).
//!
//! The record says what the daemon last did; the banner says what is true
//! *now*, so it is a function of the record **and** the working tree
//! ([`Situation::of`]). The trap this closes: a conflicted pop whose files
//! were then discarded or reset kept saying "putting them back conflicted"
//! and offered "Keep result" (which drops the stash), while the stash had
//! become the only copy of the changes.

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoStashBannerButton {
    /// Open the merge editor (only while the pop left conflicts).
    Resolve,
    /// Open the merge editor and ask the AI for a resolution (AI on, and
    /// conflicts left).
    AiResolve,
    Pop,
    /// After a conflicted pop whose conflicts are resolved: keep the working
    /// tree, drop the stash (a copy now).
    Finish,
    /// Stop putting it back: the stash stays in the list as an ordinary
    /// stash, a partial apply leaves the working tree (backed up).
    Keep,
    Show,
    Drop,
    /// Discard the stash's files' changes, undo the operation, pop again.
    StartOver,
}

impl AutoStashBannerButton {
    /// Drawn as a destructive button.
    pub fn is_danger(self) -> bool {
        self == Self::Drop
    }

    /// The hover text: exactly what the button does to the changes and to
    /// the stash.
    pub fn tooltip(self) -> &'static str {
        use gitpoulpi_i18n::msg::autostash as m;
        match self {
            Self::Resolve => m::TIP_RESOLVE,
            Self::AiResolve => m::TIP_AI_RESOLVE,
            Self::Pop => m::TIP_POP,
            Self::Finish => m::TIP_FINISH,
            Self::Keep => m::TIP_KEEP,
            Self::Show => m::TIP_SHOW,
            Self::Drop => m::TIP_DROP,
            Self::StartOver => m::TIP_START_OVER,
        }
        .get()
    }
}

/// What is true now, from the record and the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situation {
    /// Stashed and not put back yet (a crash in between, or waiting for the
    /// merge or rebase it was made for to end).
    NotRestored,
    /// Putting it back failed and applied nothing: the stash is the only copy.
    PopFailed,
    /// Put back with conflicts; this many files are still conflicted.
    Conflicts(usize),
    /// Put back with conflicts, all resolved: the working tree holds the
    /// result, the stash is a copy.
    Resolved,
    /// Put back with conflicts, then the stash's files were discarded or
    /// reset: the working tree no longer holds the changes, the stash is
    /// their only copy again.
    Discarded,
}

impl Situation {
    /// `conflicts`: the unmerged files now. `changed`: the paths with a change
    /// in the index or the working tree now (repo-relative, `/`-separated).
    ///
    /// A conflicted pop with no conflict left is `Resolved` when one of the
    /// stash's paths still has a change, `Discarded` when none has. A record
    /// that does not know its paths yet (written by an older build; the
    /// daemon fills them in at the next refresh) counts any change.
    pub fn of<'a>(
        pending: &PendingAutoStash,
        conflicts: usize,
        mut changed: impl Iterator<Item = &'a str>,
    ) -> Self {
        match pending.state {
            PendingAutoStashState::Applied => Self::NotRestored,
            PendingAutoStashState::PopFailed => Self::PopFailed,
            PendingAutoStashState::Conflicted if conflicts > 0 => Self::Conflicts(conflicts),
            PendingAutoStashState::Conflicted => {
                let held = if pending.paths.is_empty() {
                    changed.next().is_some()
                } else {
                    changed.any(|p| pending.covers(p))
                };
                if held {
                    Self::Resolved
                } else {
                    Self::Discarded
                }
            }
        }
    }

    /// The working tree holds (part of) the stash's changes: keeping it as
    /// a stash takes them out of the tree, so it asks first.
    pub fn tree_holds_changes(self) -> bool {
        matches!(self, Self::Conflicts(_) | Self::Resolved)
    }
}

fn reason_word(reason: OperationKind) -> &'static str {
    use gitpoulpi_i18n::msg::autostash as m;
    match reason {
        // A branch created (or fetched) and checked out is a checkout too.
        OperationKind::Checkout
        | OperationKind::BranchCreate
        | OperationKind::BranchCreateTracking
        | OperationKind::FetchRefAsBranch
        | OperationKind::FastForward => m::REASON_CHECKOUT,
        OperationKind::Merge => m::REASON_MERGE,
        OperationKind::Rebase | OperationKind::RebaseInteractive => m::REASON_REBASE,
        OperationKind::Pull => m::REASON_PULL,
        _ => m::REASON_OPERATION,
    }
    .get()
}

pub fn banner_text(pending: &PendingAutoStash, situation: Situation) -> String {
    use gitpoulpi_i18n::msg::autostash as m;
    let word = reason_word(pending.reason);
    let id = pending.stash_id.0;
    match situation {
        Situation::Conflicts(_) => m::banner_conflicted(word, id),
        Situation::Resolved => m::banner_resolved(word, id),
        Situation::Discarded => m::banner_discarded(word, id),
        Situation::PopFailed => {
            let text = m::banner_pop_failed(word, id);
            match pending
                .error
                .as_deref()
                .map(str::trim)
                .filter(|e| !e.is_empty())
            {
                // git's own words, first line only: the strip is one row.
                Some(reason) => format!("{text} ({})", reason.lines().next().unwrap_or(reason)),
                None => text,
            }
        }
        Situation::NotRestored => m::banner_applied(word, id),
    }
}

/// The buttons in the order they are drawn, with their labels. `ai`: the AI
/// is on (Resolve with AI is offered only then).
pub fn buttons(situation: Situation, ai: bool) -> Vec<(AutoStashBannerButton, String)> {
    use gitpoulpi_i18n::msg::autostash as m;
    use AutoStashBannerButton as B;
    let mut list: Vec<(B, String)> = Vec::new();
    match situation {
        Situation::Conflicts(_) => {
            list.push((
                B::Resolve,
                gitpoulpi_i18n::msg::merge::BANNER_RESOLVE.get().into(),
            ));
            if ai {
                list.push((
                    B::AiResolve,
                    format!("{} {}", crate::palette::AI_SPARK, m::AI_RESOLVE.get()),
                ));
            }
        }
        Situation::Resolved => list.push((B::Finish, m::FINISH.get().into())),
        Situation::Discarded => list.push((B::Pop, m::POP_AGAIN.get().into())),
        Situation::PopFailed => list.push((B::Pop, m::RETRY_POP.get().into())),
        Situation::NotRestored => list.push((B::Pop, m::POP_NOW.get().into())),
    }
    list.push((B::Keep, m::KEEP.get().into()));
    list.push((B::Show, m::SHOW_STASH.get().into()));
    list.push((B::StartOver, m::START_OVER.get().into()));
    list.push((B::Drop, m::DROP.get().into()));
    list
}

/// How much a button matters when the strip is too narrow for all of them
/// (0 = the last to fold into the `⋯`): the way forward first, then the
/// stash-keeping way out, then Delete (destructive, but the one a user
/// looks for at the end), then the rest.
pub fn priority(button: AutoStashBannerButton) -> u8 {
    use AutoStashBannerButton as B;
    match button {
        B::Resolve | B::Finish | B::Pop => 0,
        B::Keep => 1,
        B::Drop => 2,
        B::AiResolve => 3,
        B::Show => 4,
        B::StartOver => 5,
    }
}

/// The status line of the auto-stash question (`general.auto_stash = ask`),
/// the same words in every frontend. A stash pop or apply says in which
/// order the stashes go: the local changes become a new `stash@{0}` of
/// their own, the chosen stash is applied, then the local changes come back
/// on top. `operation` is the daemon's fixed vocabulary
/// (`autostash::operation_word`).
pub fn question_line(operation: &str) -> String {
    use gitpoulpi_i18n::msg::remotes as m;
    const STASH_OPS: [&str; 2] = ["stash pop", "stash apply"]; // i18n-english
    if STASH_OPS.contains(&operation) {
        m::autostash_stash_order(operation)
    } else {
        m::autostash_message(operation)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_question_line_says_the_stash_order_only_for_a_stash_pop_or_apply() {
        use gitpoulpi_i18n::msg::remotes as m;
        for op in ["stash pop", "stash apply"] {
            assert_eq!(super::question_line(op), m::autostash_stash_order(op));
        }
        for op in ["revert", "cherry-pick", "checkout"] {
            assert_eq!(super::question_line(op), m::autostash_message(op));
        }
    }

    use super::*;
    use gitpoulpi_core::domain::StashId;

    fn pending(state: PendingAutoStashState) -> PendingAutoStash {
        PendingAutoStash {
            stash_id: StashId(0),
            stash_commit: None,
            reason: OperationKind::Pull,
            created_at: 0,
            state,
            error: None,
            after_operation: false,
            paths: vec!["a.txt".into(), "dir".into()],
        }
    }

    fn of(p: &PendingAutoStash, conflicts: usize, changed: &[&str]) -> Situation {
        Situation::of(p, conflicts, changed.iter().copied())
    }

    #[test]
    fn the_text_says_what_happened_and_where_the_changes_are() {
        let p = pending(PendingAutoStashState::Conflicted);
        let t = banner_text(&p, Situation::Conflicts(1));
        assert!(t.contains("pull") && t.contains("stash@{0}") && t.contains("conflicted"));
        let t = banner_text(
            &pending(PendingAutoStashState::Applied),
            Situation::NotRestored,
        );
        assert!(t.contains("not restored"));
        let t = banner_text(&p, Situation::Discarded);
        assert!(
            t.contains("no longer in the working tree") && t.contains("only in stash@{0}"),
            "{t}"
        );
        let t = banner_text(&p, Situation::Resolved);
        assert!(t.contains("resolved") && t.contains("stash@{0}"), "{t}");
    }

    /// The stuck state: a conflicted pop, then everything discarded. The
    /// banner must say the stash is the only copy again and must not offer
    /// "keep the result" (it drops the stash).
    #[test]
    fn a_conflicted_pop_whose_files_were_discarded_is_discarded_not_conflicted() {
        let p = pending(PendingAutoStashState::Conflicted);
        assert_eq!(of(&p, 2, &["a.txt"]), Situation::Conflicts(2));
        assert_eq!(of(&p, 0, &["a.txt"]), Situation::Resolved);
        assert_eq!(of(&p, 0, &["dir/x.txt"]), Situation::Resolved);
        // Other files the user changed do not hold the stash's changes.
        assert_eq!(of(&p, 0, &["other.txt", "dirt/x"]), Situation::Discarded);
        assert_eq!(of(&p, 0, &[]), Situation::Discarded);
        let kinds: Vec<_> = buttons(Situation::Discarded, true)
            .into_iter()
            .map(|(b, _)| b)
            .collect();
        assert!(!kinds.contains(&AutoStashBannerButton::Finish));
        assert!(kinds.contains(&AutoStashBannerButton::Keep));
        assert!(kinds.contains(&AutoStashBannerButton::Pop));
        // Paths unknown (an old record): any change counts.
        let mut old = pending(PendingAutoStashState::Conflicted);
        old.paths.clear();
        assert_eq!(of(&old, 0, &["other.txt"]), Situation::Resolved);
        assert_eq!(of(&old, 0, &[]), Situation::Discarded);
    }

    #[test]
    fn a_failed_pop_says_nothing_was_restored_with_git_s_reason_and_offers_a_retry() {
        let mut p = pending(PendingAutoStashState::PopFailed);
        p.error = Some("u.txt already exists, no checkout\nsecond line".into());
        let s = of(&p, 0, &[]);
        assert_eq!(s, Situation::PopFailed);
        let t = banner_text(&p, s);
        assert!(t.contains("failed") && t.contains("stash@{0}"), "{t}");
        assert!(
            t.contains("u.txt already exists") && !t.contains("second line"),
            "{t}"
        );
        let labels: Vec<_> = buttons(s, false).into_iter().map(|(_, l)| l).collect();
        assert!(labels.contains(&"Retry apply".to_string()));
        assert!(!labels.contains(&"Apply stash".to_string()));
    }

    #[test]
    fn each_situation_offers_its_way_forward_and_only_delete_is_danger() {
        let labels =
            |s, ai| -> Vec<String> { buttons(s, ai).into_iter().map(|(_, l)| l).collect() };
        assert_eq!(
            labels(Situation::Conflicts(1), false),
            [
                "Resolve conflicts...",
                "Keep as stash",
                "View stash",
                "Undo and re-apply",
                "Delete stash"
            ]
        );
        assert_eq!(
            labels(Situation::Conflicts(1), true)[1],
            "\u{2726} Resolve with AI"
        );
        assert_eq!(
            labels(Situation::Resolved, true)[0],
            "Keep changes, delete stash"
        );
        assert_eq!(labels(Situation::Discarded, true)[0], "Apply stash again");
        assert_eq!(labels(Situation::NotRestored, true)[0], "Apply stash");
        for s in [
            Situation::Conflicts(1),
            Situation::Resolved,
            Situation::Discarded,
            Situation::PopFailed,
            Situation::NotRestored,
        ] {
            let list = buttons(s, true);
            assert_eq!(list.iter().filter(|(b, _)| b.is_danger()).count(), 1);
            // Resolve with AI only while conflicts are left.
            assert_eq!(
                list.iter()
                    .any(|(b, _)| *b == AutoStashBannerButton::AiResolve),
                matches!(s, Situation::Conflicts(_))
            );
            for (b, _) in &list {
                assert!(!b.tooltip().is_empty());
            }
        }
    }
}
