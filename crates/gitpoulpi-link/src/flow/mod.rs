//! The branching-workflow requests and bookkeeping every frontend shares
//! (plan `branching-workflows.md`).
//!
//! - [`actions`]: the [`actions::FlowActions`] seam to the daemon's flow
//!   requests (preview a step list, run it, trust hooks), with a recording
//!   fake for tests.
//! - [`daemon`]: the adapter over the daemon's `FlowPlan` / `FlowRun`
//!   requests, and the run a conflict stopped (continue or abort it).
//! - [`source`]: keeps the workflow report fresh (one request in flight).
//! - [`mr`]: the merge request a `merge-request` finish leaves for the
//!   window to open.

pub mod actions;
pub mod daemon;
pub mod dialog_model;
pub mod issue;
pub mod issue_watch;
pub mod mr;
pub mod source;

#[cfg(test)]
mod daemon_tests;
