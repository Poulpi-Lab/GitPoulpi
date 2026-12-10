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
//! | `git_backend_page` | the Git backend page's rows, writes and buttons |
//! | `view`      | the view's state, selection, search and the edits |
//! | `render`    | drawing |
//! | `pick`      | the picker a choice, combo or unit row opens |
//! | `keys_page` | the Keybindings page over the shared keymap's conflict analysis |
//!
//! Writes go through [`crate::prefs::PrefsStore::set_setting`]: a `desktop.ui.*` key to `desktop.toml`,
//! any other key to `config.toml`, never `tui.toml`; the files are read again and applied at once.

#[cfg(feature = "ai")]
pub mod ai_general;
#[cfg(feature = "ai")]
pub mod ai_page;
pub mod apply;
pub mod capture;
pub mod close_guard;
mod dropdown;
pub mod edit;
pub mod git_backend_page;
pub mod host_page;
mod input;
pub mod installation_page;
pub mod integrations;
pub mod keys_page;
mod keys_ui;
pub mod launcher_follow;
pub(crate) mod layout;
pub mod lists;
pub mod model;
mod own;
mod render;
mod render_list;
mod render_nav;
pub mod repo_auth_page;
mod repo_edit;
pub mod repo_pages;
pub mod search_popup;
#[cfg(feature = "ai")]
mod sequences_ai;
pub mod sequences_page;
mod ssh_page;
pub mod values;
mod view;
pub mod workflow_page;

pub use input::on_keystroke;
pub use integrations::IntOp;
pub use own::ListCmd;
pub use render::toggle_colors;

/// Opens Settings on the Integrations page with the keyboard on profile `id` (its Radar block when
/// `radar`); without an id, on the first connected profile that has Radar lists, else the page.
pub fn open_integrations(
    id: Option<&str>,
    radar: bool,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) -> gpui_kit::Entity<SettingsView> {
    let view = open(
        Some(gitpoulpi_app::settings::Page::Integrations),
        window,
        cx,
    );
    let first = id.map(str::to_string).or_else(|| {
        gpui_kit::App::global::<crate::prefs::PrefsStore>(cx)
            .common()
            .integrations
            .iter()
            .find(|i| i.user.is_some() && (!radar || integrations::rows::has_lists(i.kind)))
            .map(|i| i.id.clone())
    });
    if let Some(id) = first {
        view.update(cx, |v, cx| v.focus_profile(&id, radar, window, cx));
    }
    view
}

/// Opens Settings with the keyboard on the row that writes `key` (a row of any page).
pub fn open_key(key: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) -> bool {
    let view = open(None, window, cx);
    view.update(cx, |v, cx| v.select_key(key, window, cx))
}

/// The root of the repository the active tab shows, `None` on the Home tab.
pub fn active_root(cx: &gpui_kit::App) -> Option<std::path::PathBuf> {
    let ws = crate::app::workspace_of(cx)?;
    Some(ws.read(cx).backend().repo_root())
}
pub use view::{
    close, current, empty_text, open, request_close, SettingsView, SubTab, Vis, Zone, CONTEXT,
};
