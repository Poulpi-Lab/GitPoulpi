//! Doing what the person answered: `gitpoulpi_link::trust_review::apply` does
//! the writes (and the background token delete); this shows its status line
//! and updates the Settings page.

use std::path::Path;
use std::sync::Arc;

use gitpoulpi_link::trust_review;

use super::Outcome;
use crate::preferences::PreferencesState;

pub(crate) use trust_review::take_changed;

/// Performs `outcome` against the real config directory; `message` gets the
/// status line.
pub(crate) fn apply(
    outcome: Outcome,
    repo_root: &Path,
    preferences: &mut Option<PreferencesState>,
    message: &mut Option<String>,
) {
    let applied = trust_review::apply(&outcome, Arc::new(report));
    finish(applied, repo_root, preferences, message);
}

/// A failed token delete goes to the activity log.
fn report(text: String) {
    crate::activity_log::report_problem(crate::activity_log::ProblemSource::Hosting, &text);
}

fn finish(
    applied: trust_review::Applied,
    repo_root: &Path,
    preferences: &mut Option<PreferencesState>,
    message: &mut Option<String>,
) {
    if applied.message.is_some() {
        *message = applied.message;
    }
    if let Some(id) = applied.retoken {
        let state = preferences.get_or_insert_with(|| PreferencesState::open(repo_root));
        state.show_retoken(&id);
    } else if applied.reload {
        if let Some(state) = preferences.as_mut() {
            state.reload_integrations();
        }
    }
}
