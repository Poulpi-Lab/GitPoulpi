//! Integration tests, group `dialogs`: one test binary for all the modules below (see desktop/README.md).

// A helper that another one includes by `#[path]` is also a root module of the binary.
#![allow(clippy::duplicate_mod)]
#[path = "../badges_common/mod.rs"]
mod badges_common;
#[path = "../commit_ops_common/mod.rs"]
mod commit_ops_common;
#[path = "../gesture_common/mod.rs"]
mod gesture_common;
#[path = "../hosting_common/mod.rs"]
mod hosting_common;
#[path = "../locale_common/mod.rs"]
mod locale_common;
#[path = "../log_audit_common/mod.rs"]
mod log_audit_common;
#[path = "../refs_ops_common/mod.rs"]
mod refs_ops_common;
#[path = "../repo_ops_common/mod.rs"]
mod repo_ops_common;
#[path = "../select_common/mod.rs"]
mod select_common;
#[path = "../tabs_common/mod.rs"]
mod tabs_common;
#[path = "../write_ai_common/mod.rs"]
mod write_ai_common;

mod autostash_strip_window;
mod banner_strips_window;
mod clone_dialog_window;
mod combo_overlay_window;
mod commands_window;
mod conflict_popup_window;
mod create_forms_leftovers_window;
mod create_forms_window;
mod dialog_audit_window;
mod dialog_badges_window;
mod dialog_buttons_window;
mod dialog_parity_window;
mod extra_ops_window;
mod extra_window;
mod flow_window;
mod git_sync_window;
mod group_strip_window;
mod help_window;
mod identity_window;
mod operation_banner_window;
mod palette_parity_window;
mod palette_size_window;
mod paste_form_window;
mod paste_window;
mod placeholders_window;
mod repo_ops_window;
mod small_ops_window;
mod stuck_window;
mod text_select_window;
