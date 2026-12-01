//! AI in the desktop window, behind the `ai` cargo feature, at parity with the terminal UI: commit and
//! stash message drafting, explain, the commit composer, conflict help in the merge view, splitting a
//! commit, and the "What is sent" and limit questions that guard every request.
//!
//! | Module      | Role |
//! |-------------|------|
//! | `state`     | `[ai]` of `config.toml` as it is now, whether AI is on, the running request |
//! | `request`   | [`AiRequest`], [`AiAnswer`], [`AiOutcome`] |
//! | `exec`      | the window's side of the shared `gitpoulpi_link::ai_request` (the job, the work and the vocabulary are shared) |
//! | `gates`     | the worker's two questions and the queue to the window |
//! | `questions` | the "What is sent" and "Over the AI limit" dialogs |
//! | `run`       | starting a request off the UI thread; the window that asked applies the answer |
//! | `apply`     | what a window does with each answer (message fields, popup, plan, resolution) |
//! | `instructions` | `AI: Insert Prompt Variable`: the global instructions with the Variables list |
//! | `compose`   | the review of a commit plan and the one action that creates the commits |
//! | `write`     | "Write with AI" in a Markdown text box (the conversation's comment box): the panel and its run |
//!
//! **Off by default and invisible while off**: [`enabled`] is false until the user turns AI on in
//! Settings, and then the palette, menus, keys and buttons show AI commands. A request never runs on the
//! UI thread, Escape cancels it, and an answer that changes the repository (the composer) is one undo
//! entry.

pub mod apply;
pub mod attach;
pub mod compose;
pub mod exec;
pub mod gates;
pub mod instructions;
pub mod questions;
pub mod request;
pub mod run;
pub mod sent_view;
pub mod state;
pub mod write;

pub use request::{AiAnswer, AiOutcome, AiRequest, ExplainTarget};
pub use run::{start, SPARK};
pub use state::{cancel, config, enabled, running, set_test_client};
