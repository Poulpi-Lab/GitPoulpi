//! The Log's column layout: which columns are shown and in what order, and whether they fit the pane or
//! scroll sideways. The same keys the terminal UI writes (`ui.log_columns_order`, `ui.log_columns_hidden`,
//! `ui.log_columns_layout`), in `desktop.toml` here.

use gitpoulpi_config::{DesktopConfig, LogColumnsLayout};
use gpui_kit::App;

use super::PrefsStore;

impl PrefsStore {
    /// Remembers the columns' order and the hidden ones (stable names, see `panels::log::order`).
    pub fn set_log_columns(cx: &mut App, order: Vec<String>, hidden: Vec<String>) {
        let (o, h) = (order.clone(), hidden.clone());
        Self::write(
            cx,
            move |l| {
                l.desktop.ui.log_columns_order = o;
                l.desktop.ui.log_columns_hidden = h;
            },
            move |paths, _, _| {
                DesktopConfig::set_list_in_file(paths, "ui.log_columns_order", &order)?;
                DesktopConfig::set_list_in_file(paths, "ui.log_columns_hidden", &hidden)?;
                Ok(())
            },
        );
    }

    /// Remembers how the columns lay out.
    pub fn set_log_columns_layout(cx: &mut App, layout: LogColumnsLayout) {
        Self::write(
            cx,
            move |l| l.desktop.ui.log_columns_layout = layout,
            move |paths, _, _| {
                DesktopConfig::set_in_file(paths, "ui.log_columns_layout", layout.as_str())?;
                Ok(())
            },
        );
    }
}
