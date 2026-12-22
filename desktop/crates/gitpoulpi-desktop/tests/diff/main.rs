//! Integration tests, group `diff`: one test binary for all the modules below (see desktop/README.md).

// A helper that another one includes by `#[path]` is also a root module of the binary.
#![allow(clippy::duplicate_mod)]
#[path = "../commit_ops_common/mod.rs"]
mod commit_ops_common;
#[path = "../gesture_common/mod.rs"]
mod gesture_common;
#[path = "../locale_common/mod.rs"]
mod locale_common;
#[path = "../refs_ops_common/mod.rs"]
mod refs_ops_common;
#[path = "../repo_ops_common/mod.rs"]
mod repo_ops_common;
#[path = "../select_common/mod.rs"]
mod select_common;

mod blame_window;
mod commit_pane_menu_window;
mod diff_edit_window;
mod diff_escape_window;
mod diff_keys_window;
mod diff_text_window;
mod diff_toggles_window;
mod diff_tui_parity_window;
mod diff_whole_file_window;
mod editor_window;
mod external_diff_window;
mod file_views_parity_window;
mod flow_conflict_window;
mod gesture_blame_window;
mod gesture_detail_window;
mod gesture_diff_window;
mod gesture_merge_window;
mod gesture_status_window;
mod git_patch_window;
mod history_keys_window;
mod history_step_perf_window;
mod history_switch_window;
mod idle_frames_window;
mod image_window;
mod merge_keys_window;
mod merge_layout_window;
mod merge_window;
mod repo_files_window;
mod staging_window;
mod text_select_file_window;
mod view_bar_fit_window;
mod view_switch_frames_window;
mod wip_bulk_more_window;
mod wip_menus_window;
mod wip_parity_window;
mod wip_row_look_window;
mod wip_split_window;
