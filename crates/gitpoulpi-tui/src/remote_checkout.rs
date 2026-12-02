//! Double click (or `Enter`) on a remote-tracking branch whose local branch
//! exists: land on the commit that was clicked, not just on the local branch.
//!
//! The local branch and the remote-tracking one are compared first (one
//! `AheadBehind` read, polled once a frame by [`tick`], so the render thread
//! never waits), then:
//!
//! - **behind** (fast-forwardable): one `FastForward` with `checkout`, so the
//!   checkout and the move are one journal entry and one Undo; already on the
//!   branch, a plain fast-forward;
//! - **diverged**: the branch is checked out (same rules as any checkout:
//!   auto-stash, the ask dialog, refusal), then [`Done::Diverged`] asks merge
//!   or rebase; nothing is ever reset silently;
//! - **up to date or ahead**: the plain checkout, as before.
//!
//! Process-wide state like the other small dialogs, because the window
//! restarts on every tab switch; the pending check is tied to its repository.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gitpoulpi_core::domain::{Oid, OperationKind};

use crate::daemon_link::{take_for, Action, DaemonLink, Reply, Requester, StepOutcome, Ticket};

/// What the window does once the check is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Done {
    /// A line for the status bar.
    Message(String),
    /// `local` is checked out and has diverged from `upstream`: ask.
    Diverged { local: String, upstream: String },
}

enum Stage {
    Compare(Reply<(u32, u32)>),
    /// The checkout of a diverged branch, running or waiting on a dialog.
    Checkout(Ticket),
}

struct Pending {
    root: PathBuf,
    local: String,
    upstream: String,
    remote_tip: Oid,
    is_head: bool,
    stage: Stage,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn state() -> std::sync::MutexGuard<'static, Option<Pending>> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the comparison of `local` (at `local_tip`) with `upstream` (at
/// `remote_tip`). `is_head`: `local` is the checked-out branch.
pub(crate) fn begin(
    root: &Path,
    requester: &Requester,
    local: &str,
    upstream: &str,
    local_tip: Oid,
    remote_tip: Oid,
    is_head: bool,
) {
    let reply = requester.call::<(u32, u32)>(
        OperationKind::AheadBehind,
        serde_json::json!({ "tip": local_tip, "base": remote_tip }),
    );
    *state() = Some(Pending {
        root: root.to_path_buf(),
        local: local.to_string(),
        upstream: upstream.to_string(),
        remote_tip,
        is_head,
        stage: Stage::Compare(reply),
    });
}

/// A check or a checkout is still pending in `root` (the window keeps ticking).
pub(crate) fn is_pending(root: &Path) -> bool {
    state().as_ref().is_some_and(|p| p.root == root)
}

/// One step, once a frame.
pub(crate) fn tick(root: &Path, link: &DaemonLink) -> Option<Done> {
    let mut slot = state();
    let pending = slot.as_mut().filter(|p| p.root == root)?;
    match &pending.stage {
        Stage::Compare(reply) => {
            let answer = reply.take()?;
            let local = pending.local.clone();
            let upstream = pending.upstream.clone();
            // Not answered: what a double click always did.
            let (ahead, behind) = answer.unwrap_or_default();
            use gitpoulpi_i18n::msg::git_actions as m;
            use gitpoulpi_link::remote_checkout::{next, Next};
            match next(ahead, behind, pending.is_head) {
                Next::FastForward { checkout, commits } => {
                    link.submit_action(Action::FastForward {
                        branch: local.clone(),
                        target: pending.remote_tip,
                        target_label: upstream.clone(),
                        checkout,
                        commits,
                    });
                    let line = if checkout {
                        m::checking_out_fast_forward(&local, &upstream)
                    } else {
                        gitpoulpi_i18n::msg::menu_ref::fast_forwarding(&local, &upstream)
                    };
                    *slot = None;
                    Some(Done::Message(line))
                }
                Next::Diverged {
                    checkout_first: false,
                } => {
                    *slot = None;
                    Some(Done::Diverged { local, upstream })
                }
                Next::Diverged {
                    checkout_first: true,
                } => {
                    let ticket = link.submit_tracked(Action::CheckoutBranch(local.clone()));
                    pending.stage = Stage::Checkout(ticket);
                    None
                }
                Next::Plain { checkout } => {
                    let line = if checkout {
                        link.submit_action(Action::CheckoutBranch(local.clone()));
                        m::checking_out_tracks(&local, &upstream)
                    } else {
                        m::already_on(&local, &upstream)
                    };
                    *slot = None;
                    Some(Done::Message(line))
                }
            }
        }
        Stage::Checkout(ticket) => {
            for outcome in take_for(*ticket) {
                match outcome {
                    StepOutcome::Ok(_) => {
                        let done = Done::Diverged {
                            local: pending.local.clone(),
                            upstream: pending.upstream.clone(),
                        };
                        *slot = None;
                        return Some(done);
                    }
                    // The refusal is on the status line already.
                    StepOutcome::Failed { .. } | StepOutcome::Canceled => {
                        *slot = None;
                        return None;
                    }
                    // A dialog waits for the person; a final outcome follows.
                    StepOutcome::NeedsUser(_) => {}
                }
            }
            None
        }
    }
}
