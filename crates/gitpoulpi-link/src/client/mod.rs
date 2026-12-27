//! The TUI's connection to its session daemon: a `gitpoulpi-ipc` client
//! rather than a direct `GitBackend`. Reads go through a `Request`/`Response`
//! round trip, and a `RepoChanged` event pushed by the daemon (because *any*
//! client changed the repo) triggers an immediate refresh, not just the 2 s
//! poll.
//!
//! Everything runs as tasks of one tokio runtime every link of the process
//! shares (`shared_rt`), off the render/input loop, so a slow request never
//! stalls keypresses. Results come back to the synchronous render loop over plain
//! `std::sync::mpsc` channels it polls every frame.
//! `docs/architecture/session-and-state.md` ("Daemon/IPC implementation
//! status") records what is real and what is planned.
//!
//! Layout:
//! - `handle`: `DaemonLink`, the render loop's end, and `start`.
//! - `messages` and [`action`]: the types that cross between the two.
//! - `link_loop`: the link's select loop; `reader` is the
//!   socket reader task, where an inbound daemon event kind is added.
//! - `refresher` and [`refresh`]: the single-flight refresh and its reads.
//! - `run_action`: performs an `Action`; `Action::request` covers the
//!   one-request ones.
//! - `file_insight` and [`workers`]: on-demand reads (file content, blame,
//!   history, commit files, commit stats).
//! - `conn`: the connection, `LinkConn::call`, and starting the daemon.
//! - `link_ctx`: the identity ([`LinkId`], [`LinkContext`]) every host hook carries.
//! - `events`: [`DaemonLink::drain`], every receiver of the link as typed
//!   [`LinkEvent`]s.
//! - `summary`: [`RefreshSummary`], what a delivered refresh changed.
//! - `shared_rt`: the runtime every link shares, and how a task keeps its link.
//! - `park`: a parked link (a tab out of sight) and what it gives back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc as std_mpsc, Arc};
use std::time::Duration;

use gitpoulpi_core::domain::{
    short, Blame, BlameContent, Blob, BlobContent, BlobSource, CheckoutTarget, CherryPickOptions,
    CherryPickOutcome, CommitGraph, CommitOptions, CommitStat, ConflictEntry, ConflictResolution,
    ConflictSide, DiffFileList, DiffTarget, DiscardTarget, FastForwardOutcome, FetchOptions,
    FileDiff, FileStatus, HunkId, InteractiveRebase, LineSelector, LogOptions, MergeOptions, Oid,
    OperationKind, OperationState, PatchApplied, PatchCreated, PatchSource, PullOptions,
    PushOptions, PushRejection, RebaseOptions, RebaseOutcome, RebaseState, Ref, Remote, RepoRef,
    ResetMode, RevertOutcome, RewordOutcome, SplitOutcome, StageTarget, Stash, StashId, Submodule,
    SubmoduleUpdateOptions, TagSelection, WorkingTree, Worktree, WorktreeAddOptions,
};
use gitpoulpi_core::{Error as CoreError, GitBackend, Result as GitResult};
use gitpoulpi_ipc::transport::{read_message, write_message};
use gitpoulpi_ipc::{ChangeScope, Event, Request, Response, ServerMessage};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::sync::{oneshot, Mutex as AsyncMutex};

use crate::commit_files_cache::{
    CommitFilesCache, CommitFilesPurpose, CommitFilesQueue, QueuedFetch,
};

mod action;
mod branch_sync_summary;
mod conn;
mod convert_summary;
pub mod error_text;
mod events;
mod failed_op;
mod file_insight;
pub use self::file_insight::content_cache::reads as file_view_reads;
mod handle;
pub mod host;
mod link_ctx;
mod link_loop;
mod log_filter;
mod log_first;
mod merge;
mod messages;
mod origin;
mod outcome;
mod outcome_queue;
mod park;
mod raw;
mod reader;
mod refresh;
pub mod refresh_trace;
mod refresher;
mod run_action;
mod shared_rt;
mod summary;
mod takeover;
mod tickets;
mod workers;

pub use self::action::*;
pub use self::conn::*;
pub use self::events::LinkEvent;
use self::file_insight::*;
pub use self::file_insight::{HISTORY_FIRST_PAGE, HISTORY_PAGE};
pub use self::handle::*;
pub use self::host::{JobEvent, LinkHost, PushGroupEvent, Report, TimingKind, UndoKey};
pub use self::link_ctx::{LinkContext, LinkId};
use self::link_loop::*;
pub(crate) use self::log_filter::LogFilterCell;
pub use self::merge::*;
pub use self::messages::*;
pub use self::outcome::*;
pub use self::outcome_queue::{OutcomeReceiver, OutcomeSender};
pub use self::park::LinkPark;
use self::raw::spawn_raw;
pub use self::raw::{RawQueue, Reply, Requester};
use self::reader::*;
pub use self::refresh::*;
pub use self::refresh_trace::{git_timings_on, set_git_timings, CallPart, RefreshTrace, TraceStep};
use self::refresher::*;
use self::run_action::*;
pub use self::summary::RefreshSummary;
use self::summary::*;
use self::takeover::*;
pub use self::tickets::*;
use self::workers::*;

#[cfg(test)]
mod action_requests_tests;
#[cfg(test)]
mod commit_files_tests;
#[cfg(test)]
mod frontend_api_tests;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod link_guard;
#[cfg(test)]
mod link_lifetime_tests;
#[cfg(test)]
mod log_first_tests;
#[cfg(test)]
mod outcome_tests;
#[cfg(test)]
mod park_tests;
#[cfg(test)]
mod refresh_timing_tests;
#[cfg(test)]
mod submodules_after_graph_tests;
#[cfg(test)]
mod takeover_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod test_host;
#[cfg(test)]
mod tests;
#[cfg(any(test, feature = "test-support"))]
pub mod ticket_tests;
#[cfg(test)]
mod undo_sequence_tests;
