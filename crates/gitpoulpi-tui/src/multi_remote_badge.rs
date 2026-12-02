//! The remotes badge of a branch with extra push targets: `origin ↑2 ·
//! gitlab ↑2↓1 · backup new` where it fits, `⇉3 ↑2↓1` in a narrow row, `⇉3`
//! as the last resort. One place turns the daemon's `Ref.multi_remote` into
//! words, colour and the tooltip, so the Refs row, the Log pill and the
//! tooltip cannot tell different stories.
//!
//! The glyphs (U+21C9, U+2191, U+2193) are text-default, so no variation
//! selector is needed. Colour: green when every remote is in sync, yellow
//! when some is only ahead, behind or still without the branch, red when one
//! has diverged (or shares no history).

use ratatui::style::Color;

use crate::th;

// The words, forms and health are shared with the desktop (`gitpoulpi_app::multi_remote`).
pub(crate) use gitpoulpi_app::multi_remote::{compact_form, fit, health, tooltip_lines, Health};
#[cfg(test)]
use {
    crate::ui_kit::display_width,
    gitpoulpi_app::multi_remote::{narrow_form, wide_form},
    gitpoulpi_core::domain::{RemoteRelation, RemoteTargetState},
};

pub(crate) fn color(health: Health) -> Color {
    match health {
        Health::InSync => th().status.success,
        Health::Pending => th().status.warning,
        Health::Diverged => th().status.danger,
    }
}

/// The tooltip key of the badge of `branch` (a change of key is a change of
/// hover target).
pub(crate) fn hover_key(branch: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    branch.hash(&mut h);
    h.finish()
}

/// Opens the remotes dialog of local branch `branch`: the same route as the
/// Refs row menu's "Set upstream...", so whatever that opens, the badge (and
/// its `u` key) opens too. Returns the status-line message when it cannot.
pub(crate) fn open_branch_remotes(
    remote_ui: &crate::remotes_ui::RemoteUi,
    refs: &[gitpoulpi_core::domain::Ref],
    branch: &str,
    requester: &crate::daemon_link::Requester,
    input_mode: &mut crate::modes::InputMode,
) -> Option<String> {
    match crate::remotes_ui::local_branch(refs, branch) {
        Some(head) => {
            remote_ui.open_upstream_prompt(&head, refs, requester, input_mode);
            None
        }
        None => Some(
            gitpoulpi_i18n::msg::remotes::SELECT_LOCAL_BRANCH
                .get()
                .into(),
        ),
    }
}

#[cfg(test)]
pub(crate) mod tests;
