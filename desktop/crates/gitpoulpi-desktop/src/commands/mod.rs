//! Commands: the one place where a key binding, a palette row and a menu item turn into behaviour.
//!
//! The registry in `gitpoulpi-app` says what exists (actions with their keys, palette commands with their
//! labels). This module says what the desktop does about each of them:
//!
//! | Module     | Role |
//! |------------|------|
//! | `catalog`  | [`Command`] and the stable row ids shared with the parity table |
//! | `ops`      | the dispatcher's `match`: which commands the desktop implements, and as which [`ops::Op`] |
//! | `exec`     | runs an op; answers "not available yet" for every other command |
//! | `keys`     | GPUI keystrokes to `KeyChord`s, resolved with the shared keymap, prefix chords |
//! | `context`  | the palette's availability context and the key context of the focused pane |
//! | `picker`   | the searchable list dialog (command palette, theme / language pickers) |
//! | `palette`  | the command palette: shared entries, shortcuts, fuzzy matching, reasons |
//! | `commit_ops` | the Log's commit operations: cherry-pick, revert, reset, checkout, copy, the menu key, comparing rows |
//! | `staging`  | running the staging and commit ops on the working-changes pane and the diff |
//! | `refs_ops` | the branch, tag and stash ops: which ids map to a `RefOp`, and running one |
//! | `repo_ops` | the worktree, submodule, remote and LFS ops; `file_ops` the file menu's ops and the programs they start |
//! | `hosting_ops` | the hosting commands: the PULL REQUESTS and ISSUES sections, their choosers, the create forms and the conversation view |
//! | `flow_ops` | the Flow commands: the Flow menu, Start, Finish, Sync, Promote, Set Parent, Continue or Abort, the issue flows, the grouping toggle |
//! | `tab_ops`  | the tab, Home and "open a repository" commands: new, close, next, previous, move, pick, Browse, Clone, Init, the Home list |
//! | `merge_ops` | the merge conflict view's commands (every `MergeCmd`), resolving a file with one side |
//! | `editor_ops` | the built-in editor's commands and the diff's copy commands |
//! | `radar_ops` | the Radar: open it, its header commands and the actions on the selected row |
//! | `workspace_ops` | the workspace commands: the Workspaces tab, the switcher and the Home page's `Workspace:` rows |
//! | `settings_ops` | the Settings commands: open, search, the pages, the generated `Settings: ...` rows |
//! | `history_ops` | reword and amend, the interactive rebase, the split editor and the rewrite workbench |
//! | `view_ops` | the File History, File View, Blame and image view: opening them and their commands |
//! | `commit_column_ops` | the commit column beside a commit's file view: show, hide, size, parts, menu |
//! | `diff_ops` | the open diff's toggles: LFS card or raw, hunks only or whole file, minimap, encoding |
//! | `log_ops`  | the Log's columns, author filter and Mermaid copy |
//! | `agent_ops` | the view an AI agent offered (show, dismiss) and the way back |
//! | `nav_ops`  | About, the Update panel, graph row tints and the keys that size panes, Refs sections and the commit message |
//! | `extra_ops` | Sparse Checkout, Change Profile, Licenses and Credits, Review security check |
//! | `small_ops` | the small palette commands that flip one thing or open one dialog |
//! | `status`   | the one-line message shown in the status line |

pub mod activity_ops;
pub mod agent_ops;
pub mod ai_ops;
pub mod catalog;
pub mod commit_column_ops;
pub mod commit_ops;
pub mod context;
pub mod count;
pub mod dialog_badges;
pub mod diff_ops;
pub mod editor_ops;
pub mod exec;
pub mod extra_ops;
pub mod file_ops;
pub mod flow_ops;
pub mod git_ops;
pub mod history_ops;
pub mod host_ops;
pub mod hosting_ops;
pub mod keys;
pub mod launch_ops;
pub mod log_ops;
pub mod merge_ops;
pub mod message_links;
pub mod nav_badges;
pub mod nav_ops;
pub mod new_file;
pub mod ops;
pub mod palette;
pub mod picker;
pub mod prefix_hint;
pub mod radar_ops;
pub mod refs_ops;
pub mod refs_pane_ops;
pub mod repo_ops;
pub mod review_ops;
pub mod sequence_ops;
pub mod settings_ops;
pub mod small_ops;
pub mod staging;
pub mod status;
pub mod tab_ops;
pub mod view_ops;
pub mod workspace_ops;

pub use catalog::Command;
pub use exec::{run, run_id, run_id_later, run_later, Outcome};
pub use ops::{implemented_ids, op_for, DiffPartOp, Op, StatusOp};
