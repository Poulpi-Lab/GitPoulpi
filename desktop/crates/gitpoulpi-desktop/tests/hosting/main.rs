//! Integration tests, group `hosting`: one test binary for all the modules below (see desktop/README.md).

// A helper that another one includes by `#[path]` is also a root module of the binary.
#![allow(clippy::duplicate_mod)]
#[path = "../activity_common/mod.rs"]
mod activity_common;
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
#[path = "../pane_cache_common/mod.rs"]
mod pane_cache_common;
#[path = "../refs_ops_common/mod.rs"]
mod refs_ops_common;
#[path = "../review_common/mod.rs"]
mod review_common;
#[path = "../select_common/mod.rs"]
mod select_common;
#[path = "../tabs_common/mod.rs"]
mod tabs_common;

mod activity_diagnostics_window;
mod activity_entries_window;
mod activity_forget_window;
mod activity_jobs_palette_window;
mod activity_panes_window;
mod activity_parity_window;
mod activity_window;
mod activity_window_panels;
mod activity_wrap_window;
mod avatars_window;
mod board_window;
mod flow_issue_window;
mod hosting_order_window;
mod hosting_window;
mod item_alerts_window;
mod item_dock_window;
mod item_more_window;
mod item_offline_window;
mod item_selection_window;
mod item_tasks_window;
mod item_window;
mod local_issues_window;
mod locked_folder_window;
mod pane_cache_hosting_window;
mod pr_drop_window;
mod radar_carry_window;
mod radar_window;
mod review_extra_window;
mod review_fold_window;
mod review_full_window;
mod review_git_window;
mod review_header_window;
mod review_inline_notes_window;
mod review_link_window;
mod review_patchset_window;
mod review_resume_window;
mod review_window;
mod safety_menu_window;
mod safety_size_window;
mod text_select_activity_window;
mod text_select_item_window;
mod text_select_review_window;
mod toolbar_chip_window;
mod undo_dialog_frame_window;
