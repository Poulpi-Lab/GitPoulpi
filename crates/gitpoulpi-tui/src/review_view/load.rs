//! The review view's worker calls live in `gitpoulpi-link` (every frontend
//! runs the same ones); this keeps the old paths and gives the writes the
//! terminal's notification.

use std::sync::mpsc;
use std::sync::Arc;

use gitpoulpi_ipc::{HostingChange, HostingItemKind};
pub(super) use gitpoulpi_link::review_load::{runtime, start_git, start_host, Call, Done};

use super::model::ReviewTarget;
use crate::hosting_task::ClientFactory;

fn notify(integration_id: &str, project: &str, number: u64, change: HostingChange) {
    crate::hosting_notify::notify(
        integration_id,
        project,
        HostingItemKind::PullRequest,
        number,
        "",
        change,
    );
}

pub(super) fn start_call(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    call: Call,
) -> mpsc::Receiver<Result<Done, String>> {
    gitpoulpi_link::review_load::start_call(factory, target, call, notify)
}
