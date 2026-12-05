//! `ui.pr_terminology`: "Pull Request" or "Merge Request" in every label, as the terminal UI's
//! `terminology`. The setting comes from the settings store ([`install`]), the linked host from the
//! active repository's hosting state ([`set_host`]); every change is mirrored into the catalogs' host
//! terms (`gitpoulpi_i18n::set_merge_terms`), and [`tr`] rewrites the English literals not in a catalog
//! yet (Settings labels and help).

use std::borrow::Cow;
use std::cell::Cell;

use gitpoulpi_config::PrTerminology;

thread_local! {
    /// The setting and whether the linked provider is GitLab. The UI thread is the only writer.
    static STATE: Cell<(PrTerminology, bool)> = const { Cell::new((PrTerminology::Auto, false)) };
}

fn publish() {
    gitpoulpi_i18n::set_merge_terms(is_merge());
}

/// The setting changed (start-up, Settings, the file edited outside).
pub fn install(setting: PrTerminology) {
    STATE.with(|s| s.set((setting, s.get().1)));
    publish();
}

/// The active repository's linked provider is GitLab (`auto` then says "Merge Request"). Returns whether
/// the effective term changed, so the caller repaints.
pub fn set_host(gitlab: bool) -> bool {
    let before = is_merge();
    STATE.with(|s| s.set((s.get().0, gitlab)));
    let changed = before != is_merge();
    if changed {
        publish();
    }
    changed
}

/// Whether the effective term is "merge request".
pub fn is_merge() -> bool {
    let (setting, gitlab) = STATE.with(Cell::get);
    gitpoulpi_app::terminology::is_merge(setting, gitlab)
}

/// Rewrites every "pull request" in `text` to the effective term.
pub fn tr(text: &str) -> Cow<'_, str> {
    gitpoulpi_app::terminology::rewrite(text, is_merge())
}
