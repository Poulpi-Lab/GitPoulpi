//! Keeps the window's workflow report fresh: the request logic is
//! `gitpoulpi_link::flow::source`; this installs what arrives in the
//! process-wide `view` store and wakes the window.

use std::sync::Arc;

use crate::daemon_link::Requester;

use super::view::{self, FlowView};

pub(crate) use gitpoulpi_link::flow::source::request_reload;

#[derive(Default)]
pub(crate) struct FlowSource {
    inner: gitpoulpi_link::flow::source::FlowSource,
}

impl FlowSource {
    /// Clears the process-wide report: a window starting.
    pub(crate) fn reset() {
        view::install(None);
    }

    /// Called every frame. Installs an answer that arrived, and asks again
    /// when the refs moved on or a reload was requested.
    pub(crate) fn tick(&mut self, requester: &Requester, refs_gen: u64) {
        if let Some(report) = self.inner.tick(requester, refs_gen) {
            view::install(Some(Arc::new(FlowView::new(report))));
            crate::redraw::poke();
        }
    }

    /// A request is on its way (the Settings page says "reading...").
    #[allow(dead_code)]
    pub(crate) fn busy(&self) -> bool {
        self.inner.busy()
    }
}
