//! GitPoulpi desktop frontend: a native window over the same daemon the terminal UI, the CLI and the
//! MCP server use.
//!
//! Layout of the crate:
//!
//! | Module    | Role |
//! |-----------|------|
//! | `agent_view` | the window as a viewer of an AI agent's view intents: presence, the deferral policy, the chip, Back |
//! | `ai`      | AI (behind the `ai` feature): requests off the UI thread, the questions before one is sent, the composer |
//! | `app`     | startup, the main window, chrome (title bar, tabs, toolbar, status line), palette, actions |
//! | `daemon`  | the link to the session daemon (`gitpoulpi-link`): typed reads, the link host, Fetch/Pull/Push/Undo/Redo, the Log's page fetching (paging itself is `gitpoulpi_app::graph::LazyLog`) |
//! | `panels`  | Refs sidebar, Log, right pane, diff view (syntax colours, text selection), the conversation and review views, the merge conflict view and the built-in text editor |
//! | `dialogs` | question dialogs (a title, lines, numbered answers): the discard confirmation, the sensitive-files question |
//! | `flow`    | branching workflows: the report, the Flow menu's rows, the Start / Finish / Sync / Promote / Set parent dialog, the issue flows |
//! | `form_dialog` | small forms in a dialog (text fields, check boxes, a reason line when the entry is refused): the branch, tag, rename, stash and upstream forms |
//! | `ref_menu` | the ref context menu: the terminal UI's rows and order for a branch, remote branch, tag or stash, and the view that shows them |
//! | `ref_target` | what a ref command acts on (a Refs row or a Log pill) and the selection facts the palette reads |
//! | `repo_menu` | the rows of the worktree, submodule, remote, LFS and file menus |
//! | `sensitive` | the sensitive-files question a refused stage raises |
//! | `commands`| the shared command registry in use: key bindings, command palette, the one dispatcher |
//! | `menu`    | the menu bar generated from the registry |
//! | `meta`    | the metadata picker (assignees, reviewers, labels, milestone) and its rows |
//! | `help`    | the keybindings view |
//! | `history` | rewriting history from the Log: reword and amend, the interactive rebase, the split editor, the rewrite workbench |
//! | `hosting` | the PULL REQUESTS and ISSUES state: worker, rows, menus, actions, forms (the sections themselves are `panels::hosting`) |
//! | `info`    | the About window |
//! | `updates` | the Update panel, the Release notes window and the desktop's side of the shared update state machine |
//! | `parity`  | the generated table of what the desktop covers compared with the terminal UI |
//! | `graph`   | commit graph layout and painter behind a small interface |
//! | `settings`| the Settings screen over the shared Settings model |
//! | `theme`   | GitPoulpi themes mapped onto the toolkit and the app's own colour set |
//! | `prefs`   | `desktop.toml` (desktop-only settings) and the column layout rule |
//! | `fonts`   | the bundled UI and monospace fonts |
//! | `cjk_font` | the fonts that draw Chinese, Japanese and Korean text, and the one that can be downloaded |
//! | `cli`     | the command line |
//! | `newest_handoff` | dev mode's "newest build": a start from a shortcut hands over to the build made last |
//! | `strings` | the few texts that are not catalog strings |
//! | `util`    | dates and the diff patch bridge |

pub mod agent_view;
#[cfg(feature = "ai")]
pub mod ai;
pub mod app;
pub mod check;
pub mod cjk_font;
pub mod cli;
pub mod clone_view;
pub mod combo_popup;
pub mod commands;
pub mod console;
pub mod crash;
pub mod daemon;
pub mod dialogs;
pub mod flow;
pub mod folder_picker;
pub mod fonts;
pub mod form_dialog;
pub mod gone_tags;
pub mod graph;
pub mod help;
pub mod hints;
pub mod history;
pub mod hosting;
pub mod info;
pub mod launch;
pub mod memory;
pub mod menu;
pub mod meta;
pub mod movable;
pub mod namespace;
pub mod newest_handoff;
pub mod open_trace;
pub mod open_with;
pub mod package_icon;
pub mod pane_menu;
pub mod panels;
pub mod parity;
pub mod paste;
pub mod pending_refs;
pub mod pinned_icon;
pub mod poulpi;
pub mod poulpi_paint;
pub mod prefs;
pub mod problem;
pub mod process_lock;
pub mod profile;
pub mod push_plan;
pub mod ref_menu;
pub mod ref_target;
pub mod repo_menu;
pub mod sensitive;
pub mod sequence_run;
pub mod settings;
pub mod shortcut_cmd;
pub mod strings;
pub mod terminology;
pub mod theme;
pub mod trust_review;
pub mod updates;
pub mod util;
pub mod weight;
pub mod window_icon;
pub mod zoom;
