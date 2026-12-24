//! Frontend-neutral application logic, shared by the terminal UI and the
//! desktop UI.
//!
//! Everything here is pure: no `ratatui`, no `crossterm`, no UI toolkit, no
//! I/O framework. A frontend is an IPC client of the daemon; what it shares
//! with the other frontend is the logic that decides *what* is shown (which
//! lane a commit sits in, where a stash row goes, when the next page of
//! history is fetched), never *how* it is drawn. Colours are therefore
//! references ([`graph::ColorRef`]) that each frontend resolves against its
//! own theme.
//!
//! `tests/dependency_guard.rs` fails if a UI crate ever becomes a dependency.

pub mod about;
pub mod ai_state;
pub mod autostash_banner;
pub mod avatar;
pub mod avatar_badge;
pub mod blame;
pub mod clone_form;
pub mod commit_follow;
pub mod commit_form;
pub mod compare;
pub mod compose_plan;
pub mod confirm_word;
pub mod dates;
pub mod diagnostics;
pub mod diff;
pub mod dir_picker;
pub mod editor_prefs;
pub mod features;
pub mod file_selection;
pub mod file_tree;
pub mod flow;
pub mod graph;
pub mod group_plan;
pub mod help_guide;
pub mod help_text;
pub mod highlight;
pub mod home;
pub mod home_workspaces;
pub mod image_view;
pub mod init_form;
pub mod keymap;
pub mod log_multiselect;
pub mod menu_cascade;
pub mod merge_view;
pub mod message_links;
pub mod multi_remote;
pub mod new_file;
pub mod operation_banner;
pub mod palette;
pub mod pane_split;
pub mod patch_names;
pub mod path_elide;
pub mod prefix_hint;
pub mod provider_caps;
pub mod ref_rules;
pub mod refs_sections;
pub mod refs_tree;
pub mod registry;
pub mod remote_rules;
pub mod repo_facts;
pub mod reword;
pub mod rewrite_analysis;
pub mod rewrite_host;
pub mod rewrite_purge;
pub mod rewrite_rules;
pub mod rewrite_scope;
pub mod rule_files;
pub mod sections_fit;
pub mod sections_order;
pub mod sections_scope;
pub mod sequence_diff;
pub mod sequences;
pub mod settings;
pub mod split;
pub mod startup_tab;
pub mod status_rows;
pub mod stuck_banner;
pub mod surface;
pub mod tag_where;
pub mod terminology;
pub mod text;
pub mod text_wrap;
pub mod theme_picker;
pub mod undo_note;
pub mod workspace_switcher;
pub mod worktree_form;
