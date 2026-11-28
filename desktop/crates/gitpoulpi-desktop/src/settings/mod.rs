//! The Settings screen: every page and row of the terminal UI's Settings that a desktop window has,
//! built on the shared model (`gitpoulpi_app::settings`) so the rows, labels, limits and the place each
//! key is written come from one place.
//!
//! | Module      | Role |
//! |-------------|------|
//! | `lists`     | the list pages (Profiles, Open in, Images): list, rows and whole-array writes |
//! | `own`       | edits of rows that are not a plain key, and the list commands |
//! | `model`     | the pages and rows as plain data, values read from `desktop.toml` / `config.toml` |
//! | `apply`     | applying an edit, with the question the terminal UI asks first |
//! | `edit`      | what an edit writes (key, text, limits), pure |
//! | `view`      | the view's state, selection, search and the edits |
//! | `render`    | drawing |
//! | `pick`      | the picker a choice, combo or unit row opens |
//! | `keys_page` | the Keybindings page over the shared keymap's conflict analysis |
//!
//! Writes go through [`crate::prefs::PrefsStore::set_setting`]: a `desktop.ui.*` key to `desktop.toml`,
//! any other key to `config.toml`, never `tui.toml`; the files are read again and applied at once.

pub mod apply;
pub mod edit;
mod input;
pub mod keys_page;
pub mod lists;
pub mod model;
mod own;
mod pick;
mod render;
mod render_list;
mod repo_edit;
pub mod repo_pages;
pub mod values;
mod view;

pub use input::on_keystroke;
pub use own::ListCmd;

/// The root of the repository the active tab shows, `None` on the Home tab.
pub fn active_root(cx: &gpui_kit::App) -> Option<std::path::PathBuf> {
    let ws = crate::app::workspace_of(cx)?;
    Some(ws.read(cx).backend().repo_root())
}
pub use view::{close, current, open, SettingsView, Vis, CONTEXT};
