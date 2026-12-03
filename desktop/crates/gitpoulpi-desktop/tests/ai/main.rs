//! Integration tests, group `ai`: one test binary for all the modules below (see desktop/README.md).

// A helper that another one includes by `#[path]` is also a root module of the binary.
#![allow(clippy::duplicate_mod)]
#[path = "../agent_common/mod.rs"]
mod agent_common;
#[path = "../commit_ops_common/mod.rs"]
mod commit_ops_common;
#[path = "../gesture_common/mod.rs"]
mod gesture_common;
#[path = "../hosting_common/mod.rs"]
mod hosting_common;
#[path = "../locale_common/mod.rs"]
mod locale_common;
#[path = "../refs_ops_common/mod.rs"]
mod refs_ops_common;
#[path = "../review_common/mod.rs"]
mod review_common;
#[path = "../tabs_common/mod.rs"]
mod tabs_common;
#[path = "../write_ai_common/mod.rs"]
mod write_ai_common;

mod agent_look_window;
mod agent_propose_window;
mod agent_view_window;
mod ai_drafts_window;
mod ai_window;
mod review_ai_window;
mod wip_ai_window;
mod worktree_ai_window;
mod write_ai_forms_window;
mod write_ai_review_window;
mod write_ai_window;
