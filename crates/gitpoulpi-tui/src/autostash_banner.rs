//! The strip drawn over the Log's top row while a repository has a pending
//! auto-stash: GitPoulpi stashed local changes to run an operation and has
//! not put them back (a conflicted pop, or a crash in between). Its text and
//! buttons follow what is true now (`Situation`: the record and the working
//! tree), and each button has a palette command (`AutoStashPop`,
//! `AutoStashFinish`, `AutoStashKeep`, `AutoStashShow`, `AutoStashStartOver`,
//! `AutoStashDrop`, `AutoStashAiResolve`; Resolve is `OpenMergeEditor`). A
//! strip too narrow for every button folds the rest into a `⋯`.
//!
//! The record lives in the repo's `repo-state.toml`, written by the daemon;
//! the window reads it at open and again on `Event::PendingAutoStashChanged`
//! (see `Activity::mark_pending_auto_stash_changed`).

use gitpoulpi_core::domain::WorkingTree;
use gitpoulpi_session::{PendingAutoStash, RepoState};

use super::*;

pub(crate) use gitpoulpi_app::autostash_banner::{banner_text, AutoStashBannerButton, Situation};

/// The pending auto-stash record of the repository at `repo_root`, if any.
pub(crate) fn load(repo_root: &std::path::Path) -> Option<PendingAutoStash> {
    RepoState::load(&crate::remotes_ui::repo_state_path(repo_root))
        .ok()
        .and_then(|s| s.pending_auto_stash)
}

/// What is true now, from the record, the conflicted files and the status.
/// While the status has not loaded, a conflicted record stays "conflicted".
pub(crate) fn situation(
    pending: &PendingAutoStash,
    conflicts: usize,
    status: &gitpoulpi_core::Result<WorkingTree>,
) -> Situation {
    match status {
        Ok(tree) => {
            let changed: Vec<String> = tree
                .files
                .iter()
                .filter(|f| f.index.is_some() || f.worktree.is_some())
                .map(|f| f.path.to_string_lossy().replace('\\', "/"))
                .collect();
            Situation::of(pending, conflicts, changed.iter().map(String::as_str))
        }
        Err(_) => match pending.state {
            gitpoulpi_session::PendingAutoStashState::Conflicted => Situation::Conflicts(conflicts),
            _ => Situation::of(pending, conflicts, std::iter::empty()),
        },
    }
}

/// What a frame of the strip drew: the buttons' rects, and the `⋯` with the
/// buttons it holds.
pub(crate) struct Drawn {
    pub hits: Vec<(Rect, AutoStashBannerButton)>,
    pub more: Option<(Rect, Vec<AutoStashBannerButton>)>,
}

pub(crate) fn render(
    frame: &mut Frame,
    area: Rect,
    pending: &PendingAutoStash,
    situation: Situation,
    ai: bool,
    hovered: Option<&HitTarget>,
) -> Drawn {
    let list = gitpoulpi_app::autostash_banner::buttons(situation, ai);
    let strip: Vec<crate::operation_banner::StripButton<'_>> = list
        .iter()
        .map(|(b, label)| crate::operation_banner::StripButton {
            label,
            danger: b.is_danger(),
            hovered: hovered == Some(&HitTarget::AutoStashBanner(*b)),
            disabled: false,
        })
        .collect();
    let priority: Vec<u8> = list
        .iter()
        .map(|(b, _)| gitpoulpi_app::autostash_banner::priority(*b))
        .collect();
    let more_hovered = hovered == Some(&HitTarget::BarOverflow(OverflowBar::AutoStashBanner));
    let folded = crate::operation_banner::paint_strip_folding(
        frame,
        area,
        &[banner_text(pending, situation)],
        &strip,
        &priority,
        more_hovered,
    );
    Drawn {
        hits: folded
            .hits
            .into_iter()
            .map(|(rect, i)| (rect, list[i].0))
            .collect(),
        more: folded
            .more
            .map(|(rect, hidden)| (rect, hidden.into_iter().map(|i| list[i].0).collect())),
    }
}

/// The `⋯` menu's row text for a folded button: its label as the strip
/// draws it in the common case.
pub(crate) fn overflow_label(button: AutoStashBannerButton) -> String {
    use gitpoulpi_i18n::msg::autostash as m;
    use AutoStashBannerButton as B;
    match button {
        B::Resolve => gitpoulpi_i18n::msg::merge::BANNER_RESOLVE.get().into(),
        B::AiResolve => format!(
            "{} {}",
            gitpoulpi_app::palette::AI_SPARK,
            m::AI_RESOLVE.get()
        ),
        B::Pop => m::POP_NOW.get().into(),
        B::Finish => m::FINISH.get().into(),
        B::Keep => m::KEEP.get().into(),
        B::Show => m::SHOW_STASH.get().into(),
        B::Drop => m::DROP.get().into(),
        B::StartOver => m::START_OVER.get().into(),
    }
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
            paths: Vec::new(),
        }
    }

    fn draw(width: u16, p: &PendingAutoStash, s: Situation, ai: bool) -> (String, Drawn) {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
        let mut drawn = None;
        terminal
            .draw(|frame| drawn = Some(render(frame, frame.area(), p, s, ai, None)))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        (text, drawn.unwrap())
    }

    #[test]
    fn a_failed_pop_offers_a_retry_button() {
        let mut p = pending(PendingAutoStashState::PopFailed);
        p.error = Some("x".into());
        let (text, _) = draw(200, &p, Situation::PopFailed, false);
        assert!(text.contains("Retry apply") && !text.contains("Apply stash "));
    }

    #[test]
    fn render_draws_every_button_with_hit_rects_when_wide() {
        let p = pending(PendingAutoStashState::Conflicted);
        let (text, drawn) = draw(260, &p, Situation::Conflicts(1), true);
        for label in [
            "Resolve conflicts",
            "Resolve with AI",
            "Keep as stash",
            "View stash",
            "Undo and re-apply",
            "Delete stash",
        ] {
            assert!(text.contains(label), "{label} missing: {text}");
        }
        assert_eq!(drawn.hits.len(), 6);
        assert!(drawn.more.is_none());
    }

    /// A narrow strip loses no button: what does not fit is in the `⋯`, and
    /// the way forward, Keep as stash and Delete stay on the row longest.
    #[test]
    fn a_narrow_strip_folds_buttons_into_the_more_menu() {
        let p = pending(PendingAutoStashState::Conflicted);
        let all = gitpoulpi_app::autostash_banner::buttons(Situation::Conflicts(1), true);
        for width in [60u16, 80, 100, 140, 160] {
            let (text, drawn) = draw(width, &p, Situation::Conflicts(1), true);
            let (_, hidden) = drawn.more.clone().expect("a narrow strip folds");
            let mut seen: Vec<AutoStashBannerButton> =
                drawn.hits.iter().map(|(_, b)| *b).chain(hidden).collect();
            seen.sort_by_key(|b| all.iter().position(|(a, _)| a == b));
            let expected: Vec<_> = all.iter().map(|(b, _)| *b).collect();
            assert_eq!(seen, expected, "{width}");
            assert!(text.contains('\u{22EF}'), "{width}: {text}");
            if width >= 140 {
                for b in [
                    AutoStashBannerButton::Resolve,
                    AutoStashBannerButton::Keep,
                    AutoStashBannerButton::Drop,
                ] {
                    assert!(drawn.hits.iter().any(|(_, h)| *h == b), "{width}: {b:?}");
                }
            }
        }
    }
}
