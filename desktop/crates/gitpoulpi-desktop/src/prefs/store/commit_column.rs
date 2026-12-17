//! The commit column's parts: which are shown and in what order (`ui.commit_column_columns_visible` and
//! `ui.commit_column_columns_order`, the terminal UI's own keys), in `desktop.toml` here.

use gitpoulpi_config::DesktopConfig;
use gpui_kit::App;

use super::PrefsStore;

impl PrefsStore {
    /// Remembers the shown parts and their order (stable names, `panels::commit_column::parts`); an empty
    /// list is the default.
    pub fn set_commit_column_parts(cx: &mut App, visible: Vec<String>, order: Vec<String>) {
        let (v, o) = (visible.clone(), order.clone());
        Self::write(
            cx,
            move |l| {
                l.desktop.ui.commit_column_columns_visible = v;
                l.desktop.ui.commit_column_columns_order = o;
            },
            move |paths, _, _| {
                DesktopConfig::set_list_in_file(
                    paths,
                    "ui.commit_column_columns_visible",
                    &visible,
                )?;
                DesktopConfig::set_list_in_file(paths, "ui.commit_column_columns_order", &order)?;
                Ok(())
            },
        );
    }
}
