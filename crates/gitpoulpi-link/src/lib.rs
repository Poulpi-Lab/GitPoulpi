//! The daemon client every frontend shares.
//!
//! A frontend is an IPC client of the session daemon (`gitpoulpi-ipc`): it
//! never touches a `GitBackend` itself. This crate is that client. It runs on
//! one dedicated thread per open repository with its own small async runtime,
//! off the frontend's render and input loop, so a slow request never stalls a
//! keypress or a frame. Results come back over plain `std::sync::mpsc`
//! channels the frontend drains whenever it draws; a request that must be
//! matched to its answer carries a [`Ticket`].
//!
//! There is no UI toolkit in here (`tests/dependency_guard.rs` fails if one
//! becomes a dependency). Everything the client needs from the frontend that
//! runs it goes through [`LinkHost`]; everything it hands back is plain data.
//!
//! # A tour for a frontend
//!
//! **1. Implement [`LinkHost`].** `wake` (a result was queued, draw again),
//! `before_exit`, `raise_window`, the hooks that feed the frontend's own
//! panels ([`JobEvent`], [`PushGroupEvent`], [`Report`], [`TimingKind`],
//! `ask_sensitive_stage`), and the few settings it owns (`initial_log_filter`,
//! `undo_key`). Hooks run on the thread that raised them and must return
//! quickly. Every event hook receives the [`LinkContext`] of the link it comes
//! from (its [`LinkId`] and repository root), so a frontend with several
//! repositories open routes by link instead of filtering by path. An undo or
//! redo becoming (un)available calls `wake` only when `wake_on_journal`
//! says so (off by default).
//!
//! **2. Start a link per repository.** [`start`]`(session, repo, host)`
//! returns a [`DaemonLink`] at once; the daemon of the session is started when
//! none runs. Each link keeps the host it was started with. The latest host
//! also becomes the process-wide fallback ([`host::install`]) for the few
//! hooks a frontend thread triggers.
//!
//! **3. Send work** with the request methods of [`DaemonLink`]:
//! `submit_action` and `submit_tracked` (which returns a [`Ticket`]),
//! `request_refresh`, the on-demand reads (commit files, file insight, merge,
//! log pages, commit stats) and the undo/redo calls. [`Action::activity_label`]
//! is the translated line to show while an action runs.
//!
//! **4. On every wake, drain.** [`DaemonLink::drain`] returns what arrived
//! as typed [`LinkEvent`]s: the refresh result ([`RefreshOutcome`], whose
//! `summary` ([`RefreshSummary`]) says which parts of the state changed),
//! action errors and messages, the answers to on-demand reads, the undo
//! journal, the flags other clients raise, and finally the link's failure.
//! The receivers `drain` is built on (`outcome_rx`, `action_error_rx`, ...)
//! stay public for a frontend that prefers to read them one by one, as the
//! terminal UI does; use one way or the other for a given link. The ticket
//! queue ([`take_done`], [`take_for`]) is process-wide and separate.
//!
//! ```ignore
//! let link = gitpoulpi_link::start(session, repo, host);   // host: Arc<dyn LinkHost>
//! // in the frontend's wake handler, for the link `link.id()`:
//! for event in link.drain() {
//!     match event {
//!         LinkEvent::Refreshed(outcome) if outcome.summary.working_tree => { /* ... */ }
//!         LinkEvent::ActionError(text) => { /* ... */ }
//!         LinkEvent::Failed(reason) => { /* offer a retry */ }
//!         _ => {}
//!     }
//! }
//! ```
//!
//! # The rest of the crate
//!
//! The shared pure helpers a frontend uses next to the link are public
//! modules: [`activity`] (what runs and the in-flight text), [`undo_ui`] and
//! [`undo_label`] (the undo journal rows and reasons), [`live_settings`],
//! [`commit_settings`], [`repo_state_path`], [`wip_view`], [`rename_pairs`],
//! [`binary_hint`], [`diff_recode`], [`lfs_ui`], [`ui_viewer`] (the agent
//! request mailbox), [`redraw`], [`oid_text`] and [`no_repository`]. The
//! client itself is private; what it exposes is re-exported below.
//!
//! The `test-support` feature adds `test_host` (a [`LinkHost`] that does
//! nothing) and `ticket_tests` (a link against an embedded daemon) for a
//! frontend's own tests; a normal build never has them.

mod build_features;
mod client;

pub mod activity;
#[cfg(feature = "ai")]
pub mod agent_launch;
pub mod ai_data;
#[cfg(feature = "ai")]
pub mod ai_request;
#[cfg(feature = "ai")]
pub mod ai_vars;
pub mod avatar;
pub mod binary_hint;
pub mod blame_pending;
pub mod blame_runs;
#[cfg(feature = "hosting")]
pub mod board_model;
pub mod clone_dest;
pub mod clone_sources;
pub mod commit_settings;
#[cfg(all(feature = "conversation", feature = "hosting"))]
pub mod conversation_cache;
#[cfg(all(feature = "conversation", feature = "hosting"))]
pub mod conversation_tasks;
#[cfg(all(feature = "conversation", feature = "hosting"))]
pub mod conversation_unread;
#[cfg(all(feature = "conversation", feature = "hosting"))]
pub mod conversation_worker;
#[cfg(all(feature = "conversation", feature = "hosting"))]
pub mod conversation_write;
pub mod diff_recode;
pub mod external_tools;
pub mod file_history_cache;
pub mod flow;
pub mod folder_listing;
pub mod friendly;
pub mod git_version;
pub mod guided;
pub mod history_model;
#[cfg(feature = "hosting")]
pub mod hosting_menu;
pub mod hosting_notify;
#[cfg(feature = "hosting")]
pub mod hosting_rows;
#[cfg(feature = "hosting")]
pub mod hosting_task;
pub mod identity;
pub mod image_editor;
#[cfg(feature = "hosting")]
pub mod integrations_ssh;
#[cfg(feature = "hosting")]
pub mod issue_ref_picker;
#[cfg(all(feature = "conversation", feature = "hosting"))]
pub mod item_target;
pub mod jobs_wording;
pub mod launcher;
pub mod launcher_alias;
pub mod launcher_install;
pub mod lfs_ui;
pub mod live_settings;
pub mod logo_colors;
pub mod mcp_security;
pub mod md_ai;
pub mod message_links;
#[cfg(feature = "hosting")]
pub mod meta_model;
pub mod no_repository;
pub mod oid_text;
pub mod op_warnings;
pub mod open_in;
pub mod optimistic_refs;
pub mod path_lookup;
#[cfg(feature = "hosting")]
pub mod pr_seed;
pub mod profile_choice;
pub mod radar;
pub mod rebase_plan;
pub mod rebase_seed;
pub mod redraw;
pub mod ref_drop;
pub mod remote_checkout;
pub mod remote_links;
pub mod rename_pairs;
pub mod repo_probe;
pub mod repo_remotes;
pub mod repo_state_path;
#[cfg(all(feature = "review", feature = "hosting"))]
pub mod review_ai;
#[cfg(all(feature = "review", feature = "hosting", feature = "ai"))]
pub mod review_ai_worker;
#[cfg(all(feature = "review", feature = "hosting"))]
pub mod review_load;
#[cfg(all(feature = "review", feature = "hosting"))]
pub mod review_model;
#[cfg(all(feature = "review", feature = "hosting"))]
pub mod review_patchset;
#[cfg(all(feature = "review", feature = "hosting"))]
pub mod review_resume;
#[cfg(all(feature = "review", feature = "hosting"))]
pub mod review_source;
pub mod rewrite_analysis;
pub mod rewrite_host;
pub mod rewrite_model;
pub mod rewrite_rules;
pub mod rewrite_script;
pub mod sequence_exec;
pub mod sequence_machine;
pub mod sequence_progress;
pub mod sequence_repo;
pub mod session_paths;
pub mod session_store;
pub mod settings_page;
pub mod terminal_launch;
#[cfg(feature = "hosting")]
pub mod token_bases;
#[cfg(feature = "hosting")]
pub mod token_check;
pub mod trust_review;
pub mod ui_viewer;
pub mod undo_label;
pub mod undo_ui;
pub mod update_plans;
pub mod updates;
pub mod wip_view;
pub mod workspace_search;
pub mod workspace_task;
pub mod workspaces_store;
pub mod worktree_retry;

pub(crate) mod commit_files_cache;
pub(crate) mod fetch_lock;
pub(crate) mod history_rename;

pub use client::error_text;
pub use client::file_view_reads;
pub use client::host;
pub use client::refresh_trace;
pub use client::{
    // Completion tickets (process-wide).
    arm,
    armed,
    cancel_ticket,
    disarm,
    // Typed requests of views, and the daemon of the session.
    ensure_daemon,
    // Git timings (`log.git_timings`).
    git_timings_on,
    issue,
    // Refresh scopes and the log page size.
    log_page_limit,
    remove_published_port_files,
    report_ticket,
    set_git_timings,
    set_log_page_limit,
    set_origin,
    // The link and its identity.
    start,
    start_at,
    take_armed_for_dialog,
    take_done,
    take_for,
    take_split_created,
    ticket_running,
    // What a frontend submits.
    Action,
    AutoStashNeeded,
    CallPart,
    // What comes back.
    CommitFilesOutcome,
    CommitStatsOutcome,
    ComposedCommit,
    DaemonLink,
    DiffContentSide,
    FileDiffRequest,
    FileInsightKind,
    FileInsightOutcome,
    FileInsightPayload,
    FileInsightRequest,
    // What the frontend implements and the events its hooks receive.
    JobEvent,
    LinkContext,
    LinkEvent,
    LinkHost,
    LinkId,
    LogPageOutcome,
    MergeReply,
    MergeRequest,
    PushGroupEvent,
    PushRejectedNotice,
    RawQueue,
    ReadChanges,
    ReadHashes,
    RefreshOutcome,
    RefreshSummary,
    RefreshTrace,
    Reply,
    Report,
    Requester,
    SplitSourceOutcome,
    StepDone,
    StepOutcome,
    StepPayload,
    Ticket,
    TicketGuard,
    TimingKind,
    TraceStep,
    UndoKey,
    UserWait,
    WorkingDiffOutcome,
    FIRST_LOAD_LATER,
    HISTORY_FIRST_PAGE,
    HISTORY_PAGE,
    STATUS_SCOPE,
    SUBMODULES_SCOPE,
};
#[cfg(feature = "test-support")]
pub use client::{begin, test_host, ticket_tests};
