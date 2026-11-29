//! The two strips of the "stuck states" slice (plan `stuck-states.md`, S8):
//! a `git am` stopped on a patch (Resolve / Continue / Skip / Abort), and a
//! stale `.git/index.lock` that makes every write fail (Remove). Same
//! painter and the same hit-test path as `rebase_banner`. The texts and the
//! button sets live in `gitpoulpi_app::stuck_banner`; this paints them.

use gitpoulpi_core::domain::{IndexLock, OperationState};

use super::*;

pub(crate) use gitpoulpi_app::stuck_banner::{am_text, lock_text, StuckBannerButton};

/// The `git am` strip; `conflicts` > 0 adds Resolve in front.
pub(crate) fn render_am(
    frame: &mut Frame,
    area: Rect,
    state: &OperationState,
    conflicts: usize,
    hovered: Option<StuckBannerButton>,
) -> Vec<(Rect, StuckBannerButton)> {
    let list = gitpoulpi_app::stuck_banner::am_buttons(conflicts);
    paint(frame, area, am_text(state), list, hovered)
}

/// The stale-lock strip: only offered once the lock is stale.
pub(crate) fn render_lock(
    frame: &mut Frame,
    area: Rect,
    lock: &IndexLock,
    hovered: Option<StuckBannerButton>,
) -> Vec<(Rect, StuckBannerButton)> {
    let list = gitpoulpi_app::stuck_banner::lock_buttons();
    paint(frame, area, lock_text(lock), list, hovered)
}

fn paint(
    frame: &mut Frame,
    area: Rect,
    text: String,
    list: Vec<(StuckBannerButton, &'static str)>,
    hovered: Option<StuckBannerButton>,
) -> Vec<(Rect, StuckBannerButton)> {
    let strip: Vec<crate::operation_banner::StripButton<'_>> = list
        .iter()
        .map(|(b, label)| crate::operation_banner::StripButton {
            label,
            danger: b.is_danger(),
            hovered: hovered == Some(*b),
            disabled: false,
        })
        .collect();
    crate::operation_banner::paint_strip(frame, area, &[text], &strip)
        .into_iter()
        .map(|(rect, i)| (rect, list[i].0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn am() -> OperationState {
        OperationState::Am { step: 2, total: 3 }
    }

    fn lock() -> IndexLock {
        IndexLock {
            path: ".git/index.lock".into(),
            age_secs: 42,
            stale: true,
        }
    }

    #[test]
    fn the_am_strip_draws_continue_skip_abort_and_resolve_on_conflicts() {
        let hits = |conflicts| {
            let mut terminal = Terminal::new(TestBackend::new(110, 2)).unwrap();
            let mut hits = Vec::new();
            terminal
                .draw(|f| hits = render_am(f, f.area(), &am(), conflicts, None))
                .unwrap();
            hits.into_iter().map(|(_, b)| b).collect::<Vec<_>>()
        };
        assert_eq!(
            hits(0),
            [
                StuckBannerButton::AmContinue,
                StuckBannerButton::AmSkip,
                StuckBannerButton::AmAbort
            ]
        );
        assert_eq!(hits(2)[0], StuckBannerButton::AmResolve);
    }

    #[test]
    fn the_lock_strip_draws_one_remove_button_and_it_lights_on_hover() {
        let paint = |hovered| {
            let mut terminal = Terminal::new(TestBackend::new(110, 2)).unwrap();
            let mut hits = Vec::new();
            terminal
                .draw(|f| hits = render_lock(f, f.area(), &lock(), hovered))
                .unwrap();
            assert_eq!(hits.len(), 1);
            terminal.backend().buffer()[(hits[0].0.x, hits[0].0.y)].bg
        };
        assert_ne!(paint(None), th().ui.button_hover);
        assert_eq!(
            paint(Some(StuckBannerButton::RemoveLock)),
            th().ui.button_hover
        );
    }
}
