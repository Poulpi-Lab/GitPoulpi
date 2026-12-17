//! The hosting workers answer on their own threads and call `gitpoulpi_link::redraw::poke` after each
//! answer. This installs the one process-wide waker that turns a poke into a bump of a notifier the
//! window's tasks wait on: no poll loop, no timer while nothing is out.

use std::sync::{Arc, OnceLock};

use crate::daemon::Notifier;

static NOTIFIER: OnceLock<Arc<Notifier>> = OnceLock::new();

/// The notifier bumped on every poke; installs the waker on first use.
pub fn notifier() -> Arc<Notifier> {
    NOTIFIER
        .get_or_init(|| {
            let notifier = Arc::new(Notifier::default());
            let bump = notifier.clone();
            gitpoulpi_link::redraw::install_waker(Some(Arc::new(move || bump.bump())));
            notifier
        })
        .clone()
}
