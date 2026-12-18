//! Integration tests, group `shell`: one test binary for all the modules below (see desktop/README.md).

// A helper that another one includes by `#[path]` is also a root module of the binary.
#![allow(clippy::duplicate_mod)]
#[path = "../badges_common/mod.rs"]
mod badges_common;
#[path = "../commit_ops_common/mod.rs"]
mod commit_ops_common;
#[path = "../gesture_common/mod.rs"]
mod gesture_common;
#[path = "../locale_common/mod.rs"]
mod locale_common;
#[path = "../pane_cache_common/mod.rs"]
mod pane_cache_common;
#[path = "../refs_ops_common/mod.rs"]
mod refs_ops_common;
#[path = "../repo_ops_common/mod.rs"]
mod repo_ops_common;
#[path = "../select_common/mod.rs"]
mod select_common;
#[path = "../tabs_common/mod.rs"]
mod tabs_common;

mod about_poulpi_window;
mod about_title_window;
mod activity_button_window;
mod arrow_hover_window;
mod cascade_menu_window;
mod chips_window;
mod chrome_band_window;
mod chrome_window;
mod commit_details_more_window;
mod commit_details_window;
mod commit_links_window;
mod external_tabs_window;
mod fetch_on_open_window;
mod file_views_persist_window;
mod folder_picker_window;
mod gap_b_window;
mod gesture_layout_window;
mod gone_tags_window;
mod guided_window;
mod home_window;
mod init_folder_window;
mod keyboard_coverage_window;
mod link_lost_window;
mod log_states_window;
mod main_window;
mod menu_bar_window;
mod menu_parity_window;
mod nav_badges_window;
mod nav_window;
mod new_tab_window;
mod open_in_menu_window;
mod pane_cache_window;
mod pane_chrome_window;
mod pane_lines_window;
mod panels_window;
mod paste_lists_window;
mod path_elide_window;
mod popup_over_chrome_window;
mod push_select_window;
mod refs_accordion_window;
mod refs_auto_collapse_window;
mod refs_branches_window;
mod refs_fold_scope_window;
mod refs_layout_window;
mod refs_menu_tui_parity_window;
mod refs_menu_window;
mod refs_pane_leftovers_window;
mod refs_pane_window;
mod refs_remote_checkout_window;
mod refs_section_line_window;
mod refs_section_menu_window;
mod refs_section_order_window;
mod refs_tags_stashes_window;
mod shell_parity_window;
mod shell_window;
mod single_window_window;
mod split_window;
mod tab_memory_window;
mod tabs_gesture_window;
mod tabs_left_window;
mod tabs_window;
mod text_select_commit_window;
mod title_bar_hover_window;
mod toolbar_window;
mod undo_entries_window;
mod view_all_window;
mod view_parity_a_window;
mod zoom_geometry_window;
mod zoom_layout_window;
mod zoom_window;
