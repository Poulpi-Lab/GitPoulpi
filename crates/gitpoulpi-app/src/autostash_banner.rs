//! The strip over the Log's top row while a repository has a pending
//! auto-stash: GitPoulpi stashed local changes to run an operation and has
//! not put them back (a conflicted pop, or a crash in between). Its text and
//! its buttons as plain data; each button has a palette command
//! (`AutoStashPop`, `AutoStashShow`, `AutoStashStartOver`, `AutoStashDrop`).

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoStashBannerButton {
    /// Open the merge editor (only while the pop left conflicts).
    Resolve,
    Pop,
    /// After a conflicted pop: keep the working tree, drop the stash.
    Finish,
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
}

fn reason_word(reason: OperationKind) -> &'static str {
    use gitpoulpi_i18n::msg::autostash as m;
    match reason {
        OperationKind::Checkout => m::REASON_CHECKOUT,
        OperationKind::Merge => m::REASON_MERGE,
        OperationKind::Rebase => m::REASON_REBASE,
        OperationKind::Pull => m::REASON_PULL,
        _ => m::REASON_OPERATION,
    }
    .get()
}

pub fn banner_text(pending: &PendingAutoStash) -> String {
    let word = reason_word(pending.reason);
    let id = pending.stash_id.0;
    match pending.state {
        PendingAutoStashState::Conflicted => {
            gitpoulpi_i18n::msg::autostash::banner_conflicted(word, id)
        }
        PendingAutoStashState::PopFailed => {
            let text = gitpoulpi_i18n::msg::autostash::banner_pop_failed(word, id);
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
        PendingAutoStashState::Applied => gitpoulpi_i18n::msg::autostash::banner_applied(word, id),
    }
}

/// The buttons in the order they are drawn, with their labels.
pub fn buttons(pending: &PendingAutoStash) -> Vec<(AutoStashBannerButton, &'static str)> {
    let conflicted = pending.state == PendingAutoStashState::Conflicted;
    let pop_label = if pending.state == PendingAutoStashState::PopFailed {
        gitpoulpi_i18n::msg::autostash::RETRY_POP.get()
    } else {
        gitpoulpi_i18n::msg::autostash::POP_NOW.get()
    };
    let mut list = vec![
        (AutoStashBannerButton::Pop, pop_label),
        (
            AutoStashBannerButton::Show,
            gitpoulpi_i18n::msg::autostash::SHOW_STASH.get(),
        ),
        (
            AutoStashBannerButton::StartOver,
            gitpoulpi_i18n::msg::autostash::START_OVER.get(),
        ),
        (
            AutoStashBannerButton::Drop,
            gitpoulpi_i18n::msg::autostash::DROP.get(),
        ),
    ];
    if conflicted {
        // Pop stays: after a reset to where the stash applies cleanly it is
        // the way to start over.
        list.insert(
            0,
            (
                AutoStashBannerButton::Finish,
                gitpoulpi_i18n::msg::autostash::FINISH.get(),
            ),
        );
        list.insert(
            0,
            (
                AutoStashBannerButton::Resolve,
                gitpoulpi_i18n::msg::merge::BANNER_RESOLVE.get(),
            ),
        );
    }
    list
}

#[cfg(test)]
mod tests {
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
        }
    }

    #[test]
    fn the_text_says_what_happened_and_where_the_changes_are() {
        let t = banner_text(&pending(PendingAutoStashState::Conflicted));
        assert!(t.contains("pull") && t.contains("stash@{0}") && t.contains("conflicted"));
        let t = banner_text(&pending(PendingAutoStashState::Applied));
        assert!(t.contains("not restored"));
    }

    #[test]
    fn a_failed_pop_says_nothing_was_restored_with_git_s_reason_and_offers_a_retry() {
        let mut p = pending(PendingAutoStashState::PopFailed);
        p.error = Some("u.txt already exists, no checkout\nsecond line".into());
        let t = banner_text(&p);
        assert!(t.contains("failed") && t.contains("stash@{0}"), "{t}");
        assert!(
            t.contains("u.txt already exists") && !t.contains("second line"),
            "{t}"
        );
        let labels: Vec<_> = buttons(&p).into_iter().map(|(_, l)| l).collect();
        assert!(labels.contains(&"Retry pop") && !labels.contains(&"Pop now"));
    }

    #[test]
    fn a_conflicted_pop_offers_six_buttons_and_only_drop_is_danger() {
        let list = buttons(&pending(PendingAutoStashState::Conflicted));
        let labels: Vec<_> = list.iter().map(|(_, l)| *l).collect();
        assert_eq!(
            labels,
            [
                "Resolve conflicts...",
                "Keep result",
                "Pop now",
                "Show stash",
                "Start over",
                "Drop"
            ]
        );
        let danger: Vec<_> = list.iter().filter(|(b, _)| b.is_danger()).collect();
        assert_eq!(danger.len(), 1);
        assert_eq!(buttons(&pending(PendingAutoStashState::Applied)).len(), 4);
    }
}
