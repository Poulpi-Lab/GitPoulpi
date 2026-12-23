//! Integration tests, group `settings`: one test binary for all the modules below (see desktop/README.md).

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
#[path = "../tabs_common/mod.rs"]
mod tabs_common;

mod cjk_font_window;
mod keymap_config;
mod lang_window;
mod launcher_follow_window;
mod lfs_default_window;
mod link;
mod meta_frame_window;
mod meta_look_window;
mod meta_window;
mod settings_ai_limit_boxes_window;
mod settings_ai_limit_switch_window;
mod settings_ai_window;
mod settings_appearance_groups_window;
mod settings_audit_window;
mod settings_badges_window;
mod settings_blank_values_window;
mod settings_close_guard_window;
mod settings_desktop_launcher_name_window;
mod settings_effects_window;
mod settings_every_row_window;
mod settings_fonts_window;
mod settings_git_backend_window;
mod settings_git_https_window;
mod settings_host_launcher_window;
mod settings_host_window;
mod settings_integrations_ssh_window;
mod settings_integrations_window;
mod settings_lang_override_window;
mod settings_launcher_build_window;
mod settings_leftovers_ai_window;
mod settings_leftovers_buttons_window;
mod settings_leftovers_integrations_window;
mod settings_leftovers_keys_window;
mod settings_leftovers_list_window;
mod settings_leftovers_repo_ai_window;
mod settings_lists_window;
mod settings_live_more_window;
mod settings_live_window;
mod settings_menu_fit_window;
mod settings_narrow_lang_window;
mod settings_nav_window;
mod settings_no_column_resize_window;
mod settings_parity_batch_window;
mod settings_reload_window;
mod settings_repo_ai_window;
mod settings_repo_auth_keys_window;
mod settings_repo_auth_window;
mod settings_repo_window;
mod settings_sequences_ai_window;
mod settings_sequences_window;
mod settings_shortcut_window;
mod settings_wheel_window;
mod settings_window;
mod settings_workflow_window;
mod settings_wsl_no_probe_window;
mod updates_window;
