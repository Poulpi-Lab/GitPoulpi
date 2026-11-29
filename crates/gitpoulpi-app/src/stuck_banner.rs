//! The two strips of the "stuck states" slice: a `git am` stopped on a patch
//! (Resolve / Continue / Skip / Abort), and a stale `.git/index.lock` that
//! makes every write fail (Remove). What each strip says and which buttons it
//! offers, as plain data; a frontend paints them. Each button has a palette
//! twin (`PaletteCommand::AmContinue` ...).

use gitpoulpi_core::domain::{IndexLock, OperationState};
use gitpoulpi_i18n::msg::stuck_states as tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckBannerButton {
    /// Open the merge editor on the first conflicted file of the patch.
    AmResolve,
    AmContinue,
    AmSkip,
    AmAbort,
    /// Delete the stale `index.lock` (asks first).
    RemoveLock,
}

impl StuckBannerButton {
    /// Drawn as a destructive button.
    pub fn is_danger(self) -> bool {
        matches!(self, Self::AmAbort | Self::RemoveLock)
    }
}

/// The `git am` banner's text.
pub fn am_text(state: &OperationState) -> String {
    match state {
        OperationState::Am { step, total } => tr::am_banner(*step, *total),
        _ => String::new(),
    }
}

/// The stale-lock banner's text.
pub fn lock_text(lock: &IndexLock) -> String {
    tr::lock_banner(lock.age_secs)
}

/// The `git am` strip's buttons with their labels; `conflicts` > 0 adds
/// Resolve in front.
pub fn am_buttons(conflicts: usize) -> Vec<(StuckBannerButton, &'static str)> {
    let mut list = vec![
        (
            StuckBannerButton::AmContinue,
            gitpoulpi_i18n::msg::merge::BANNER_CONTINUE.get(),
        ),
        (
            StuckBannerButton::AmSkip,
            gitpoulpi_i18n::msg::rebase_banner::SKIP.get(),
        ),
        (
            StuckBannerButton::AmAbort,
            gitpoulpi_i18n::msg::merge::BANNER_ABORT.get(),
        ),
    ];
    if conflicts > 0 {
        list.insert(
            0,
            (
                StuckBannerButton::AmResolve,
                gitpoulpi_i18n::msg::merge::BANNER_RESOLVE.get(),
            ),
        );
    }
    list
}

/// The stale-lock strip's buttons: only offered once the lock is stale.
pub fn lock_buttons() -> Vec<(StuckBannerButton, &'static str)> {
    vec![(StuckBannerButton::RemoveLock, tr::LOCK_REMOVE.get())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock() -> IndexLock {
        IndexLock {
            path: ".git/index.lock".into(),
            age_secs: 42,
            stale: true,
        }
    }

    #[test]
    fn the_am_text_names_the_patch_and_the_count() {
        let text = am_text(&OperationState::Am { step: 2, total: 3 });
        assert!(text.contains("git am") && text.contains("2") && text.contains("3"));
    }

    #[test]
    fn the_lock_text_says_how_old_it_is() {
        assert!(lock_text(&lock()).contains("42"));
    }

    #[test]
    fn the_button_sets_and_the_danger_ones() {
        let ids =
            |l: Vec<(StuckBannerButton, &str)>| l.into_iter().map(|(b, _)| b).collect::<Vec<_>>();
        assert_eq!(
            ids(am_buttons(0)),
            [
                StuckBannerButton::AmContinue,
                StuckBannerButton::AmSkip,
                StuckBannerButton::AmAbort
            ]
        );
        assert_eq!(ids(am_buttons(2))[0], StuckBannerButton::AmResolve);
        assert_eq!(ids(lock_buttons()), [StuckBannerButton::RemoveLock]);
        assert!(StuckBannerButton::AmAbort.is_danger());
        assert!(StuckBannerButton::RemoveLock.is_danger());
        assert!(!StuckBannerButton::AmSkip.is_danger());
    }
}
