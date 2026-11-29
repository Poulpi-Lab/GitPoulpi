//! The strip drawn over the Log's top row while a repository has a pending
//! auto-stash: GitPoulpi stashed local changes to run an operation and has
//! not put them back (a conflicted pop, or a crash in between). "Pop now",
//! "Show stash", "Start over" and "Drop" are its buttons; each has a
//! palette command (`AutoStashPop`, `AutoStashShow`, `AutoStashStartOver`,
//! `AutoStashDrop`).
//!
//! The record lives in the repo's `repo-state.toml`, written by the daemon;
//! the window reads it at open and again on `Event::PendingAutoStashChanged`
//! (see `Activity::mark_pending_auto_stash_changed`).

use gitpoulpi_session::{PendingAutoStash, RepoState};

use super::*;

pub(crate) use gitpoulpi_app::autostash_banner::{banner_text, AutoStashBannerButton};

/// The pending auto-stash record of the repository at `repo_root`, if any.
pub(crate) fn load(repo_root: &std::path::Path) -> Option<PendingAutoStash> {
    RepoState::load(&crate::remotes_ui::repo_state_path(repo_root))
        .ok()
        .and_then(|s| s.pending_auto_stash)
}

pub(crate) fn render(
    frame: &mut Frame,
    area: Rect,
    pending: &PendingAutoStash,
    hovered: Option<AutoStashBannerButton>,
) -> Vec<(Rect, AutoStashBannerButton)> {
    let list = gitpoulpi_app::autostash_banner::buttons(pending);
    let strip: Vec<crate::operation_banner::StripButton<'_>> = list
        .iter()
        .map(|(b, label)| crate::operation_banner::StripButton {
            label,
            danger: b.is_danger(),
            hovered: hovered == Some(*b),
            disabled: false,
        })
        .collect();
    crate::operation_banner::paint_strip(frame, area, &[banner_text(pending)], &strip)
        .into_iter()
        .map(|(rect, i)| (rect, list[i].0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{OperationKind, StashId};
    use gitpoulpi_session::PendingAutoStashState;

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
    fn a_failed_pop_offers_a_retry_button() {
        let mut p = pending(PendingAutoStashState::PopFailed);
        p.error = Some("x".into());
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let mut terminal = Terminal::new(TestBackend::new(200, 2)).unwrap();
        terminal
            .draw(|frame| {
                render(frame, frame.area(), &p, None);
            })
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("Retry pop") && !text.contains("Pop now"));
    }

    #[test]
    fn render_draws_all_three_buttons_with_hit_rects() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let mut terminal = Terminal::new(TestBackend::new(120, 2)).unwrap();
        let p = pending(PendingAutoStashState::Conflicted);
        let mut hits = Vec::new();
        terminal
            .draw(|frame| hits = render(frame, frame.area(), &p, None))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        for label in [
            "Resolve conflicts",
            "Keep result",
            "Pop now",
            "Show stash",
            "Start over",
            "Drop",
        ] {
            assert!(text.contains(label), "{label} missing");
        }
        assert_eq!(hits.len(), 6);
    }
}
