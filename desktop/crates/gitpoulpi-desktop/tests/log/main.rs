//! Integration tests, group `log`: one test binary for all the modules below (see desktop/README.md).

// A helper that another one includes by `#[path]` is also a root module of the binary.
#![allow(clippy::duplicate_mod)]
#[path = "../commit_ops_common/mod.rs"]
mod commit_ops_common;
#[path = "../gesture_common/mod.rs"]
mod gesture_common;
#[path = "../locale_common/mod.rs"]
mod locale_common;
#[path = "../log_audit_common/mod.rs"]
mod log_audit_common;

mod author_popup_scroll_window;
mod author_popup_window;
mod commit_column_window;
mod commit_menu_cascade_window;
mod commit_menu_gestures_window;
mod commit_ops_window;
mod count_prefix_window;
mod dialog_frame_window;
mod drag_copy_window;
mod drop_lit_window;
mod frame_cost_window;
mod gesture_column_strip_window;
mod gesture_column_window;
mod git_timings_window;
mod grab_cursor_window;
mod history_rows_window;
mod history_whole_file_window;
mod history_window;
mod hover_feedback_window;
mod idle_poll_window;
mod leader_keys_commit_selected_window;
mod log_audit_columns_window;
mod log_audit_pillmenu_window;
mod log_audit_pills_window;
mod log_audit_rows_window;
mod log_audit_search_window;
mod log_column_edges_window;
mod log_column_overflow_window;
mod log_columns_window;
mod log_commands_window;
mod log_commit_style_window;
mod log_device_pixels_window;
mod log_dim_columns_window;
mod log_drop_pick_window;
mod log_fork_corner_window;
mod log_gestures_window;
mod log_ghost_window;
mod log_lane_seams_window;
mod log_look_window;
mod log_node_style_window;
mod log_popup_drop_window;
mod log_pr_drop_window;
mod log_ref_expand_look_window;
mod log_ref_expand_window;
mod log_ref_overflow_window;
mod log_tui_parity_window;
mod menu_fits_window;
mod narrow_window_window;
mod optimistic_refs_window;
mod rebase_view_window;
mod rebase_window;
mod repo_sequences_strip_window;
mod reword_window;
mod rewrite_analysis_window;
mod rewrite_purge_window;
mod rewrite_script_editor_window;
mod rewrite_script_window;
mod rewrite_window;
mod sequence_run_window;
mod sequence_steps_window;
mod status_failure_window;
mod tooltip_rules_window;
mod views_parity_window;
mod wip_header_window;
